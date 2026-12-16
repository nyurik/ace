use ace_macros::FrameCodec;
use automotive_diag::doip::PowerModeByte;

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PowerInformationRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PowerInformationResponse {
    pub power_mode: PowerModeByte,
}
