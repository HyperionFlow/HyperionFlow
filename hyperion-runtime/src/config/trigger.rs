use hyperion_core::{
    components::trigger::{Trigger, TriggerAction, TriggerError},
    message::{
        event_record::EventRecord,
        process::{
            Operation::{self, Range},
            ProcessMessage, TimeRange,
        },
    },
    validatable::{Validatable, ValidationError},
};
use hyperion_value::Timestamp;
use serde::Deserialize;
use tracing::trace;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "config")]
#[serde(deny_unknown_fields)]
pub enum TriggerType {
    ContiniousTrigger(ContiniousTrigger),
    CountTrigger(CountTrigger),
    TumbleWindowTrigger(WindowTrigger),
}

impl Validatable for TriggerType {
    fn validate(&self) -> Result<(), ValidationError> {
        match self {
            TriggerType::ContiniousTrigger(trigger) => trigger.validate(),
            TriggerType::CountTrigger(count) => count.validate(),
            TriggerType::TumbleWindowTrigger(tumble) => tumble.validate(),
        }
    }
}

impl Trigger for TriggerType {
    fn on_event<'event>(
        &mut self,
        event: EventRecord<'event>,
    ) -> Result<TriggerAction, TriggerError> {
        match self {
            TriggerType::ContiniousTrigger(trigger) => trigger.on_event(event),
            TriggerType::CountTrigger(trigger) => trigger.on_event(event),
            TriggerType::TumbleWindowTrigger(trigger) => trigger.on_event(event),
        }
    }

    fn reset(&mut self) {
        match self {
            TriggerType::ContiniousTrigger(trigger) => trigger.reset(),
            TriggerType::CountTrigger(trigger) => trigger.reset(),
            TriggerType::TumbleWindowTrigger(trigger) => trigger.reset(),
        }
    }

    fn on_processing_time(&mut self, current: Timestamp) -> Result<TriggerAction, TriggerError> {
        match self {
            TriggerType::ContiniousTrigger(trigger) => trigger.on_processing_time(current),
            TriggerType::CountTrigger(trigger) => trigger.on_processing_time(current),
            TriggerType::TumbleWindowTrigger(trigger) => trigger.on_processing_time(current),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct WindowTrigger {
    pub size: i64,
    pub lower: Timestamp,
    pub upper: Timestamp,
}

impl Validatable for WindowTrigger {
    fn validate(&self) -> Result<(), ValidationError> {
        if self.size <= 0 {
            return Err(ValidationError::InvalidValue {
                field: "size".to_string(),
                value: self.size.to_string(),
                reason: "Size > 0".to_string(),
            });
        }

        Ok(())
    }
}

impl Trigger for WindowTrigger {
    fn on_processing_time(&mut self, current: Timestamp) -> Result<TriggerAction, TriggerError> {
        if self.lower.is_empty() {
            // Bind beginning of window to lower timestamp.
            // TODO: Bind window to fixed timestamp starting point instead of first record
            let mut upper = current.clone();
            upper.delay(self.size);
            self.lower = current;
            self.upper = upper;
        }

        trace!(
            "Window[{}, {}], Current: {}",
            self.lower, self.upper, current
        );

        if current < self.upper {
            Ok(TriggerAction::Continue)
        } else {
            let range = TimeRange {
                lower: self.lower,
                upper: self.upper,
            };
            Ok(TriggerAction::Fire(ProcessMessage {
                data: range,
                operation: Operation::Window,
            }))
        }
    }

    fn reset(&mut self) {
        self.lower.delay(self.size);
        self.upper.delay(self.size);
    }
}

/// The [CountTrigger] is a trigger which fires after `max` events have been observed
#[derive(Debug, Deserialize)]
pub struct CountTrigger {
    lower_timestamp: Option<Timestamp>,

    max: usize,
    #[serde(skip, default = "CountTrigger::default_counter")]
    counter: usize,
}

impl Validatable for CountTrigger {
    fn validate(&self) -> Result<(), ValidationError> {
        Ok(())
    }
}

impl CountTrigger {
    pub fn new(max: usize) -> Self {
        CountTrigger {
            lower_timestamp: None,
            counter: Self::default_counter(),
            max,
        }
    }

    pub fn default_counter() -> usize {
        0
    }
}

impl Trigger for CountTrigger {
    fn on_event<'event>(
        &mut self,
        event: EventRecord<'event>,
    ) -> Result<TriggerAction, TriggerError> {
        if self.lower_timestamp.is_none() {
            self.lower_timestamp = Some(*event.ingestion_time);
        }

        self.counter += 1;

        if self.counter < self.max {
            return Ok(TriggerAction::Continue);
        }

        let range = TimeRange {
            lower: self.lower_timestamp.unwrap(),
            upper: *event.ingestion_time,
        };

        Ok(TriggerAction::Fire(ProcessMessage {
            data: range,
            operation: Range,
        }))
    }

    fn reset(&mut self) {
        self.lower_timestamp = None;
        self.counter = 0;
    }
}

#[derive(Debug, Deserialize)]
pub struct ContiniousTrigger {}

impl Validatable for ContiniousTrigger {
    fn validate(&self) -> Result<(), ValidationError> {
        Ok(())
    }
}

impl Trigger for ContiniousTrigger {
    fn reset(&mut self) {}

    fn on_event<'event>(
        &mut self,
        _event: EventRecord<'event>,
    ) -> Result<TriggerAction, TriggerError> {
        let lower = *_event.ingestion_time;
        let mut upper = lower.clone();
        upper.delay(1);
        Ok(TriggerAction::Fire(ProcessMessage {
            data: TimeRange { lower, upper },
            operation: Operation::Range,
        }))
    }

    fn on_processing_time(&mut self, _current: Timestamp) -> Result<TriggerAction, TriggerError> {
        Ok(TriggerAction::Continue)
    }
}
