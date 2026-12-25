// ******************* ICMsgBuffer *******************
#[derive(Debug)]
pub enum ICMsgBondError {
    ReadTooEarly([u8;13]),
    IncorrectSize([u8;13]),
    IncorrectMagic([u8;13])
}

// ******************* ICMsg *******************
#[derive(Debug)]
pub enum ICMsgCreateError {
    IPCHandshakeFailed(ICMsgBondError),
}

#[derive(Debug)]
pub enum ICMsgWriteError {}
#[derive(Debug)]
pub enum ICMsgReadError {
    Empty,
}
