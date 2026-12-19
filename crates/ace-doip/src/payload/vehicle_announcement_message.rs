use ace_macros::FrameCodec;
use ace_proto::doip::constants::{
    DOIP_COMMON_EID_LEN, DOIP_COMMON_VIN_LEN, DOIP_DIAG_COMMON_SOURCE_LEN,
    DOIP_VEHICLE_ANNOUNCEMENT_GID_LEN,
};
use automotive_diag::doip::{ActionCodeByte, SyncStatusByte};

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct VehicleAnnouncementMessage {
    pub vin: [u8; DOIP_COMMON_VIN_LEN],
    pub logical_address: [u8; DOIP_DIAG_COMMON_SOURCE_LEN],
    pub eid: [u8; DOIP_COMMON_EID_LEN],
    pub gid: [u8; DOIP_VEHICLE_ANNOUNCEMENT_GID_LEN],
    pub further_action: ActionCodeByte,
    pub vin_gid_sync: Option<SyncStatusByte>,
}
