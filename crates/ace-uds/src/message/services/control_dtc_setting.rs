use ace_macros::FrameCodec;
use automotive_diag::uds::DtcSettingTypeByte;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ControlDTCSettingRequest<'a> {
    pub dtc_setting_type: DtcSettingTypeByte,
    pub dtc_setting_control_option_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ControlDTCSettingResponse {
    pub dtc_setting_type: DtcSettingTypeByte,
}
