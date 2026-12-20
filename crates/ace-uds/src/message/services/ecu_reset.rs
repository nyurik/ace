use ace_macros::FrameCodec;
use automotive_diag::uds::{ResetType, ResetTypeByte};

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct EcuResetRequest {
    pub reset_type: ResetTypeByte,
}

// #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
// #[frame(error = UdsError)]
// pub struct EcuResetResponse {
//     pub reset_type: ResetTypeByte,
//     pub power_down_time: Option<u8>,
// }

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum EcuResetResponse {
    #[frame(id_pat = "0x00 | 0x06..=0x3F | 0x7F")]
    IsoSaeReserved(u8),
    #[frame(id = ResetType::HardReset)]
    HardReset,
    #[frame(id = ResetType::KeyOffOnReset)]
    KeyOffOnReset,
    #[frame(id = ResetType::SoftReset)]
    SoftReset,
    #[frame(id = ResetType::EnableRapidPowerShutDown)]
    EnableRapidPowerShutDown(EnableRapidPowerShutDown),
    #[frame(id = ResetType::DisableRapidPowerShutDown)]
    DisableRapidPowerShutDown,
    #[frame(id_pat = "0x40..=0x5F")]
    VehicleManufacturerSpecific(u8),
    #[frame(id_pat = "0x60..=0x7E")]
    SystemSupplierSpecific(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct EnableRapidPowerShutDown {
    pub power_down_time: PowerDownTime,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum PowerDownTime {
    #[frame(id_pat = "0x00..=0xFE")]
    Valid(u8),
    #[frame(id = "0xFF")]
    FailureOrTimeNotAvailable,
}
