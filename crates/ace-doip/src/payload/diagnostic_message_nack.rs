use ace_macros::FrameCodec;
use ace_proto::doip::constants::{DOIP_DIAG_COMMON_SOURCE_LEN, DOIP_DIAG_COMMON_TARGET_LEN};
use automotive_diag::doip::DiagnosticNackCodeByte;

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct DiagnosticMessageNack {
    pub source_address: [u8; DOIP_DIAG_COMMON_SOURCE_LEN],
    pub target_address: [u8; DOIP_DIAG_COMMON_TARGET_LEN],
    pub nack_code: DiagnosticNackCodeByte,
}
