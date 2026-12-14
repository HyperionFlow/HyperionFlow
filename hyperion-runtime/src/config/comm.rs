use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, SyncSender},
};

use hyperion_core::{
    batch::Batch,
    components::comm::{
        duplex::{DuplexChannel, DuplexError},
        receiver::{Receiver, ReceiverError},
        sender::{Sender, SenderError},
    },
    message::{control_message::ControlMessage, event::RecordEventMessage},
};

pub type BatchChannelSender = ChannelSender<Batch>;
pub type EventChannelSender = ChannelSender<Vec<RecordEventMessage>>;
pub type ControlChannelSender = ChannelSender<ControlMessage>;

pub struct ChannelSender<T> {
    pub buffer: Arc<AtomicUsize>,
    pub sender: SyncSender<T>,
}

impl<T> ChannelSender<T> {
    pub fn clone_buffer(&self) -> Arc<AtomicUsize> {
        self.buffer.clone()
    }
}

impl<T> ChannelReceiver<T> {
    pub fn clone_buffer(&self) -> Arc<AtomicUsize> {
        self.buffer.clone()
    }
}

pub struct Channel<T> {
    pub sender: ChannelSender<T>,
    pub receiver: ChannelReceiver<T>,
}

impl<T> Channel<T> {
    pub fn new(size: usize) -> Self {
        let (sender, receiver) = mpsc::sync_channel(size);
        let buffer = Arc::new(AtomicUsize::new(0));
        let sender = ChannelSender {
            sender,
            buffer: buffer.clone(),
        };
        let receiver = ChannelReceiver { receiver, buffer };
        Self { sender, receiver }
    }
}

impl<T> Sender<T> for ChannelSender<T> {
    fn send(&self, m: T) -> Result<(), SenderError> {
        let res = self
            .sender
            .send(m)
            .map_err(|e| SenderError::Custom(e.to_string()))?;

        self.buffer.fetch_add(1, Ordering::Relaxed);
        Ok(res)
    }

    fn current_queue_buffer(&self) -> usize {
        self.buffer.load(Ordering::Relaxed).into()
    }
}

pub type BatchChannelReceiver = ChannelReceiver<Batch>;
pub type EventChannelReceiver = ChannelReceiver<Vec<RecordEventMessage>>;
pub type ControlChannelReceiver = ChannelReceiver<ControlMessage>;

pub struct ChannelReceiver<T> {
    pub buffer: Arc<AtomicUsize>,
    pub receiver: std::sync::mpsc::Receiver<T>,
}

impl<T> Receiver<T> for ChannelReceiver<T> {
    fn receive(&self) -> Result<T, ReceiverError> {
        let res = self
            .receiver
            .recv()
            .map_err(|e| ReceiverError::Custom(e.to_string()));
        self.buffer.fetch_sub(1, Ordering::Relaxed);
        res
    }

    fn receive_all(&self) -> Result<Vec<T>, ReceiverError> {
        let res: Vec<T> = self.receiver.try_iter().collect();
        self.buffer.fetch_sub(res.len(), Ordering::Relaxed);
        Ok(res)
    }

    fn flush(&mut self) {
        self.receive_all();
        self.buffer.store(0, Ordering::Relaxed);
    }

    fn current_queue_buffer(&self) -> usize {
        self.buffer.load(Ordering::Relaxed).into()
    }
}

pub struct DuplexSyncChannel<Send, Recv> {
    sender_buffer: Arc<AtomicUsize>,
    receiver_buffer: Arc<AtomicUsize>,
    sender: ChannelSender<Send>,
    receiver: ChannelReceiver<Recv>,
}

impl<Send, Recv> DuplexSyncChannel<Send, Recv> {
    pub fn new(sender: ChannelSender<Send>, receiver: ChannelReceiver<Recv>) -> Self {
        Self {
            sender_buffer: sender.clone_buffer(),
            receiver_buffer: receiver.clone_buffer(),
            sender,
            receiver,
        }
    }

    pub fn new_pair(size: usize) -> (DuplexSyncChannel<Send, Recv>, DuplexSyncChannel<Recv, Send>) {
        let Channel {
            sender: sender_1,
            receiver: receiver_1,
        } = Channel::new(size);
        let Channel {
            sender: sender_2,
            receiver: receiver_2,
        } = Channel::new(size);

        (
            DuplexSyncChannel {
                sender_buffer: sender_1.clone_buffer(),
                receiver_buffer: receiver_2.clone_buffer(),
                sender: sender_1,
                receiver: receiver_2,
            },
            DuplexSyncChannel {
                sender_buffer: sender_2.clone_buffer(),
                receiver_buffer: receiver_1.clone_buffer(),
                sender: sender_2,
                receiver: receiver_1,
            },
        )
    }

    pub fn deconstruct(self) -> (ChannelSender<Send>, ChannelReceiver<Recv>) {
        (self.sender, self.receiver)
    }
}

impl<Send, Recv> DuplexChannel<Send, Recv> for DuplexSyncChannel<Send, Recv> {
    fn current_sending_queue(&self) -> usize {
        self.sender_buffer.load(Ordering::Relaxed)
    }

    fn current_receiving_queue(&self) -> usize {
        self.receiver_buffer.load(Ordering::Relaxed)
    }

    fn send(&self, item: Send) -> Result<(), DuplexError> {
        self.sender
            .send(item)
            .map_err(|e| DuplexError::SenderError(e.to_string()))
    }

    fn send_all(&self, items: Vec<Send>) -> Result<(), DuplexError> {
        for item in items {
            self.send(item)?;
        }

        Ok(())
    }

    fn receive(&self) -> Result<Recv, DuplexError> {
        self.receiver
            .receive()
            .map_err(|e| DuplexError::ReceiverError(e.to_string()))
    }

    fn receive_all(&self) -> Result<Vec<Recv>, DuplexError> {
        self.receiver
            .receive_all()
            .map_err(|e| DuplexError::ReceiverError(e.to_string()))
    }

    fn flush_receiver(&self) -> Result<(), DuplexError> {
        self.receive_all()?;
        Ok(())
    }
}
