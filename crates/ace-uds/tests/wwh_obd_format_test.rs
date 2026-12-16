//! The WWH-OBD DTC format identifier follows ISO 14229-1 Annex D.4: `0x02` is SAE J1939-73 and
//! `0x04` is SAE J2012-DA format 04, and any other byte decodes instead of being rejected.

use ace_core::codec::FrameRead;
use ace_uds::message::{ReadDtcInformationResponse, ReportWwhObdDtcByMaskRecordResponse};
use automotive_diag::uds::{DtcFormatIdentifier, DtcFormatIdentifierByte};

fn format_of(byte: u8) -> DtcFormatIdentifierByte {
    // sub-function 0x42, functional group, status mask, severity mask, format, no records
    let mut buf: &[u8] = &[0x42, 0x33, 0xFF, 0xE0, byte];
    match ReadDtcInformationResponse::decode(&mut buf).unwrap() {
        ReadDtcInformationResponse::ReportWwhObdDtcByMaskRecordResponse(
            ReportWwhObdDtcByMaskRecordResponse {
                dtc_format_identifier,
                ..
            },
        ) => dtc_format_identifier,
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn format_labels_match_iso_14229_1() {
    assert_eq!(
        format_of(0x02),
        DtcFormatIdentifierByte::Standard(DtcFormatIdentifier::SaeJ1939Format)
    );
    assert_eq!(
        format_of(0x04),
        DtcFormatIdentifierByte::Standard(DtcFormatIdentifier::SaeJ2012DaFormat04)
    );
}

#[test]
fn other_format_bytes_are_kept() {
    assert_eq!(u8::from(format_of(0x01)), 0x01);
    assert_eq!(u8::from(format_of(0x7E)), 0x7E);
}
