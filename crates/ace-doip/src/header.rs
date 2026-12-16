use ace_core::{FrameRead, codec_err_str};
use ace_macros::FrameWrite;
use automotive_diag::ByteWrapper;
use automotive_diag::doip::{PayloadType, ProtocolVersionByte};

use crate::error::DoipError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameWrite)]
#[frame(error = DoipError)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct DoipHeader {
    pub protocol_version: ProtocolVersionByte,
    pub inverse_protocol_version: u8,
    pub payload_type: PayloadType,
    pub payload_length: u32,
}

/// Reserved protocol version byte (`automotive_diag` does not name it).
const RESERVED_VERSION: u8 = 0x00;
/// Default protocol version byte, valid in vehicle identification requests
/// (`automotive_diag` does not name it).
const DEFAULT_VERSION: u8 = 0xFF;

/// Returns the version if it is one of the values this crate has always accepted: the four ISO
/// 13400 versions plus the reserved (`0x00`) and default (`0xFF`) bytes.
#[must_use]
pub fn supported_protocol_version(byte: u8) -> Option<ProtocolVersionByte> {
    match ProtocolVersionByte::from(byte) {
        ByteWrapper::Extended(v) if v != RESERVED_VERSION && v != DEFAULT_VERSION => None,
        version => Some(version),
    }
}

impl<'a> FrameRead<'a> for DoipHeader {
    type Error = DoipError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let version_byte = u8::decode(buf)?;
        let protocol_version = supported_protocol_version(version_byte).ok_or_else(|| {
            ace_core::CodecError::InvalidFrame(codec_err_str("unknown discriminant"))
        })?;
        let inverse_protocol_version = u8::decode(buf)?;
        let payload_type = PayloadType::decode(buf)?;
        let payload_length = u32::decode(buf)?;
        Ok(Self {
            protocol_version,
            inverse_protocol_version,
            payload_type,
            payload_length,
        })
    }
}
