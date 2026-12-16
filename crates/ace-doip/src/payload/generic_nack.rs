use ace_macros::FrameCodec;

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct GenericNack {
    pub nack_code: NackCode,
}

#[repr(u8)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub enum NackCode {
    #[frame(id = 0x00)]
    IncorrectPatternFormat,
    #[frame(id = 0x01)]
    UnknownPayloadType,
    #[frame(id = 0x02)]
    MessageTooLarge,
    #[frame(id = 0x03)]
    OutOfMemory,
    #[frame(id = 0x04)]
    InvalidPayloadLength,
    #[frame(id_pat = "0x05..=0xFF")]
    Reserved(u8),
}
