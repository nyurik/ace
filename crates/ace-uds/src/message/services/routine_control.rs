use ace_macros::FrameCodec;
use automotive_diag::uds::RoutineControlType;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct RoutineControlRequest<'a> {
    pub routine_control_type: RoutineControlType,
    pub routine_identifier: [u8; 2],
    pub routine_control_option_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct RoutineControlResponse<'a> {
    pub routine_control_type: RoutineControlType,
    pub routine_identifier: [u8; 2],
    pub routine_info: Option<u8>,
    pub routine_status_record: &'a [u8],
}
