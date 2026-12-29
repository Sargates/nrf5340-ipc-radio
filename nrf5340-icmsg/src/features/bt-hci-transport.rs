#![cfg(feature = "bt-hci-transport")]

/// Impl for `bt-hci-transport::Transport` trait

use bt_hci_transport::{self as transport, PacketToController};
use embedded_io_async as eioa;

use crate::icmsg::{ICMsgTransport, ICMsgPacket};

#[derive(Debug)]
pub enum ICMsgTransportError {
    Io(eioa::ErrorKind)
}

impl core::fmt::Display for ICMsgTransportError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self, f)
    }
}

impl core::error::Error for ICMsgTransportError {}

impl embedded_io_async::Error for ICMsgTransportError {
    fn kind(&self) -> embedded_io_async::ErrorKind {
        match self {
            Self::Io(e) => *e,
        }
    }
}

impl From<transport::ReadHciError<core::convert::Infallible>> for ICMsgTransportError {
    fn from(e: transport::ReadHciError<core::convert::Infallible>) -> Self {
        match e {
            transport::ReadHciError::InvalidValue => ICMsgTransportError::Io(eioa::ErrorKind::InvalidData),
            transport::ReadHciError::BufferTooSmall => ICMsgTransportError::Io(eioa::ErrorKind::InvalidInput),
            transport::ReadHciError::Read(e) => match e {
                embedded_io_async::ReadExactError::UnexpectedEof => ICMsgTransportError::Io(eioa::ErrorKind::BrokenPipe),
                embedded_io_async::ReadExactError::Other(_) => unreachable!(),
            },
        }
    }
}


impl<'d> eioa::ErrorType for ICMsgTransport<'d> {
    type Error = ICMsgTransportError;
}

/// I was struggling to implement this because `icmsg-rs` uses bt-hci 0.6 and
/// they changed the API between then and now. I found the linked implementation
/// after ~3 hours of trial and error and fighting the type system, and I only
/// found this because I joined the matrix chat.
/// https://github.com/embassy-rs/embassy/pull/6743/changes/3041026a97f019ed57620aa95f0f75a0f92d3c89#diff-dbee43c536c52fb32670f13571326d35d5806762f248065e952aa9715e660cb2R559
///
///
/// after spending another hour and a half researching and trying to get this
/// to work: the third argument to `read_hci` is meant to be a *raw* buffer
/// that contains the HCI packet we want to read.
///
/// As expected, bt-hci, trouble, and all of embassy use `eio` and `eioa` to
/// the full extent. `read_hci` takes a generic `&mut R: eio::Read`, but what
/// *isn't* clarified by any doc comments (THERE'S FUCKING NONE!!!) is that
/// `eio::Read` is implemented for `&[u8]`. So you aren't intended to pass a
/// mutable reference to a slice (LIKE THE FUCKING SIGNATURE SUGGESTS), but
/// actually a mutable reference TO a non-mutable slice `&mut &[u8]`--hence
/// the dumb fucking syntax of `let mut reader = &buffer`. Why in the
/// ever-loving fuck the *binding* has to be mutable, I have no idea.
///
/// In hindsight, using `read_hci_async` and `write_hci_async` would allow me to
/// pass the lock to `self.rx` and `self.tx` directly and skip the intermediate
/// step of of allocating `[u8; 259]` in order to fit any HCI packet, but whatever.
/// SCB only implements [eioa::Write] for `CircularBuffer<Write>` anyways.
///
/// In short: skill issue
impl<'d> transport::Transport for ICMsgTransport<'d> {
    async fn read<'a, P: transport::PacketToHost<'a>>(&self, rx: &'a mut [u8]) -> Result<P, Self::Error> {
        let mut receiver = self.rx.lock().await;
        receiver.event.wait().await;

        // acquire locks in "parallel"
        let mut intermediate = self.packet_buffer.lock().await;
        let mut header = [0; 4];
        let mut packet = ICMsgPacket { header: &mut header, data: intermediate.as_mut_slice() };

        // we read shared memory into an intermediate buffer
        // that's allocated by the transport layer itself
        let n_bytes = loop {
            match receiver.inner.read_packet_async(&mut packet).await {
                scb::packet::ReadResult::ProvidedDstTooSmall
                    => panic!("Packet in buffer is too big. The maximum size for `bt_hci` is 259 bytes."),
                scb::packet::ReadResult::WatchdogTimeout
                    => continue, // try again
                scb::packet::ReadResult::Success(n_bytes)
                    => break n_bytes,
            }
        };
        let intermediate = packet.data;

        let mut reader = &intermediate[..n_bytes];
        transport::PacketKind::read(&mut reader)
            .and_then(|kind| P::read_hci(kind, &mut reader, rx))
            .map_err(ICMsgTransportError::from)
    }

    async fn write<P: transport::PacketToController>(&self, tx: &P) -> Result<(), Self::Error> {
        // acquire locks in "parallel"
        let (mut t, mut intermediate) = embassy_futures::join::join(self.tx.lock(), self.packet_buffer.lock()).await;
        let slice = intermediate.as_mut_slice();

        transport::WithIndicator::new(tx)
            .write_hci(intermediate.as_mut_slice())
            .map_err(|_| ICMsgTransportError::Io(eioa::ErrorKind::Other))?;
        let mut header = [0; 4];
        *header.first_chunk_mut::<2>().unwrap() = (tx.size() as u16).to_be_bytes();
        let mut packet = ICMsgPacket { header: &mut header, data: intermediate.as_mut_slice() };

        let n_bytes = loop {
            match t.inner.write_packet_async(&packet).await {
                scb::packet::WriteResult::PacketTooLarge
                    => panic!("Packet is too big to fit in buffer."),
                scb::packet::WriteResult::WatchdogTimeout
                    => continue, // try again
                scb::packet::WriteResult::Success(n_bytes)
                    => break n_bytes,
            }
        };
        t.inner.write_packet_async(&packet).await;

        Ok(())
    }
}

