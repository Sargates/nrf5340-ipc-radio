// ******************* ICMsgBuffer *******************
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ICMsgBondError {
    /// Corresponds to the buffer being empty when trying to
    /// validate the magic value
    ReadTooEarly,

    /// Corresponds to the other side writing too many bytes
    ///
    /// Fields:
    /// - number of bytes read (clamped to less than 13)
    /// - data read from TX buffer
    IncorrectSize(usize, [u8;13]),

    /// Corresponds to an incorrectly sent magic value
    IncorrectMagic([u8;13])
}

// ******************* ICMsg *******************
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ICMsgCreateError {
    IPCHandshakeFailed(ICMsgBondError),
}

#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ICMsgWriteError {}
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ICMsgReadError {
    Empty,
}
