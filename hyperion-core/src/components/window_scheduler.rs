use std::{thread::sleep, time::Duration};

use crate::{
    components::{
        comm::duplex::DuplexChannel,
        component::{Component, ComponentContext, DefaultComponentContext},
        trigger::{Trigger, TriggerError},
    },
    message::{event::RecordEventMessage, process::ProcessMessage},
};
use hyperion_value::Timestamp;
use tracing::{error, info};

use super::trigger::TriggerAction;

pub struct WindowSchedulerComponent<T, C, Ctx: ComponentContext = DefaultComponentContext> {
    channel: C,
    trigger: T,
    ctx: Ctx,
}

impl<T, C> WindowSchedulerComponent<T, C>
where
    T: Trigger,
    C: DuplexChannel<ProcessMessage, Vec<RecordEventMessage>>,
{
    pub fn new(channel: C, trigger: T) -> Self {
        Self {
            channel,
            trigger,
            ctx: DefaultComponentContext::default(),
        }
    }
}

impl<T, C> Component for WindowSchedulerComponent<T, C>
where
    T: Trigger,
    C: DuplexChannel<ProcessMessage, Vec<RecordEventMessage>>,
{
    type Output = ();
    type Error = TriggerError;

    fn main_loop(&mut self) -> Result<Self::Output, Self::Error> {
        loop {
            if self.ctx.is_shutdown() {
                info!("Shutting down");
                break;
            }

            let current = Timestamp::now();
            match self.trigger.on_processing_time(current) {
                Ok(TriggerAction::Fire(m)) => match self.channel.send(m) {
                    Ok(_) => continue,
                    Err(e) => {
                        error!(error = %e, "Error sending processing message");
                        continue;
                    }
                },
                Ok(TriggerAction::Continue) => continue,
                Err(e) => {
                    error!(error = %e, "Error triggering");
                }
            }
            sleep(Duration::from_millis(500));
        }

        Ok(())
    }
}
