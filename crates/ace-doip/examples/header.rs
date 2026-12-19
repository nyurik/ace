use ace_core::{FrameRead, FrameWrite};
use ace_doip::automotive_diag::doip::{PayloadType, ProtocolVersion};
use ace_doip::header::DoipHeader;

fn main() {
    let header = DoipHeader {
        protocol_version: ProtocolVersion::V2012.into(),
        inverse_protocol_version: 0xFD,
        payload_type: PayloadType::DiagnosticMessage,
        payload_length: 4,
    };

    let mut bytes = [0u8; 8];
    let mut output = &mut bytes[..];
    header.encode(&mut output).expect("header fits");
    assert!(output.is_empty());

    let mut input = &bytes[..];
    let decoded = DoipHeader::decode(&mut input).expect("valid header");
    assert_eq!(decoded, header);
    assert!(input.is_empty());
}
