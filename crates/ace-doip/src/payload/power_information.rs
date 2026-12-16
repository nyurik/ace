use ace_macros::FrameCodec;

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PowerInformationRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PowerInformationResponse {
    pub power_mode: PowerMode,
}

#[repr(u8)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub enum PowerMode {
    #[frame(id = 0x00)]
    NotReady,
    #[frame(id = 0x01)]
    Ready,
    #[frame(id = 0x02)]
    NotSupported,
    #[frame(id_pat = "0x03..=0xFF")]
    Reserved(u8),
}
