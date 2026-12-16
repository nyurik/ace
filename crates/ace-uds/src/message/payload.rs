use automotive_diag::uds::UdsCommand;

use crate::message::*;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum UdsPayload<'a> {
    DiagnosticSessionControlRequest(DiagnosticSessionControlRequest),
    DiagnosticSessionControlResponse(DiagnosticSessionControlResponse),
    RequestTransferExitRequest(RequestTransferExitRequest<'a>),
    RequestTransferExitResponse(RequestTransferExitResponse<'a>),
    TransferDataRequest(TransferDataRequest<'a>),
    TransferDataResponse(TransferDataResponse<'a>),
    EcuResetRequest(EcuResetRequest),
    EcuResetResponse(EcuResetResponse),
    RequestFileTransferRequest(RequestFileTransferRequest<'a>),
    RequestFileTransferResponse(RequestFileTransferResponse<'a>),
    SecurityAccessRequest(SecurityAccessRequest<'a>),
    SecurityAccessResponse(SecurityAccessResponse<'a>),
    CommunicationControlRequest(CommunicationControlRequest),
    CommunicationControlResponse(CommunicationControlResponse),
    AuthenticationRequest(AuthenticationRequest<'a>),
    AuthenticationResponse(AuthenticationResponse<'a>),
    TesterPresentRequest(TesterPresentRequest),
    TesterPresentResponse(TesterPresentResponse),
    ControlDTCSettingRequest(ControlDTCSettingRequest<'a>),
    ControlDTCSettingResponse(ControlDTCSettingResponse),
    ResponseOnEventRequest(ResponseOnEventRequest<'a>),
    ResponseOnEventResponse(ResponseOnEventResponse<'a>),
    LinkControlRequest(LinkControlRequest),
    LinkControlResponse(LinkControlResponse),
    SecuredDataTransmissionRequest(SecuredDataTransmissionRequest<'a>),
    SecuredDataTransmissionResponse(SecuredDataTransmissionResponse<'a>),
    RoutineControlRequest(RoutineControlRequest<'a>),
    RoutineControlResponse(RoutineControlResponse<'a>),
    InputOutputControlByIdentifierRequest(InputOutputControlByIdentifierRequest<'a>),
    InputOutputControlByIdentifierResponse(InputOutputControlByIdentifierResponse<'a>),
    ReadDataByIdentifierRequest(ReadDataByIdentifierRequest<'a>),
    ReadDataByIdentifierResponse(ReadDataByIdentifierResponse<'a>),
    ReadMemoryByAddressRequest(ReadMemoryByAddressRequest<'a>),
    ReadMemoryByAddressResponse(ReadMemoryByAddressResponse<'a>),
    ReadScalingDataByIdentifierRequest(ReadScalingDataByIdentifierRequest<'a>),
    ReadScalingDataByIdentifierResponse(ReadScalingDataByIdentifierResponse<'a>),
    ReadDataByPeriodicIdentifierRequest(ReadDataByPeriodicIdentifierRequest<'a>),
    ReadDataByPeriodicIdentifierResponse(ReadDataByPeriodicIdentifierResponse),
    ReadDataByPeriodicIdentifierResponseData(ReadDataByPeriodicIdentifierResponseData<'a>),
    DynamicallyDefineDataIdentifierRequest(DynamicallyDefineDataIdentifierRequest<'a>),
    DynamicallyDefineDataIdentifierResponse(DynamicallyDefineDataIdentifierResponse),
    WriteDataByIdentifierRequest(WriteDataByIdentifierRequest<'a>),
    WriteDataByIdentifierResponse(WriteDataByIdentifierResponse),
    WriteMemoryByAddressRequest(WriteMemoryByAddressRequest<'a>),
    WriteMemoryByAddressResponse(WriteMemoryByAddressResponse<'a>),
    ReadDTCInformationRequest(ReadDtcInformationRequest),
    ReadDTCInformationResponse(ReadDtcInformationResponse<'a>),
    RequestDownloadRequest(RequestDownloadRequest<'a>),
    RequestDownloadResponse(RequestDownloadResponse<'a>),
    RequestUploadRequest(RequestUploadRequest<'a>),
    RequestUploadResponse(RequestUploadResponse<'a>),
    NegativeResponse(NegativeResponse),
    ClearDiagnosticInformationRequest(ClearDiagnosticInformationRequest),
    ClearDiagnosticInformationResponse(ClearDiagnosticInformationResponse),
}

// region: Payload codec

impl<'a> UdsPayload<'a> {
    pub fn decode(sid: Option<ServiceIdentifier>, buf: &mut &'a [u8]) -> Result<Self, UdsError> {
        match sid {
            None => Ok(UdsPayload::ReadDataByPeriodicIdentifierResponseData(
                ReadDataByPeriodicIdentifierResponseData::decode(buf)?,
            )),

            Some(sid) => match sid {
                ServiceIdentifier::UdsServiceRequest(UdsCommand::DiagnosticSessionControl) => {
                    Ok(UdsPayload::DiagnosticSessionControlRequest(
                        DiagnosticSessionControlRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::DiagnosticSessionControl) => {
                    Ok(UdsPayload::DiagnosticSessionControlResponse(
                        DiagnosticSessionControlResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ECUReset) => {
                    Ok(UdsPayload::EcuResetRequest(EcuResetRequest::decode(buf)?))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ECUReset) => {
                    Ok(UdsPayload::EcuResetResponse(EcuResetResponse::decode(buf)?))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::SecurityAccess) => Ok(
                    UdsPayload::SecurityAccessRequest(SecurityAccessRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::SecurityAccess) => Ok(
                    UdsPayload::SecurityAccessResponse(SecurityAccessResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::CommunicationControl) => {
                    Ok(UdsPayload::CommunicationControlRequest(
                        CommunicationControlRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::CommunicationControl) => {
                    Ok(UdsPayload::CommunicationControlResponse(
                        CommunicationControlResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::Authentication) => Ok(
                    UdsPayload::AuthenticationRequest(AuthenticationRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::Authentication) => Ok(
                    UdsPayload::AuthenticationResponse(AuthenticationResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::TesterPresent) => Ok(
                    UdsPayload::TesterPresentRequest(TesterPresentRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::TesterPresent) => Ok(
                    UdsPayload::TesterPresentResponse(TesterPresentResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ControlDTCSetting) => Ok(
                    UdsPayload::ControlDTCSettingRequest(ControlDTCSettingRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ControlDTCSetting) => Ok(
                    UdsPayload::ControlDTCSettingResponse(ControlDTCSettingResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ResponseOnEvent) => Ok(
                    UdsPayload::ResponseOnEventRequest(ResponseOnEventRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ResponseOnEvent) => Ok(
                    UdsPayload::ResponseOnEventResponse(ResponseOnEventResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::LinkControl) => Ok(
                    UdsPayload::LinkControlRequest(LinkControlRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::LinkControl) => Ok(
                    UdsPayload::LinkControlResponse(LinkControlResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::SecuredDataTransmission) => {
                    Ok(UdsPayload::SecuredDataTransmissionRequest(
                        SecuredDataTransmissionRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::SecuredDataTransmission) => {
                    Ok(UdsPayload::SecuredDataTransmissionResponse(
                        SecuredDataTransmissionResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::RoutineControl) => Ok(
                    UdsPayload::RoutineControlRequest(RoutineControlRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::RoutineControl) => Ok(
                    UdsPayload::RoutineControlResponse(RoutineControlResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(
                    UdsCommand::InputOutputControlByIdentifier,
                ) => Ok(UdsPayload::InputOutputControlByIdentifierRequest(
                    InputOutputControlByIdentifierRequest::decode(buf)?,
                )),
                ServiceIdentifier::UdsServiceResponse(
                    UdsCommand::InputOutputControlByIdentifier,
                ) => Ok(UdsPayload::InputOutputControlByIdentifierResponse(
                    InputOutputControlByIdentifierResponse::decode(buf)?,
                )),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ReadDataByIdentifier) => {
                    Ok(UdsPayload::ReadDataByIdentifierRequest(
                        ReadDataByIdentifierRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ReadDataByIdentifier) => {
                    Ok(UdsPayload::ReadDataByIdentifierResponse(
                        ReadDataByIdentifierResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ReadMemoryByAddress) => {
                    Ok(UdsPayload::ReadMemoryByAddressRequest(
                        ReadMemoryByAddressRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ReadMemoryByAddress) => {
                    Ok(UdsPayload::ReadMemoryByAddressResponse(
                        ReadMemoryByAddressResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ReadScalingDataByIdentifier) => {
                    Ok(UdsPayload::ReadScalingDataByIdentifierRequest(
                        ReadScalingDataByIdentifierRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ReadScalingDataByIdentifier) => {
                    Ok(UdsPayload::ReadScalingDataByIdentifierResponse(
                        ReadScalingDataByIdentifierResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ReadDataByPeriodicIdentifier) => {
                    Ok(UdsPayload::ReadDataByPeriodicIdentifierRequest(
                        ReadDataByPeriodicIdentifierRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ReadDataByPeriodicIdentifier) => {
                    Ok(UdsPayload::ReadDataByPeriodicIdentifierResponse(
                        ReadDataByPeriodicIdentifierResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(
                    UdsCommand::DynamicallyDefineDataIdentifier,
                ) => Ok(UdsPayload::DynamicallyDefineDataIdentifierRequest(
                    DynamicallyDefineDataIdentifierRequest::decode(buf)?,
                )),
                ServiceIdentifier::UdsServiceResponse(
                    UdsCommand::DynamicallyDefineDataIdentifier,
                ) => Ok(UdsPayload::DynamicallyDefineDataIdentifierResponse(
                    DynamicallyDefineDataIdentifierResponse::decode(buf)?,
                )),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::WriteDataByIdentifier) => {
                    Ok(UdsPayload::WriteDataByIdentifierRequest(
                        WriteDataByIdentifierRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::WriteDataByIdentifier) => {
                    Ok(UdsPayload::WriteDataByIdentifierResponse(
                        WriteDataByIdentifierResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::WriteMemoryByAddress) => {
                    Ok(UdsPayload::WriteMemoryByAddressRequest(
                        WriteMemoryByAddressRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::WriteMemoryByAddress) => {
                    Ok(UdsPayload::WriteMemoryByAddressResponse(
                        WriteMemoryByAddressResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ClearDiagnosticInformation) => {
                    Ok(UdsPayload::ClearDiagnosticInformationRequest(
                        ClearDiagnosticInformationRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ClearDiagnosticInformation) => {
                    Ok(UdsPayload::ClearDiagnosticInformationResponse(
                        ClearDiagnosticInformationResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::ReadDTCInformation) => Ok(
                    UdsPayload::ReadDTCInformationRequest(ReadDtcInformationRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::ReadDTCInformation) => {
                    Ok(UdsPayload::ReadDTCInformationResponse(
                        ReadDtcInformationResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::RequestDownload) => Ok(
                    UdsPayload::RequestDownloadRequest(RequestDownloadRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::RequestDownload) => Ok(
                    UdsPayload::RequestDownloadResponse(RequestDownloadResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::RequestUpload) => Ok(
                    UdsPayload::RequestUploadRequest(RequestUploadRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::RequestUpload) => Ok(
                    UdsPayload::RequestUploadResponse(RequestUploadResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::TransferData) => Ok(
                    UdsPayload::TransferDataRequest(TransferDataRequest::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceResponse(UdsCommand::TransferData) => Ok(
                    UdsPayload::TransferDataResponse(TransferDataResponse::decode(buf)?),
                ),
                ServiceIdentifier::UdsServiceRequest(UdsCommand::RequestTransferExit) => {
                    Ok(UdsPayload::RequestTransferExitRequest(
                        RequestTransferExitRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::RequestTransferExit) => {
                    Ok(UdsPayload::RequestTransferExitResponse(
                        RequestTransferExitResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceRequest(UdsCommand::RequestFileTransfer) => {
                    Ok(UdsPayload::RequestFileTransferRequest(
                        RequestFileTransferRequest::decode(buf)?,
                    ))
                }
                ServiceIdentifier::UdsServiceResponse(UdsCommand::RequestFileTransfer) => {
                    Ok(UdsPayload::RequestFileTransferResponse(
                        RequestFileTransferResponse::decode(buf)?,
                    ))
                }
                ServiceIdentifier::NegativeResponse => {
                    Ok(UdsPayload::NegativeResponse(NegativeResponse::decode(buf)?))
                }
                _ => Err(UdsError::Validation(ValidationError::UnsupportedService(
                    sid.discriminant(),
                ))),
            },
        }
    }
}

impl FrameWrite for UdsPayload<'_> {
    type Error = UdsError;

    fn encode<W: ace_core::codec::Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        match self {
            UdsPayload::DiagnosticSessionControlRequest(inner) => inner.encode(buf),
            UdsPayload::DiagnosticSessionControlResponse(inner) => inner.encode(buf),
            UdsPayload::EcuResetRequest(inner) => inner.encode(buf),
            UdsPayload::EcuResetResponse(inner) => inner.encode(buf),
            UdsPayload::SecurityAccessRequest(inner) => inner.encode(buf),
            UdsPayload::SecurityAccessResponse(inner) => inner.encode(buf),
            UdsPayload::CommunicationControlRequest(inner) => inner.encode(buf),
            UdsPayload::CommunicationControlResponse(inner) => inner.encode(buf),
            UdsPayload::AuthenticationRequest(inner) => inner.encode(buf),
            UdsPayload::AuthenticationResponse(inner) => inner.encode(buf),
            UdsPayload::TesterPresentRequest(inner) => inner.encode(buf),
            UdsPayload::TesterPresentResponse(inner) => inner.encode(buf),
            UdsPayload::ControlDTCSettingRequest(inner) => inner.encode(buf),
            UdsPayload::ControlDTCSettingResponse(inner) => inner.encode(buf),
            UdsPayload::ResponseOnEventRequest(inner) => inner.encode(buf),
            UdsPayload::ResponseOnEventResponse(inner) => inner.encode(buf),
            UdsPayload::LinkControlRequest(inner) => inner.encode(buf),
            UdsPayload::LinkControlResponse(inner) => inner.encode(buf),
            UdsPayload::SecuredDataTransmissionRequest(inner) => inner.encode(buf),
            UdsPayload::SecuredDataTransmissionResponse(inner) => inner.encode(buf),
            UdsPayload::RoutineControlRequest(inner) => inner.encode(buf),
            UdsPayload::RoutineControlResponse(inner) => inner.encode(buf),
            UdsPayload::InputOutputControlByIdentifierRequest(inner) => inner.encode(buf),
            UdsPayload::InputOutputControlByIdentifierResponse(inner) => inner.encode(buf),
            UdsPayload::ReadDataByIdentifierRequest(inner) => inner.encode(buf),
            UdsPayload::ReadDataByIdentifierResponse(inner) => inner.encode(buf),
            UdsPayload::ReadMemoryByAddressRequest(inner) => inner.encode(buf),
            UdsPayload::ReadMemoryByAddressResponse(inner) => inner.encode(buf),
            UdsPayload::ReadScalingDataByIdentifierRequest(inner) => inner.encode(buf),
            UdsPayload::ReadScalingDataByIdentifierResponse(inner) => inner.encode(buf),
            UdsPayload::ReadDataByPeriodicIdentifierRequest(inner) => inner.encode(buf),
            UdsPayload::ReadDataByPeriodicIdentifierResponse(inner) => inner.encode(buf),
            UdsPayload::ReadDataByPeriodicIdentifierResponseData(inner) => inner.encode(buf),
            UdsPayload::DynamicallyDefineDataIdentifierRequest(inner) => inner.encode(buf),
            UdsPayload::DynamicallyDefineDataIdentifierResponse(inner) => inner.encode(buf),
            UdsPayload::WriteDataByIdentifierRequest(inner) => inner.encode(buf),
            UdsPayload::WriteDataByIdentifierResponse(inner) => inner.encode(buf),
            UdsPayload::WriteMemoryByAddressRequest(inner) => inner.encode(buf),
            UdsPayload::WriteMemoryByAddressResponse(inner) => inner.encode(buf),
            UdsPayload::ClearDiagnosticInformationRequest(inner) => inner.encode(buf),
            UdsPayload::ClearDiagnosticInformationResponse(inner) => inner.encode(buf),
            UdsPayload::ReadDTCInformationRequest(inner) => inner.encode(buf),
            UdsPayload::ReadDTCInformationResponse(inner) => inner.encode(buf),
            UdsPayload::RequestDownloadRequest(inner) => inner.encode(buf),
            UdsPayload::RequestDownloadResponse(inner) => inner.encode(buf),
            UdsPayload::RequestUploadRequest(inner) => inner.encode(buf),
            UdsPayload::RequestUploadResponse(inner) => inner.encode(buf),
            UdsPayload::TransferDataRequest(inner) => inner.encode(buf),
            UdsPayload::TransferDataResponse(inner) => inner.encode(buf),
            UdsPayload::RequestTransferExitRequest(inner) => inner.encode(buf),
            UdsPayload::RequestTransferExitResponse(inner) => inner.encode(buf),
            UdsPayload::RequestFileTransferRequest(inner) => inner.encode(buf),
            UdsPayload::RequestFileTransferResponse(inner) => inner.encode(buf),
            UdsPayload::NegativeResponse(inner) => inner.encode(buf),
        }
    }
}

// endregion: Payload codec
