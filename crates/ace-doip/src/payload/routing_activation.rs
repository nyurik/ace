use ace_macros::FrameCodec;
use ace_proto::doip::constants::{
    DOIP_ROUTING_ACTIVATION_REQ_ISO_LEN, DOIP_ROUTING_ACTIVATION_REQ_OEM_LEN,
    DOIP_ROUTING_ACTIVATION_REQ_SRC_LEN, DOIP_ROUTING_ACTIVATION_RES_ENTITY_LEN,
    DOIP_ROUTING_ACTIVATION_RES_ISO_LEN, DOIP_ROUTING_ACTIVATION_RES_TESTER_LEN,
};
use automotive_diag::doip::{ActivationCodeByte, ActivationTypeByte};

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RoutingActivationRequest {
    pub source_address: [u8; DOIP_ROUTING_ACTIVATION_REQ_SRC_LEN],
    pub activation_type: ActivationTypeByte,
    pub reserved: [u8; DOIP_ROUTING_ACTIVATION_REQ_ISO_LEN],
    pub reserved_for_oem: [u8; DOIP_ROUTING_ACTIVATION_REQ_OEM_LEN],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RoutingActivationResponse {
    pub logical_address: [u8; DOIP_ROUTING_ACTIVATION_RES_TESTER_LEN],
    pub source_address: [u8; DOIP_ROUTING_ACTIVATION_RES_ENTITY_LEN],
    pub activation_code: ActivationCodeByte,
    pub reserved: [u8; DOIP_ROUTING_ACTIVATION_RES_ISO_LEN],
    pub reserved_for_oem: Option<[u8; DOIP_ROUTING_ACTIVATION_REQ_OEM_LEN]>,
}
