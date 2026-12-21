use ace_macros::FrameCodec;
use automotive_diag::uds2020::DataIdentifierWord;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct WriteDataByIdentifierRequest<'a> {
    pub data_identifier: DataIdentifierWord,
    pub data_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct WriteDataByIdentifierResponse {
    pub data_identifier: DataIdentifierWord,
}
