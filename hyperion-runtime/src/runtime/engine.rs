use std::{fs, path::PathBuf, process::exit, time::Duration};

use hyperion_core::{
    components::{
        comm::receiver, multiplexer::MutliplexerError, sink::SinkError, source::SourceError,
        store::error::StoreError, task::TaskError, tick_generator::TickGeneratorError,
    },
    validatable::{Validatable, ValidationError},
};
use hyperion_lang::{algebra_ast::LogicalPlan, error::ASTError, pipeline::PipelineAST};
use thiserror::Error;
use tracing::{Instrument, debug, error, trace};

use crate::{
    config::{
        comm::{Channel, DuplexSyncChannel},
        engine::EngineConfig,
        pipeline::PipelineConfig,
    },
    runtime::{
        runnable::ToRunnable,
        runtime_compiler::RuntimeCompiler,
        runtime_visitor::RuntimeAlgebraVisitor,
        thread_manager::{ThreadManager, ThreadManagerError},
        tick_event_multiplexer::RuntimeEventTickMultiplexer,
        tick_generator::RuntimeTickGenerator,
    },
};

/// The [Engine] type if the main runner of the manager.
///
/// It handles the setup of the different components of the pipeline as well as their lifecycle
///
/// It holds all the thread configurations or their running counterpart
pub struct Engine {
    config: EngineConfig,
    manager: ThreadManager<Result<(), EngineError>>,
}

pub struct BuildContext<'build> {
    pub checkpoint_path: &'build PathBuf,
    pub logical_plan: &'build LogicalPlan,
}

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("Store error: {0}")]
    StoreError(#[from] StoreError),
    #[error("Invalid config: {0}")]
    InvalidConfig(#[from] ValidationError),
    #[error("Source error: {0}")]
    SourceError(#[from] SourceError),
    #[error("Task error: {0}")]
    TaskError(#[from] TaskError),
    #[error("Sink error: {0}")]
    SinkError(#[from] SinkError),
    #[error("Connection error: {0}")]
    ConnectionError(String),
    #[error("Thread manager error: {0}")]
    ThreadManagerError(#[from] ThreadManagerError),
    #[error("Query error: {0}")]
    ASTError(#[from] ASTError),
    #[error("Tick generator error: {0}")]
    TickGeneratorError(#[from] TickGeneratorError),
    #[error("Tick generator error: {0}")]
    MultiplexerError(#[from] MutliplexerError),
    #[error("{0}")]
    Custom(String),
}

impl Engine {
    /// Initialise the engine with its default configuration
    pub fn init() -> Self {
        let config = EngineConfig::default();

        let exists = fs::exists(&config.config_path);
        if matches!(exists, Ok(false)) || exists.is_err() {
            if let Err(e) = fs::create_dir(&config.config_path) {
                panic!("{}", &e.to_string());
            }
        }

        let exists = fs::exists(&config.checkpoint_path);
        if matches!(exists, Ok(false)) || exists.is_err() {
            if let Err(e) = fs::create_dir(&config.checkpoint_path) {
                panic!("{}", &e.to_string());
            }
        }

        Engine {
            manager: ThreadManager::default(),
            config,
        }
    }

    pub fn setup_pipeline(&mut self, config: PipelineConfig) -> Result<(), EngineError> {
        debug!("Validating pipeline configuration: {}", config.name);

        config.validate()?;

        debug!("Building pipeline configuration: {}", config.name);

        let (writer_source_channel, source_writer_channel) =
            DuplexSyncChannel::new_pair(self.config.channel_size);

        let (source_task_channel, task_source_channel) =
            DuplexSyncChannel::new_pair(self.config.channel_size);

        let (task_sink_channel, sink_task_channel) =
            DuplexSyncChannel::new_pair(self.config.channel_size);

        let (task_processor_channel, processor_task_channel) =
            DuplexSyncChannel::new_pair(self.config.channel_size);

        trace!("Parsing task query into logical plan");
        let mut pipeline = PipelineAST::parse(&config.task.processor.query)
            .map_err(|e| EngineError::Custom(e.to_string()))?;

        let mut plan = pipeline.plan();

        trace!("Processing logical plan");
        let res = plan.accept_mut(&mut RuntimeAlgebraVisitor::default());
        if let Err(e) = res {
            error!(error = %e, "Unable to mutate logical plan");
            exit(1);
        }

        trace!("Compiling logical plan into runtime plan");
        let runtime = plan.fold(&mut RuntimeCompiler)?;

        let build_context = BuildContext {
            checkpoint_path: &self.config.checkpoint_path,
            logical_plan: &plan,
        };

        debug!("Building source configuration: {}", config.source.name);

        let mut runnables = Vec::new();

        let sources = config.source.build(
            &build_context,
            writer_source_channel,
            source_writer_channel,
            source_task_channel,
        )?;
        runnables.extend(sources);

        let (task_source_sender, task_source_receiver) = task_source_channel.deconstruct();

        let Channel {
            sender: timestamp_sender,
            receiver: timestamp_receiver,
        } = Channel::new(self.config.channel_size);

        let Channel {
            sender: event_sender,
            receiver: event_receiver,
        } = Channel::new(self.config.channel_size);

        let task_source_channel = DuplexSyncChannel::new(task_source_sender, event_receiver);

        let tick_generator = RuntimeTickGenerator::new(
            vec![timestamp_sender],
            Duration::from_nanos(self.config.tick_sleep_time_nanos),
        );
        runnables.push(("TICK_GENERATOR".to_string(), tick_generator.to_runnable()));

        let multiplexer = RuntimeEventTickMultiplexer::new(
            timestamp_receiver,
            task_source_receiver,
            event_sender,
        );

        runnables.push(("MULTIPLEXER".to_string(), multiplexer.to_runnable()));

        debug!("Building task configuration: {}", config.task.name);

        let tasks = config.task.build(
            &build_context,
            task_source_channel,
            task_sink_channel,
            task_processor_channel,
            processor_task_channel,
            runtime.trigger_type,
            runtime.scan_mode,
        )?;
        runnables.extend(tasks);

        debug!("Building sink configuration: {}", config.sink.name);

        let sinks = config.sink.build(&build_context, sink_task_channel)?;
        runnables.extend(sinks);

        debug!("Adding pipeline configurations to thread manager");

        let runnable_names: Vec<String> = runnables.iter().map(|x| x.0.clone()).collect();

        self.manager.add_configs(runnables)?;

        let names: Vec<&str> = runnable_names.iter().map(|s| s.as_str()).collect();

        debug!("Starting pipeline threads");

        self.manager.start_threads(&names)?;

        Ok(())
    }
}
