use ace_macros::FrameCodec;
use automotive_diag::uds::PeriodicTransmissionModeByte;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReadDataByPeriodicIdentifierRequest<'a> {
    pub transmission_mode: PeriodicTransmissionModeByte,
    pub periodic_data_identifiers: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReadDataByPeriodicIdentifierResponse {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReadDataByPeriodicIdentifierResponseData<'a> {
    pub periodic_data_identifier: u8,
    pub data_record: &'a [u8],
}
