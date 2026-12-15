use ace_macros::FrameCodec;
use ace_proto::doip::constants::DOIP_DIAG_COMMON_SOURCE_LEN;

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct AliveCheckRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct AliveCheckResponse {
    pub source_address: [u8; DOIP_DIAG_COMMON_SOURCE_LEN],
}
