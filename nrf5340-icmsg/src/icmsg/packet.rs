use scb::packet::{Packet, PacketRx, PacketTx};

pub(crate) struct ICMsgPacket<'d, D>
where
    D: core::ops::Deref<Target = [u8]>
{
    pub(crate) header: &'d mut [u8; 4],
    pub(crate) data: D,
}

impl<'d, D: core::ops::Deref<Target = [u8]>> Packet<'d, 4> for ICMsgPacket<'d, D> {
    fn extract_packet_length(header: &[u8; 4]) -> usize {
        u16::from_be_bytes(*header.first_chunk::<2>().unwrap()) as usize
    }

    fn extract_data_length(header: &[u8; 4]) -> usize {
        u16::from_be_bytes(*header.last_chunk::<2>().unwrap()) as usize
    }

}

impl<'d, D: core::ops::DerefMut<Target = [u8]>> PacketRx<'d, 4> for ICMsgPacket<'d, D> {
    fn parts_mut<'b>(&'b mut self) -> (&'b mut [u8; 4], &'b mut [u8]) {
        (self.header, &mut self.data)
    }
}
impl<'d, D: core::ops::Deref<Target = [u8]>> PacketTx<'d, 4> for ICMsgPacket<'d, D> {
    fn parts<'b>(&'b self) -> (&'b [u8; 4], &'b [u8]) {
        (self.header, &self.data)
    }
}


