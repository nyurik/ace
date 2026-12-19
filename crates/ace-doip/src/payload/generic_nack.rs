use ace_macros::FrameCodec;
use automotive_diag::doip::NackCodeByte;

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct GenericNack {
    pub nack_code: NackCodeByte,
}
