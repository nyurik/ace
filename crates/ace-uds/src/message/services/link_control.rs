use ace_macros::FrameCodec;
use automotive_diag::uds::{LinkControlModeIdentifierByte, LinkControlType, LinkControlTypeByte};

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum LinkControlRequest {
    #[frame(id = LinkControlType::VerifyModeTransitionWithFixedParameter)]
    VerifyModeTransitionWithFixedParameterRequest(VerifyModeTransitionWithFixedParameterRequest),
    #[frame(id = LinkControlType::VerifyModeTransitionWithSpecificParameter)]
    VerifyModeTransitionWithSpecificParameterRequest(
        VerifyModeTransitionWithSpecificParameterRequest,
    ),
    #[frame(id = LinkControlType::TransitionMode)]
    TransitionModeRequst(TransitionModeRequest),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct VerifyModeTransitionWithSpecificParameterRequest {
    pub link_record: [u8; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct VerifyModeTransitionWithFixedParameterRequest {
    pub link_control_mode_identifier: LinkControlModeIdentifierByte,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct TransitionModeRequest {
    pub link_control_type: LinkControlTypeByte,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct LinkControlResponse {
    pub link_control_type: LinkControlTypeByte,
}
