use ace_macros::FrameCodec;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct TesterPresentRequest {
    pub zero_sub_function: ZeroSubFunction,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct TesterPresentResponse {
    pub zero_sub_function: ZeroSubFunction,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
#[non_exhaustive]
pub enum ZeroSubFunction {
    #[frame(id = 0x00)]
    ZeroSubFunction,
    #[frame(id_pat = "0x01..=0x7F")]
    IsoSaeReserved(u8),
}
