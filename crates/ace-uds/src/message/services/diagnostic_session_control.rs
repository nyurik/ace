use ace_macros::FrameCodec;
use automotive_diag::uds::UdsSessionTypeByte;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DiagnosticSessionControlRequest {
    pub diagnostic_session_type: UdsSessionTypeByte,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DiagnosticSessionControlResponse {
    pub diagnostic_session_type: UdsSessionTypeByte,
    pub session_parameter_record: SessionParameterRecord,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct SessionParameterRecord {
    pub p2_server_max: u16,
    pub p2_star_server_max: u16,
}
