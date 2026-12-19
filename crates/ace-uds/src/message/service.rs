use ace_core::codec::{FrameRead, FrameWrite, Writer};
use ace_core::{CodecError, codec_err_str};
use automotive_diag::uds::POSITIVE_RESPONSE_SID_OFFSET;
use automotive_diag::uds2020::UdsServiceRequest;

use crate::UdsError;

/// Classification of the first byte of a diagnostic message.
///
/// The UDS variants store the *request* command. On the wire a response carries
/// [`UdsServiceRequest::response`] (the request SID | 0x40).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ServiceIdentifier {
    /// `0x00 | 0x3F | 0x40 | 0x80..=0x83 | 0x89..=0xB9 | 0xBF..=0xC2 | 0xC9..=0xF9 | 0xFF`
    NotApplicable(u8),
    /// `0x01..=0x0F`
    EmissionsSpecificServiceRequest(u8),
    /// `0x10..=0x3E | 0x84..=0x87`
    UdsServiceRequest(UdsServiceRequest),
    /// `0x41..=0x4F`
    EmissionsSpecificServicePositiveResponse(u8),
    /// `0x50..=0x7E | 0xC4..=0xC7`, the request command whose positive response SID this is.
    UdsServiceResponse(UdsServiceRequest),
    /// `0x7F`
    NegativeResponse,
    /// `0x88`
    ServiceRequests(u8),
    /// `0xBA..=0xBE`
    SystemSupplierServiceRequests(u8),
    /// `0xC3 | 0xC8`
    ServiceRequestsPositiveResponse(u8),
    /// `0xFA..=0xFE`
    SystemSupplierServiceRequestsPositiveResponse(u8),
}

impl<'a> FrameRead<'a> for ServiceIdentifier {
    type Error = UdsError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let byte = u8::decode(buf)?;
        let unknown = || {
            UdsError::from(CodecError::InvalidFrame(codec_err_str(
                "unknown discriminant",
            )))
        };
        match byte {
            0x00 | 0x3F | 0x40 | 0x80..=0x83 | 0x89..=0xB9 | 0xBF..=0xC2 | 0xC9..=0xF9 | 0xFF => {
                Ok(Self::NotApplicable(byte))
            }
            0x01..=0x0F => Ok(Self::EmissionsSpecificServiceRequest(byte)),
            0x10..=0x3E | 0x84..=0x87 => UdsServiceRequest::try_from(byte)
                .map(Self::UdsServiceRequest)
                .map_err(|_| unknown()),
            0x41..=0x4F => Ok(Self::EmissionsSpecificServicePositiveResponse(byte)),
            0x50..=0x7E | 0xC4..=0xC7 => {
                UdsServiceRequest::try_from(byte.wrapping_sub(POSITIVE_RESPONSE_SID_OFFSET))
                    .map(Self::UdsServiceResponse)
                    .map_err(|_| unknown())
            }
            0x7F => Ok(Self::NegativeResponse),
            0x88 => Ok(Self::ServiceRequests(byte)),
            0xBA..=0xBE => Ok(Self::SystemSupplierServiceRequests(byte)),
            0xC3 | 0xC8 => Ok(Self::ServiceRequestsPositiveResponse(byte)),
            0xFA..=0xFE => Ok(Self::SystemSupplierServiceRequestsPositiveResponse(byte)),
        }
    }
}

impl FrameWrite for ServiceIdentifier {
    type Error = UdsError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        self.discriminant().encode(buf).map_err(UdsError::from)
    }
}

impl From<ServiceIdentifier> for u8 {
    fn from(sid: ServiceIdentifier) -> Self {
        sid.discriminant()
    }
}

impl ServiceIdentifier {
    pub fn discriminant(&self) -> u8 {
        match self {
            ServiceIdentifier::UdsServiceRequest(cmd) => u8::from(*cmd),
            ServiceIdentifier::UdsServiceResponse(cmd) => cmd.response().to_repr(),
            ServiceIdentifier::NegativeResponse => 0x7F,
            ServiceIdentifier::NotApplicable(v)
            | ServiceIdentifier::EmissionsSpecificServiceRequest(v)
            | ServiceIdentifier::EmissionsSpecificServicePositiveResponse(v)
            | ServiceIdentifier::ServiceRequests(v)
            | ServiceIdentifier::SystemSupplierServiceRequests(v)
            | ServiceIdentifier::ServiceRequestsPositiveResponse(v)
            | ServiceIdentifier::SystemSupplierServiceRequestsPositiveResponse(v) => *v,
        }
    }
    /// Returns `true` if this service defines a sub-function byte at offset 1.
    ///
    /// Per ISO 14229, the following services carry a sub-function byte.
    /// Services excluded are those whose second byte is a data parameter
    /// rather than a sub-function - for example `ReadDataByIdentifier`
    /// uses a 2-byte DID, not a sub-function.
    #[must_use]
    pub fn has_sub_function(&self) -> bool {
        match self {
            ServiceIdentifier::UdsServiceRequest(cmd)
            | ServiceIdentifier::UdsServiceResponse(cmd) => matches!(
                cmd,
                UdsServiceRequest::DiagnosticSessionControl
                    | UdsServiceRequest::EcuReset
                    | UdsServiceRequest::SecurityAccess
                    | UdsServiceRequest::CommunicationControl
                    | UdsServiceRequest::Authentication
                    | UdsServiceRequest::TesterPresent
                    | UdsServiceRequest::ControlDtcSetting
                    | UdsServiceRequest::ResponseOnEvent
                    | UdsServiceRequest::LinkControl
                    | UdsServiceRequest::ReadDtcInformation
                    | UdsServiceRequest::RoutineControl
                    | UdsServiceRequest::ReadDataByPeriodicIdentifier
                    | UdsServiceRequest::DynamicallyDefineDataIdentifier
            ),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_round_trips_or_is_an_unknown_uds_command() {
        for byte in 0..=u8::MAX {
            let mut cursor: &[u8] = &[byte];
            match ServiceIdentifier::decode(&mut cursor) {
                Ok(sid) => {
                    assert!(cursor.is_empty());
                    assert_eq!(sid.discriminant(), byte);
                    let mut out = [0u8; 1];
                    let mut w: &mut [u8] = &mut out;
                    sid.encode(&mut w).unwrap();
                    assert_eq!(out[0], byte);
                }
                Err(_) => assert!(
                    matches!(byte, 0x10..=0x3E | 0x84..=0x87 | 0x50..=0x7E | 0xC4..=0xC7),
                    "{byte:#04X} is outside the UDS ranges"
                ),
            }
        }
    }

    #[test]
    fn responses_store_the_request_command() {
        let mut cursor: &[u8] = &[0x51];
        assert_eq!(
            ServiceIdentifier::decode(&mut cursor).unwrap(),
            ServiceIdentifier::UdsServiceResponse(UdsServiceRequest::EcuReset)
        );
        let mut cursor: &[u8] = &[0xC5];
        assert_eq!(
            ServiceIdentifier::decode(&mut cursor).unwrap(),
            ServiceIdentifier::UdsServiceResponse(UdsServiceRequest::ControlDtcSetting)
        );
        // 0x83 (AccessTimingParameter) stays unclassified.
        let mut cursor: &[u8] = &[0x83];
        assert_eq!(
            ServiceIdentifier::decode(&mut cursor).unwrap(),
            ServiceIdentifier::NotApplicable(0x83)
        );
    }
}
