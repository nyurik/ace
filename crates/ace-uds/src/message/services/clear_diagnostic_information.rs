use ace_macros::FrameCodec;
use automotive_diag::uds::DtcGroup;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ClearDiagnosticInformationRequest {
    pub group_of_dtc: DtcGroup,
    pub memory_selection: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ClearDiagnosticInformationResponse {}
