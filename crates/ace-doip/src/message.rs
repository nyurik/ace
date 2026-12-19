use ace_core::{FrameRead, FrameWrite, Writer};
use ace_proto::doip::constants::{DOIP_HEADER_LEN, DOIP_TYPE_OFFSET};
use automotive_diag::doip::PayloadType;

use crate::error::{DoipError, DoipValidationError};
use crate::header::DoipHeader;
use crate::payload::Payload;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct DoipMessage<'a> {
    pub header: DoipHeader,
    pub payload: Payload<'a>,
}

impl<'a> FrameRead<'a> for DoipMessage<'a> {
    type Error = DoipError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        // Payload type is at bytes 2-3 of the DoIP header
        if buf.len() < DOIP_HEADER_LEN {
            return Err(DoipError::Validation(DoipValidationError::FrameTooShort {
                actual: buf.len(),
            }));
        }

        let payload_type_raw =
            u16::from_be_bytes([buf[DOIP_TYPE_OFFSET], buf[DOIP_TYPE_OFFSET + 1]]);
        let payload_type = PayloadType::try_from(payload_type_raw).map_err(|_| {
            DoipError::Validation(DoipValidationError::UnknownPayloadType(payload_type_raw))
        })?;

        let header = DoipHeader::decode(buf)?;

        // The same inverse-version rule `validate_header` enforces.
        // shortcut: the declared payload length is not checked here, because a cursor can
        // hold bytes after this message. Upgrade to a length check when this decoder reads
        // framed input; until then, framed input goes through `decode_frame`.
        let version = u8::from(header.protocol_version);
        if header.inverse_protocol_version != !version {
            return Err(DoipError::Validation(
                DoipValidationError::InvalidInverseProtocolVersion {
                    version: header.protocol_version,
                    inverse: header.inverse_protocol_version,
                },
            ));
        }

        let payload = Payload::decode(payload_type, buf)?;

        Ok(Self { header, payload })
    }
}

impl FrameWrite for DoipMessage<'_> {
    type Error = DoipError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        self.header.encode(buf)?;
        self.payload.encode(buf)
    }
}
