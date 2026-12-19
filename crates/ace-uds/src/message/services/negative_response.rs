use ace_macros::FrameCodec;

use crate::UdsError;
use crate::message::ServiceIdentifier;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct NegativeResponse {
    pub request_sid: ServiceIdentifier,
    pub response_code: automotive_diag::uds2020::NegativeResponseCode,
}
