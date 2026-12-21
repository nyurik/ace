use ace_core::FrameIter;
use ace_macros::FrameCodec;
use automotive_diag::uds2020::DataIdentifierWord;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReadDataByIdentifierRequest<'a> {
    pub data_identifiers: FrameIter<'a, DataIdentifierWord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReadDataByIdentifierResponse<'a> {
    pub data_identifier_responses: FrameIter<'a, DataIdentifierResponse<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DataIdentifierResponse<'a> {
    pub data_identifier: DataIdentifierWord,
    pub data_record: &'a [u8],
}
