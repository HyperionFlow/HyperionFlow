use crate::{
    components::{
        comm::duplex::DuplexChannel,
        component::{Component, ComponentContext, DefaultComponentContext},
        store::{error::StoreError, reader::StoreReader},
    },
    message::{data::DataMessage, event::RecordEventMessage},
};

pub struct ReaderComponent<RE, C, Ctx: ComponentContext = DefaultComponentContext> {
    reader: RE,
    channel: C,
    ctx: Ctx,
}

impl<RE, C> ReaderComponent<RE, C> {
    pub fn new(reader: RE, channel: C) -> Self {
        Self {
            channel,
            reader,
            ctx: DefaultComponentContext::default(),
        }
    }
}

impl<RE, C> Component for ReaderComponent<RE, C>
where
    RE: StoreReader,
    C: DuplexChannel<DataMessage, RecordEventMessage>,
{
    type Output = ();
    type Error = StoreError;

    fn main_loop(&mut self) -> Result<Self::Output, Self::Error> {
        todo!()
    }
}
