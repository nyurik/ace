use ace_core::{FrameIter, FrameRead};
use ace_macros::{FrameCodec, FrameWrite};
use automotive_diag::uds::DataDefinitionType;
use automotive_diag::uds2020::DataIdentifierWord;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum DynamicallyDefineDataIdentifierRequest<'a> {
    #[frame(id_pat = "0x00 | 0x04..=0x7F")]
    IsoSaeReserved(u8),
    #[frame(id = DataDefinitionType::DefineByIdentifier)]
    DefineByIdentifierRequest(DefineByIdentifierRequest<'a>),
    #[frame(id = DataDefinitionType::DefineByMemoryAddress)]
    DefineByMemoryAddressRequest(DefineByMemoryAddressRequest<'a>),
    #[frame(id = DataDefinitionType::ClearDynamicallyDefinedDataIdentifier)]
    ClearDynamicallyDefinedDataIdentifier(ClearDynamicallyDefinedDataIdentifier),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DefineByIdentifierRequest<'a> {
    pub dynamically_defined_data_identifier: DataIdentifierWord,
    pub source_data: FrameIter<'a, SourceData>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameWrite)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DefineByMemoryAddressRequest<'a> {
    pub dynamically_defined_data_identifier: DataIdentifierWord,
    pub address_and_length_format_identifier: u8,
    pub memory_data: FrameIter<'a, MemoryData<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ClearDynamicallyDefinedDataIdentifier {
    pub dynamically_defined_data_identifier: DataIdentifierWord,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct MemoryData<'a> {
    pub memory_address: &'a [u8],
    pub memory_size: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct SourceData {
    pub source_data_identifier: DataIdentifierWord,
    pub position_in_source_data_record: u8,
    pub memory_size: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DynamicallyDefineDataIdentifierResponse {
    pub definition_type: DataDefinitionType,
    pub dynamically_defined_data_identifier: DataIdentifierWord,
}

impl<'a> FrameRead<'a> for DefineByMemoryAddressRequest<'a> {
    type Error = UdsError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let dynamically_defined_data_identifier = DataIdentifierWord::decode(buf)?;
        let address_and_length_format_identifier = u8::decode(buf)?;

        let memory_address_length = (address_and_length_format_identifier & 0x0F) as usize;
        let memory_size_length = (address_and_length_format_identifier >> 4) as usize;
        let stride = memory_address_length + memory_size_length;

        // Truncate to the largest multiple of stride that fits in the buffer,
        // discarding any trailing bytes that don't form a complete record.
        let memory_data_len = buf.len().checked_div(stride).unwrap_or(0) * stride;

        let memory_data = FrameIter::new(&buf[..memory_data_len]);
        *buf = &buf[memory_data_len..];

        Ok(Self {
            dynamically_defined_data_identifier,
            address_and_length_format_identifier,
            memory_data,
        })
    }
}
