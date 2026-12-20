use ace_core::FrameIter;
use ace_macros::FrameCodec;
use automotive_diag::uds::{
    DtcFormatIdentifierByte, DtcSeverityMask, DtcStatusMask, FunctionalGroupIdentifierByte,
};
use automotive_diag::uds2013::DtcSubFunction as DtcSubFunction2013;
use automotive_diag::uds2020::DtcSubFunction;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum ReadDtcInformationRequest {
    #[frame(id_pat = "0x00 | 0x1B..=0x41 | 0x43..=0x54 | 0x57..=0x7F")]
    IsoSaeReserved(u8),
    #[frame(id = DtcSubFunction::ReportNumberOfDtcByStatusMask)]
    ReportNumberOfDtcByStatusMaskRequest(ReportNumberOfDtcByStatusMaskRequest),
    #[frame(id = DtcSubFunction::ReportDtcByStatusMask)]
    ReportDtcByStatusMaskRequest(ReportDtcByStatusMaskRequest),
    #[frame(id = DtcSubFunction::ReportDtcSnapshotIdentifier)]
    ReportDtcSnapshotIdentificationRequest(ReportDtcSnapshotIdentificationRequest),
    #[frame(id = DtcSubFunction::ReportDtcSnapshotRecordByDtcNumber)]
    ReportDtcSnapshotRecordByDtcNumberRequest(ReportDtcSnapshotRecordByDtcNumberRequest),
    #[frame(id = DtcSubFunction::ReportDtcSnapshotRecordByRecordNumber)]
    ReportDtcStoredDataByRecordNumberRequest(ReportDtcStoredDataByRecordNumberRequest),
    #[frame(id = DtcSubFunction::ReportDtcExtendedDataRecordByDtcNumber)]
    ReportDtcExtDataRecordByDtcNumberRequest(ReportDtcExtDataRecordByDtcNumberRequest),
    #[frame(id = DtcSubFunction::ReportNumberOfDtcBySeverityMaskRecord)]
    ReportNumberOfDtcBySeverityMaskRecordRequest(ReportNumberOfDtcBySeverityMaskRecordRequest),
    #[frame(id = DtcSubFunction::ReportDtcBySeverityMaskRecord)]
    ReportDtcSeverityInformationRequest(ReportDtcSeverityInformationRequest),
    #[frame(id = DtcSubFunction::ReportSeverityInformationOfDtc)]
    ReportSeverityInformationOfDtcRequest(ReportSeverityInformationOfDtcRequest),
    #[frame(id = DtcSubFunction::ReportSupportedDtc)]
    ReportSupportedDtcRequest(ReportSupportedDtcRequest),
    #[frame(id = DtcSubFunction::ReportFirstTestFailedDtc)]
    ReportFirstTestFailedDtcRequest(ReportFirstTestFailedDtcRequest),
    #[frame(id = DtcSubFunction::ReportFirstConfirmedDtc)]
    ReportFirstConfirmedDtcRequest(ReportFirstConfirmedDtcRequest),
    #[frame(id = DtcSubFunction::ReportMostRecentTestFailedDtc)]
    ReportMostRecentTestFailedDtcRequest(ReportMostRecentTestFailedDtcRequest),
    #[frame(id = DtcSubFunction::ReportMostRecentConfirmedDtc)]
    ReportMostRecentConfirmedDtcRequest(ReportMostRecentConfirmedDtcRequest),
    // Report types 0x0F to 0x13 are the mirror-memory and emissions-OBD types of the 2013
    // edition. Each reuses the request layout of an existing report type, which is how this
    // codec reads them. NOT VERIFIED against the standard text: confirm the layouts and that
    // the 2020 edition still defines them before relying on them.
    #[frame(id = DtcSubFunction2013::ReportMirrorMemoryDtcByStatusMask)]
    ReportMirrorMemoryDtcByStatusMaskRequest(ReportMirrorMemoryDtcByStatusMaskRequest),
    #[frame(id = DtcSubFunction2013::ReportMirrorMemoryDtcExtendedDataRecordByDtcNumber)]
    ReportMirrorMemoryDtcExtDataRecordByDtcNumberRequest(
        ReportMirrorMemoryDtcExtDataRecordByDtcNumberRequest,
    ),
    #[frame(id = DtcSubFunction2013::ReportNumberOfMirrorMemoryDtcByStatusMask)]
    ReportNumberOfMirrorMemoryDtcByStatusMaskRequest(
        ReportNumberOfMirrorMemoryDtcByStatusMaskRequest,
    ),
    #[frame(id = DtcSubFunction2013::ReportNumberOfEmissionsRelatedObdDtcByStatusMask)]
    ReportNumberOfEmissionsObdDtcByStatusMaskRequest(
        ReportNumberOfEmissionsObdDtcByStatusMaskRequest,
    ),
    #[frame(id = DtcSubFunction2013::ReportEmissionsRelatedObdDtcByStatusMask)]
    ReportEmissionsObdDtcByStatusMaskRequest(ReportEmissionsObdDtcByStatusMaskRequest),
    #[frame(id = DtcSubFunction::ReportDtcFaultDetectionCounter)]
    ReportDtcFaultDetectionCounterRequest(ReportDtcFaultDetectionCounterRequest),
    #[frame(id = DtcSubFunction::ReportDtcWithPermanentStatus)]
    ReportDtcWithPermanentStatusRequest(ReportDtcWithPermanentStatusRequest),
    #[frame(id = DtcSubFunction::ReportDtcExtendedDataRecordByRecordNumber)]
    ReportDtcExtDataRecordByRecordNumberRequest(ReportDtcExtDataRecordByRecordNumberRequest),
    #[frame(id = DtcSubFunction::ReportUserDefMemoryDtcByStatusMask)]
    ReportUserDefMemoryDtcByStatusMaskRequest(ReportUserDefMemoryDtcByStatusMaskRequest),
    #[frame(id = DtcSubFunction::ReportUserDefMemoryDtcSnapshotRecordByDtcNumber)]
    ReportUserDefMemoryDtcSnapshotRecordByDtcNumberRequest(
        ReportUserDefMemoryDtcSnapshotRecordByDtcNumberRequest,
    ),
    #[frame(id = DtcSubFunction::ReportUserDefMemoryDtcExtendedDataRecordByDtcNumber)]
    ReportUserDefMemoryDtcExtDataRecordByDtcNumberRequest(
        ReportUserDefMemoryDtcExtDataRecordByDtcNumberRequest,
    ),
    #[frame(id = DtcSubFunction::ReportDtcExtendedDataRecordIdentification)]
    ReportSupportedDtcExtDataRecordRequest(ReportSupportedDtcExtDataRecordRequest),
    #[frame(id = DtcSubFunction::ReportWwhObdDtcByMaskRecord)]
    ReportWwhObdDtcByMaskRecordRequest(ReportWwhObdDtcByMaskRecordRequest),
    #[frame(id = DtcSubFunction::ReportWwhObdDtcWithPermanentStatus)]
    ReportWwhObdDtcWithPermanentStatusRequest(ReportWwhObdDtcWithPermanentStatusRequest),
    #[frame(id = DtcSubFunction::ReportDtcInformationByDtcReadinessGroupIdentifier)]
    ReportDtcInformationByDtcReadinessGroupIdentifierRequest(
        ReportDtcInformationByDtcReadinessGroupIdentifierRequest,
    ),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfDtcByStatusMaskRequest {
    pub dtc_status_mask: DtcStatusMask,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcByStatusMaskRequest {
    pub dtc_status_mask: DtcStatusMask,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcSnapshotIdentificationRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcSnapshotRecordByDtcNumberRequest {
    pub dtc_mask_record: [u8; 3],
    pub dtc_snapshot_record_number: DtcSnapshotRecordNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcStoredDataByRecordNumberRequest {
    pub dtc_stored_data_record_number: DtcStoredDataRecordNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcExtDataRecordByDtcNumberRequest {
    pub dtc_mask_record: [u8; 3],
    pub dtc_ext_data_record_number: DtcExtendedDataRecordNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfDtcBySeverityMaskRecordRequest {
    pub dtc_severity_mask_record: DtcSeverityMaskRecord,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcSeverityInformationRequest {
    pub dtc_severity_mask_record: DtcSeverityMaskRecord,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportSeverityInformationOfDtcRequest {
    pub dtc_mask_record: [u8; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportSupportedDtcRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportFirstTestFailedDtcRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportFirstConfirmedDtcRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMostRecentTestFailedDtcRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMostRecentConfirmedDtcRequest {}

/// Report type 0x0F. Layout NOT VERIFIED: modelled on `ReportDtcByStatusMaskRequest`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMirrorMemoryDtcByStatusMaskRequest {
    pub dtc_status_mask: DtcStatusMask,
}

/// Report type 0x10. Layout NOT VERIFIED: modelled on `ReportDtcExtDataRecordByDtcNumberRequest`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMirrorMemoryDtcExtDataRecordByDtcNumberRequest {
    pub dtc_mask_record: [u8; 3],
    pub dtc_ext_data_record_number: DtcExtendedDataRecordNumber,
}

/// Report type 0x11. Layout NOT VERIFIED: modelled on `ReportNumberOfDtcByStatusMaskRequest`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfMirrorMemoryDtcByStatusMaskRequest {
    pub dtc_status_mask: DtcStatusMask,
}

/// Report type 0x12. Layout NOT VERIFIED: modelled on `ReportNumberOfDtcByStatusMaskRequest`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfEmissionsObdDtcByStatusMaskRequest {
    pub dtc_status_mask: DtcStatusMask,
}

/// Report type 0x13. Layout NOT VERIFIED: modelled on `ReportDtcByStatusMaskRequest`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportEmissionsObdDtcByStatusMaskRequest {
    pub dtc_status_mask: DtcStatusMask,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcFaultDetectionCounterRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcWithPermanentStatusRequest {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcExtDataRecordByRecordNumberRequest {
    pub dtc_ext_data_record_number: DtcExtendedDataRecordNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportUserDefMemoryDtcByStatusMaskRequest {
    pub dtc_status_mask: DtcStatusMask,
    pub memory_selection: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportUserDefMemoryDtcSnapshotRecordByDtcNumberRequest {
    pub dtc_mask_record: [u8; 3],
    pub user_def_dtc_snapshot_record_number: DtcSnapshotRecordNumber,
    pub memory_selection: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportUserDefMemoryDtcExtDataRecordByDtcNumberRequest {
    pub dtc_mask_record: [u8; 3],
    pub user_def_dtc_ext_data_record_number: DtcExtendedDataRecordNumber,
    pub memory_selection: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportSupportedDtcExtDataRecordRequest {
    pub dtc_ext_data_record_number: DtcExtendedDataRecordNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportWwhObdDtcByMaskRecordRequest {
    pub functional_group_identifier: FunctionalGroupIdentifierByte,
    pub dtc_severity_mask_record: DtcSeverityMaskRecord,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportWwhObdDtcWithPermanentStatusRequest {
    pub functional_group_identifier: FunctionalGroupIdentifierByte,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcInformationByDtcReadinessGroupIdentifierRequest {
    pub functional_group_identifier: FunctionalGroupIdentifierByte,
    pub dtc_readiness_group_identifier: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum ReadDtcInformationResponse<'a> {
    #[frame(id = DtcSubFunction::ReportNumberOfDtcByStatusMask)]
    ReportNumberOfDtcByStatusMaskResponse(ReportNumberOfDtcByStatusMaskResponse),
    #[frame(id = DtcSubFunction::ReportDtcByStatusMask)]
    ReportDtcByStatusMaskResponse(ReportDtcByStatusMaskResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcSnapshotIdentifier)]
    ReportSnapshotIdentificationResponse(ReportSnapshotIdentificationResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcSnapshotRecordByDtcNumber)]
    ReportDtcSnapshotRecordByDtcNumberResponse(ReportDtcSnapshotRecordByDtcNumberResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcSnapshotRecordByRecordNumber)]
    ReportDtcStoredDataByRecordNumberResponse(ReportDtcStoredDataByRecordNumberResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcExtendedDataRecordByDtcNumber)]
    ReportDtcExtDataRecordByDtcNumberResponse(ReportDtcExtDataRecordByDtcNumberResponse<'a>),
    #[frame(id = DtcSubFunction::ReportNumberOfDtcBySeverityMaskRecord)]
    ReportNumberOfDtcBySeverityMaskRecordResponse(ReportNumberOfDtcBySeverityMaskRecordResponse),
    #[frame(id = DtcSubFunction::ReportDtcBySeverityMaskRecord)]
    ReportDtcBySeverityMaskRecordResponse(ReportDtcBySeverityMaskRecordResponse<'a>),
    #[frame(id = DtcSubFunction::ReportSeverityInformationOfDtc)]
    ReportSeverityInformationOfDtcResponse(ReportSeverityInformationOfDtcResponse<'a>),
    #[frame(id = DtcSubFunction::ReportSupportedDtc)]
    ReportSupportedDtcsResponse(ReportSupportedDtcsResponse<'a>),
    #[frame(id = DtcSubFunction::ReportFirstTestFailedDtc)]
    ReportFirstTestFailedDtcResponse(ReportFirstTestFailedDtcResponse<'a>),
    #[frame(id = DtcSubFunction::ReportFirstConfirmedDtc)]
    ReportFirstConfirmedDtcResponse(ReportFirstConfirmedDtcResponse<'a>),
    #[frame(id = DtcSubFunction::ReportMostRecentTestFailedDtc)]
    ReportMostRecentTestFailedDtcResponse(ReportMostRecentTestFailedDtcResponse<'a>),
    #[frame(id = DtcSubFunction::ReportMostRecentConfirmedDtc)]
    ReportMostRecentConfirmedDtcResponse(ReportMostRecentConfirmedDtcResponse<'a>),
    // Response layouts for 0x0F to 0x13 are NOT VERIFIED: each repeats the layout of the
    // report type it is modelled on (see the request types).
    #[frame(id = DtcSubFunction2013::ReportMirrorMemoryDtcByStatusMask)]
    ReportMirrorMemoryDtcByStatusMaskResponse(ReportMirrorMemoryDtcByStatusMaskResponse<'a>),
    #[frame(id = DtcSubFunction2013::ReportMirrorMemoryDtcExtendedDataRecordByDtcNumber)]
    ReportMirrorMemoryDtcExtDataRecordByDtcNumberResponse(
        ReportMirrorMemoryDtcExtDataRecordByDtcNumberResponse<'a>,
    ),
    #[frame(id = DtcSubFunction2013::ReportNumberOfMirrorMemoryDtcByStatusMask)]
    ReportNumberOfMirrorMemoryDtcByStatusMaskResponse(
        ReportNumberOfMirrorMemoryDtcByStatusMaskResponse,
    ),
    #[frame(id = DtcSubFunction2013::ReportNumberOfEmissionsRelatedObdDtcByStatusMask)]
    ReportNumberOfEmissionsObdDtcByStatusMaskResponse(
        ReportNumberOfEmissionsObdDtcByStatusMaskResponse,
    ),
    #[frame(id = DtcSubFunction2013::ReportEmissionsRelatedObdDtcByStatusMask)]
    ReportEmissionsObdDtcByStatusMaskResponse(ReportEmissionsObdDtcByStatusMaskResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcFaultDetectionCounter)]
    ReportDtcFaultDetectionCounterResponse(ReportDtcFaultDetectionCounterResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcWithPermanentStatus)]
    ReportDtcWithPermanentStatusResponse(ReportDtcWithPermanentStatusResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcExtendedDataRecordByRecordNumber)]
    ReportDtcExtDataRecordByRecordNumberResponse(ReportDtcExtDataRecordByRecordNumberResponse<'a>),
    #[frame(id = DtcSubFunction::ReportUserDefMemoryDtcByStatusMask)]
    ReportUserDefMemoryDtcByStatusMaskResponse(ReportUserDefMemoryDtcByStatusMaskResponse<'a>),
    #[frame(id = DtcSubFunction::ReportUserDefMemoryDtcSnapshotRecordByDtcNumber)]
    ReportUserDefMemoryDtcSnapshotRecordByDtcNumberResponse(
        ReportUserDefMemoryDtcSnapshotRecordByDtcNumberResponse<'a>,
    ),
    #[frame(id = DtcSubFunction::ReportUserDefMemoryDtcExtendedDataRecordByDtcNumber)]
    ReportUserDefMemoryDtcExtDataRecordByDtcNumberResponse(
        ReportUserDefMemoryDtcExtDataRecordByDtcNumberResponse<'a>,
    ),
    #[frame(id = DtcSubFunction::ReportDtcExtendedDataRecordIdentification)]
    ReportSupportedDtcExtDataRecordResponse(ReportSupportedDtcExtDataRecordResponse<'a>),
    #[frame(id = DtcSubFunction::ReportWwhObdDtcByMaskRecord)]
    ReportWwhObdDtcByMaskRecordResponse(ReportWwhObdDtcByMaskRecordResponse<'a>),
    #[frame(id = DtcSubFunction::ReportWwhObdDtcWithPermanentStatus)]
    ReportWwhObdDtcWithPermanentStatusResponse(ReportWwhObdDtcWithPermanentStatusResponse<'a>),
    #[frame(id = DtcSubFunction::ReportDtcInformationByDtcReadinessGroupIdentifier)]
    ReportDtcInformationByReadinessGroupIdentifierResponse(
        ReportDtcInformationByReadinessGroupIdentifierResponse<'a>,
    ),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfDtcByStatusMaskResponse {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_format_identifier: DtcFormatIdentifierByte,
    pub dtc_count: [u8; 2],
}

/// Report type 0x0F response. NOT VERIFIED: modelled on `ReportDtcByStatusMaskResponse`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMirrorMemoryDtcByStatusMaskResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_record: FrameIter<'a, DtcAndStatusRecord>,
}

/// Report type 0x10 response. NOT VERIFIED: modelled on `ReportDtcExtDataRecordByDtcNumberResponse`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMirrorMemoryDtcExtDataRecordByDtcNumberResponse<'a> {
    pub dtc_and_status_record: DtcAndStatusRecord,
    pub dtc_ext_data_records: FrameIter<'a, DtcExtDataRecord<'a>>,
}

/// Report type 0x11 response. NOT VERIFIED: modelled on `ReportNumberOfDtcByStatusMaskResponse`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfMirrorMemoryDtcByStatusMaskResponse {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_format_identifier: DtcFormatIdentifierByte,
    pub dtc_count: [u8; 2],
}

/// Report type 0x12 response. NOT VERIFIED: modelled on `ReportNumberOfDtcByStatusMaskResponse`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfEmissionsObdDtcByStatusMaskResponse {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_format_identifier: DtcFormatIdentifierByte,
    pub dtc_count: [u8; 2],
}

/// Report type 0x13 response. NOT VERIFIED: modelled on `ReportDtcByStatusMaskResponse`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportEmissionsObdDtcByStatusMaskResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_record: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportNumberOfDtcBySeverityMaskRecordResponse {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_format_identifier: DtcFormatIdentifierByte,
    pub dtc_count: [u8; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcByStatusMaskResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_record: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcAndStatusRecord {
    pub dtc_record: [u8; 3],
    pub status_of_dtc: DtcStatusMask,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportSupportedDtcsResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportFirstTestFailedDtcResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportFirstConfirmedDtcResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMostRecentTestFailedDtcResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMostRecentConfirmedDtcResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcWithPermanentStatusResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportSnapshotIdentificationResponse<'a> {
    pub dtc_records: FrameIter<'a, DtcRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcRecord {
    pub dtc_record: [u8; 3],
    pub dtc_snapshot_record_number: DtcSnapshotRecordNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcSnapshotRecordByDtcNumberResponse<'a> {
    pub dtc_and_status_record: DtcAndStatusRecord,
    pub dtc_snapshot_records: FrameIter<'a, DtcSnapshotRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcSnapshotRecord<'a> {
    pub dtc_snapshot_record_number: DtcSnapshotRecordNumber,
    pub dtc_snapshot_record_number_of_identifiers: u8,
    pub dtc_snapshot_record: FrameIter<'a, DataRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcStoredDataByRecordNumberResponse<'a> {
    pub dtc_stored_data_records: FrameIter<'a, DtcStoredDataRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcStoredDataRecord<'a> {
    pub dtc_stored_data_record_number: DtcStoredDataRecordNumber,
    pub dtc_and_status_record: DtcAndStatusRecord,
    pub dtc_stored_data_record_number_of_identifiers: u8,
    pub dtc_stored_data_record: FrameIter<'a, DataRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcExtDataRecordByDtcNumberResponse<'a> {
    pub dtc_and_status_record: DtcAndStatusRecord,
    pub dtc_ext_data_records: FrameIter<'a, DtcExtDataRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcExtDataRecord<'a> {
    pub dtc_ext_data_record_number: DtcExtendedDataRecordNumber,
    pub dtc_ext_data_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcBySeverityMaskRecordResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_severity_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportSeverityInformationOfDtcResponse<'a> {
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_severity_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcFaultDetectionCounterResponse<'a> {
    pub dtc_fault_detection_counter_record: FrameIter<'a, DtcFaultDetectionRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcExtDataRecordByRecordNumberResponse<'a> {
    pub dtc_ext_data_record_number: DtcExtendedDataRecordNumber,
    pub dtc_and_status_records: FrameIter<'a, ExtDtcAndStatusRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ExtDtcAndStatusRecord<'a> {
    pub dtc_and_status_record: DtcAndStatusRecord,
    pub dtc_ext_data_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportUserDefMemoryDtcByStatusMaskResponse<'a> {
    pub memory_selection: u8,
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_and_status_record: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportUserDefMemoryDtcSnapshotRecordByDtcNumberResponse<'a> {
    pub memory_selection: u8,
    pub dtc_and_status_record: DtcAndStatusRecord,
    pub user_def_dtc_snapshot_records: FrameIter<'a, UserDefDTCSnapshotRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct UserDefDTCSnapshotRecord<'a> {
    pub user_def_dtc_snapshot_record_number: DtcSnapshotRecordNumber,
    pub dtc_snapshot_record_number_of_identifiers: u8,
    pub user_def_dtc_snapshot_record: FrameIter<'a, DataRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportUserDefMemoryDtcExtDataRecordByDtcNumberResponse<'a> {
    pub memory_selection: u8,
    pub dtc_and_status_record: DtcAndStatusRecord,
    pub dtc_ext_data_record: FrameIter<'a, DtcExtDataRecord<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportSupportedDtcExtDataRecordResponse<'a> {
    pub memory_selection: u8,
    pub dtc_ext_data_record_number: Option<u8>,
    pub dtc_ext_data_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportWwhObdDtcByMaskRecordResponse<'a> {
    pub functional_group_identifier: FunctionalGroupIdentifierByte,
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_severity_availability_mask: u8,
    pub dtc_format_identifier: DtcFormatIdentifierByte,
    pub dtc_and_severity_records: FrameIter<'a, DtcAndSeverityRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportWwhObdDtcWithPermanentStatusResponse<'a> {
    pub functional_group_identifier: FunctionalGroupIdentifierByte,
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_format_identifier: DtcFormatIdentifierByte,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcInformationByReadinessGroupIdentifierResponse<'a> {
    pub functional_group_identifier: FunctionalGroupIdentifierByte,
    pub dtc_status_availability_mask: DtcStatusMask,
    pub dtc_format_identifier: u8,
    pub dtc_readiness_group_identifier: u8,
    pub dtc_and_status_records: FrameIter<'a, DtcAndStatusRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum DtcSnapshotRecordNumber {
    #[frame(id_pat = "0x00 | 0xF0")]
    ReservedForLegislation(u8),
    #[frame(id_pat = "0x01..=0xEF | 0xF0..=0xFE")]
    VehicleManufacturerSpecific(u8),
    #[frame(id = 0xFF)]
    AllDtcSnapshotRecords,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum UserDefDtcSnapshotRecordNumber {
    #[frame(id_pat = "0x00..=0xFE")]
    VehicleManufacturerSpecific(u8),
    #[frame(id = 0xFF)]
    AllUserDefDtcSnapshotRecords,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum DtcStoredDataRecordNumber {
    #[frame(id = 0x00)]
    ReservedForLegislation,
    #[frame(id_pat = "0x01..=0xFE")]
    VehicleManufacturerSpecific(u8),
    #[frame(id = 0xFF)]
    AllDtcStoredDataRecords,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum DtcExtendedDataRecordNumber {
    #[frame(id_pat = "0x00 | 0xF0..=0xFD")]
    IsoSaeReserved(u8),
    #[frame(id_pat = "0x01..=0x8F")]
    VehicleManufacturerSpecific(u8),
    #[frame(id_pat = "0x90..=0x9F")]
    RegulatedEmissionsObdDtcExtDataRecords(u8),
    #[frame(id_pat = "0xA0..=0xEF")]
    RegulatedDtcExtDataREcord(u8),
    #[frame(id = 0xFE)]
    AllRegulatedEmissionsObdDtcExtDataRecords,
    #[frame(id = 0xFF)]
    AllDtcExtDataRecords,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum UserDefDtcExtendedDataRecordNumber {
    #[frame(id_pat = "0x00")]
    IsoSaeReserved(u8),
    #[frame(id_pat = "0x01..=0xFE")]
    VehicleManufacturerSpecific(u8),
    #[frame(id = 0xFF)]
    AllUserDefDtcExtDataRecords,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcSeverityMaskRecord {
    pub dtc_severity_mask: DtcSeverityMask,
    pub dtc_status_mask: DtcStatusMask,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcAndSeverityRecord {
    pub dtc_severity: DtcSeverityMask,
    pub dtc_functional_unit: u8,
    pub dtc_record: [u8; 3],
    pub status_of_dtc: DtcStatusMask,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DtcFaultDetectionRecord {
    pub dtc_record: [u8; 3],
    pub counter: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DataRecord<'a> {
    pub data_identifier: [u8; 2],
    pub data: &'a [u8],
}
