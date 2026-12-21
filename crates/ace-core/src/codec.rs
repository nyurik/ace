use crate::CodecError;

// region: FrameRead

/// Decodes `Self` from a zero-copy buffer cursor.
///
/// The cursor `buf` is a `&mut &'a [u8]` - a mutable reference to a shared
/// slice. Each call to `decode` advances the cursor by consuming bytes from
/// the front. The lifetime `'a` ties any borrowed data in `Self` back to
/// the original buffer, ensuring zero allocation for slice fields.
///
/// # Implementing for custom types
///
/// Most types should use `#[derive(FrameRead)]` from `ace-macros`.
/// Manual implementation is required when field lengths depend on context
/// from a parent struct - use `FrameReadWithContext` in those cases.
///
/// # Blanket impls provided
///
/// - `u8`, `u16`, `u32` - big-endian
/// - `[u8; N]` - fixed-size arrays
/// - `&'a [u8]` - consumes all remaining bytes
/// - `Option<T: FrameRead>` - `None` if buffer empty, `Some(T::decode(...))` otherwise
/// - `FrameIter<'a, T: FrameRead>` - lazy iterator consuming all remaining bytes
pub trait FrameRead<'a>: Sized {
    type Error: core::fmt::Debug;
    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error>;
}

// endregion: FrameRead

// region: Writer

mod sealed {
    pub trait Sealed {}
}

/// Abstraction over alloc and no-alloc write targets.
///
/// Implemented for:
/// - `&mut [u8]` - no-alloc, fixed-size buffer, advances cursor on write
/// - `bytes::BytesMut` - alloc, grow-able buffer (feature = "alloc")
///
/// Sealed to prevent downstream implementations.
pub trait Writer: sealed::Sealed {
    fn write_bytes(&mut self, data: &[u8]) -> Result<(), CodecError>;
}

impl sealed::Sealed for &mut [u8] {}

impl Writer for &mut [u8] {
    fn write_bytes(&mut self, data: &[u8]) -> Result<(), CodecError> {
        if self.len() < data.len() {
            return Err(CodecError::BufferTooSmall);
        }
        self[..data.len()].copy_from_slice(data);
        let tmp = core::mem::take(self);
        *self = &mut tmp[data.len()..];
        Ok(())
    }
}

#[cfg(feature = "alloc")]
impl sealed::Sealed for bytes::BytesMut {}

#[cfg(feature = "alloc")]
impl Writer for bytes::BytesMut {
    fn write_bytes(&mut self, data: &[u8]) -> Result<(), CodecError> {
        self.extend_from_slice(data);
        Ok(())
    }
}

// endregion: Writer

// region: FrameWrite

/// Encodes `Self` into a [`Writer`].
///
/// A single generic method covers both alloc (`BytesMut`) and no-alloc
/// (`&mut [u8]`) targets - no cfg splits required in implementations.
///
/// Most types should use `#[derive(FrameWrite)]` from `ace-macros`.
pub trait FrameWrite {
    type Error: core::fmt::Debug;
    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error>;
}

// endregion: FrameWrite

// region: FrameCodec

/// Composite trait for types that implement both [`FrameRead`] and [`FrameWrite`]
/// with the same error type.
///
/// A blanket impl covers all types satisfying both bounds - there is no need
/// to implement this trait manually.
pub trait FrameCodec<'a>: FrameRead<'a, Error = <Self as FrameWrite>::Error> + FrameWrite {}

impl<'a, T> FrameCodec<'a> for T
where
    T: FrameRead<'a> + FrameWrite,
    T: FrameRead<'a, Error = <T as FrameWrite>::Error>,
{
}

// endregion: FrameCodec

// region: IntoOwned

#[cfg(feature = "alloc")]
pub trait IntoOwned {
    type Owned;

    fn into_owned(self) -> Self::Owned;
}

// endregion: IntoOwned

// region: Primitive FrameRead impls

#[cfg(feature = "alloc")]
impl<'a> FrameRead<'a> for alloc::vec::Vec<u8> {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let v = buf.to_vec();
        *buf = &buf[buf.len()..];
        Ok(v)
    }
}

impl<'a> FrameRead<'a> for u8 {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let val = buf.first().copied().ok_or(CodecError::LengthMismatch {
            expected: 1,
            actual: 0,
        })?;
        *buf = &buf[1..];
        Ok(val)
    }
}

impl<'a> FrameRead<'a> for u16 {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        if buf.len() < 2 {
            return Err(CodecError::LengthMismatch {
                expected: 2,
                actual: buf.len(),
            });
        }
        let val = u16::from_be_bytes([buf[0], buf[1]]);
        *buf = &buf[2..];
        Ok(val)
    }
}

impl<'a> FrameRead<'a> for u32 {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        if buf.len() < 4 {
            return Err(CodecError::LengthMismatch {
                expected: 4,
                actual: buf.len(),
            });
        }
        let val = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
        *buf = &buf[4..];
        Ok(val)
    }
}

impl<'a, const N: usize> FrameRead<'a> for [u8; N] {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        if buf.len() < N {
            return Err(CodecError::LengthMismatch {
                expected: N,
                actual: buf.len(),
            });
        }
        let mut arr = [0u8; N];
        arr.copy_from_slice(&buf[..N]);
        *buf = &buf[N..];
        Ok(arr)
    }
}

/// Consumes all remaining bytes - only valid as a trailing field.
impl<'a> FrameRead<'a> for &'a [u8] {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let slice = *buf;
        *buf = &buf[buf.len()..];
        Ok(slice)
    }
}

/// `None` if buffer is empty, `Some(T::decode(...))` otherwise.
impl<'a, T> FrameRead<'a> for Option<T>
where
    T: FrameRead<'a>,
{
    type Error = T::Error;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        if buf.is_empty() {
            Ok(None)
        } else {
            Ok(Some(T::decode(buf)?))
        }
    }
}

// endregion: Primitive FrameRead impls

// region: Primitive FrameWrite impls

#[cfg(feature = "alloc")]
impl FrameWrite for alloc::vec::Vec<u8> {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        buf.write_bytes(self.as_ref())
    }
}

impl FrameWrite for u8 {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        buf.write_bytes(&[*self])
    }
}

impl FrameWrite for u16 {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        buf.write_bytes(&self.to_be_bytes())
    }
}

impl FrameWrite for u32 {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        buf.write_bytes(&self.to_be_bytes())
    }
}

impl<const N: usize> FrameWrite for [u8; N] {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        buf.write_bytes(self.as_ref())
    }
}

impl FrameWrite for &[u8] {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        buf.write_bytes(self)
    }
}

impl<T: FrameWrite> FrameWrite for Option<T> {
    type Error = T::Error;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        if let Some(inner) = self {
            inner.encode(buf)?;
        }
        Ok(())
    }
}

// endregion: Primitive FrameWrite impls

// region: Free functions

/// Consumes exactly `n` bytes from the cursor, returning a zero-copy slice.
pub fn take_n<'a>(buf: &mut &'a [u8], n: usize) -> Result<&'a [u8], CodecError> {
    if buf.len() < n {
        return Err(CodecError::LengthMismatch {
            expected: n,
            actual: buf.len(),
        });
    }
    let slice = &buf[..n];
    *buf = &buf[n..];
    Ok(slice)
}

#[cfg(feature = "alloc")]
pub fn take_n_owned(buf: &mut &[u8], n: usize) -> Result<alloc::vec::Vec<u8>, CodecError> {
    take_n(buf, n).map(|s| s.to_vec())
}

/// Takes a mutable slice input and decodes it.
pub fn decode_from_slice<'a, T>(mut input: &'a [u8]) -> Result<T, T::Error>
where
    T: FrameRead<'a>,
{
    T::decode(&mut input)
}

// endregion: Free functions

// region: automotive_diag impls

/// Every `automotive_diag` `*Byte` type (for example `UdsSessionTypeByte`) is a one-byte field.
/// Decoding never fails on the value: unknown bytes become `ByteWrapper::Extended`.
impl<'a, T> FrameRead<'a> for automotive_diag::ByteWrapper<T>
where
    Self: From<u8>,
{
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        u8::decode(buf).map(Self::from)
    }
}

impl<T: Copy + Into<u8>> FrameWrite for automotive_diag::ByteWrapper<T> {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        u8::from(*self).encode(buf)
    }
}

/// Plain `automotive_diag` enums are one-byte fields that reject unknown values, with the same
/// error the `FrameCodec` derive returns for an unknown discriminant. Use the `*Byte` wrapper
/// instead where unknown values must be kept.
macro_rules! frame_codec_for_enum {
    ($($ty:ty),+ $(,)?) => {$(
        impl<'a> FrameRead<'a> for $ty {
            type Error = CodecError;

            fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
                let value = u8::decode(buf)?;
                Self::try_from(value)
                    .map_err(|_| CodecError::InvalidFrame(crate::codec_err_str("unknown discriminant")))
            }
        }

        impl FrameWrite for $ty {
            type Error = CodecError;

            fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
                u8::from(*self).encode(buf)
            }
        }
    )+};
}

frame_codec_for_enum!(
    automotive_diag::doip::ActionCode,
    automotive_diag::doip::ActivationCode,
    automotive_diag::doip::ActivationType,
    automotive_diag::doip::DiagnosticAckCode,
    automotive_diag::doip::DiagnosticNackCode,
    automotive_diag::doip::NackCode,
    automotive_diag::doip::NodeType,
    automotive_diag::doip::PowerMode,
    automotive_diag::doip::ProtocolVersion,
    automotive_diag::doip::SyncStatus,
    automotive_diag::uds::AuthenticationReturnParameter,
    automotive_diag::uds::CommunicationLevel,
    automotive_diag::uds::DataDefinitionType,
    automotive_diag::uds::DtcFormatIdentifier,
    automotive_diag::uds::DtcSettingType,
    automotive_diag::uds2020::DtcSubFunction,
    automotive_diag::uds::FileTransferMode,
    automotive_diag::uds::FormulaIdentifier,
    automotive_diag::uds::LinkControlModeIdentifier,
    automotive_diag::uds::LinkControlType,
    automotive_diag::uds2020::NegativeResponseCode,
    automotive_diag::uds::ResetType,
    automotive_diag::uds::RoutineControlType,
    automotive_diag::uds::TransmissionMode,
    automotive_diag::uds2020::UdsServiceRequest,
    automotive_diag::uds::UdsSessionType,
);

/// The `DoIP` payload type is a big-endian `u16`. Unknown values are an error.
impl<'a> FrameRead<'a> for automotive_diag::doip::PayloadType {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let value = u16::decode(buf)?;
        Self::try_from(value).map_err(|_| {
            CodecError::InvalidFrame(crate::codec_err_str("unknown DoIP payload type"))
        })
    }
}

impl FrameWrite for automotive_diag::doip::PayloadType {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        u16::from(*self).encode(buf)
    }
}

/// `automotive_diag` range enums (for example `UdsSessionTypeByte`) map every raw value to exactly
/// one variant, so decoding never fails on the value.
macro_rules! frame_codec_for_range_enum {
    ($repr:ty => $($ty:ty),+ $(,)?) => {$(
        impl<'a> FrameRead<'a> for $ty {
            type Error = CodecError;

            fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
                <$repr>::decode(buf).map(Self::from_raw)
            }
        }

        impl FrameWrite for $ty {
            type Error = CodecError;

            fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
                self.get().encode(buf)
            }
        }
    )+};
}

frame_codec_for_range_enum!(u8 =>
    automotive_diag::doip::ActionCodeByte,
    automotive_diag::doip::ActivationCodeByte,
    automotive_diag::doip::ActivationTypeByte,
    automotive_diag::uds::AuthenticationReturnParameterByte,
    automotive_diag::uds::DtcSettingTypeByte,
    automotive_diag::uds::FormulaIdentifierByte,
    automotive_diag::uds::FunctionalGroupIdentifierByte,
    automotive_diag::uds::LinkControlTypeByte,
    automotive_diag::uds2020::NegativeResponseCodeByte,
    automotive_diag::uds::ResetTypeByte,
    automotive_diag::uds::UdsSessionTypeByte,
);

frame_codec_for_range_enum!(u16 => automotive_diag::uds2020::DataIdentifierWord);

/// `DtcGroup` is a 3-byte big-endian value; every value is valid.
impl<'a> FrameRead<'a> for automotive_diag::uds::DtcGroup {
    type Error = CodecError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        <[u8; 3]>::decode(buf).map(Self::from_be_bytes)
    }
}

impl FrameWrite for automotive_diag::uds::DtcGroup {
    type Error = CodecError;

    fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        self.to_be_bytes().encode(buf)
    }
}

/// `automotive_diag` bit-flag bytes (`DtcStatusMask`, `DtcSeverityMask`): every value is valid and
/// unknown bits are retained.
macro_rules! frame_codec_for_byte_flags {
    ($($ty:ty),+ $(,)?) => {$(
        impl<'a> FrameRead<'a> for $ty {
            type Error = CodecError;

            fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
                u8::decode(buf).map(Self::from)
            }
        }

        impl FrameWrite for $ty {
            type Error = CodecError;

            fn encode<W: Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
                u8::from(*self).encode(buf)
            }
        }
    )+};
}

frame_codec_for_byte_flags!(
    automotive_diag::uds::DtcSeverityMask,
    automotive_diag::uds::DtcStatusMask,
);

#[cfg(test)]
mod automotive_diag_tests {
    use automotive_diag::doip::{NackCode, NackCodeByte, PayloadType};
    use automotive_diag::uds2020::{DataIdentifier, DataIdentifierWord};

    use super::*;

    fn round_trip<'a, T>(bytes: &'a [u8]) -> T
    where
        T: FrameRead<'a, Error = CodecError> + FrameWrite<Error = CodecError>,
    {
        let mut cursor = bytes;
        let value = T::decode(&mut cursor).unwrap();
        assert!(cursor.is_empty());
        let mut out = [0u8; 4];
        let remaining = {
            let mut w = &mut out[..];
            value.encode(&mut w).unwrap();
            w.len()
        };
        assert_eq!(&out[..out.len() - remaining], bytes);
        value
    }

    #[test]
    fn byte_wrapper_known_and_unknown_values() {
        let v: NackCodeByte = round_trip(&[0x01]);
        assert_eq!(v, NackCodeByte::Standard(NackCode::UnknownPayloadType));
        let v: NackCodeByte = round_trip(&[0xEE]);
        assert_eq!(v, NackCodeByte::Extended(0xEE));
    }

    #[test]
    fn dtc_group() {
        let v: automotive_diag::uds::DtcGroup = round_trip(&[0xFF, 0xFF, 0x33]);
        assert_eq!(v, automotive_diag::uds::DtcGroup::EMISSIONS);
        let v: automotive_diag::uds::DtcGroup = round_trip(&[0x12, 0x34, 0x56]);
        assert_eq!(v.to_be_bytes(), [0x12, 0x34, 0x56]);
        assert!(automotive_diag::uds::DtcGroup::decode(&mut &[0xFF, 0xFF][..]).is_err());
    }

    #[test]
    fn payload_type() {
        let v: PayloadType = round_trip(&[0x80, 0x01]);
        assert_eq!(v, PayloadType::DiagnosticMessage);
        assert!(PayloadType::decode(&mut &[0x80, 0x04][..]).is_err());
    }

    #[test]
    fn data_identifier_word() {
        let v: DataIdentifierWord = round_trip(&[0xF1, 0x90]);
        assert_eq!(v, DataIdentifierWord::Standard(DataIdentifier::Vin));
        let v: DataIdentifierWord = round_trip(&[0xF2, 0x05]);
        assert!(matches!(v, DataIdentifierWord::Periodic(p) if p.get() == 0xF205));
        assert!(DataIdentifierWord::decode(&mut &[0xF1][..]).is_err());
    }

    #[test]
    fn plain_enum_rejects_unknown_values() {
        let v: NackCode = round_trip(&[0x01]);
        assert_eq!(v, NackCode::UnknownPayloadType);
        assert!(NackCode::decode(&mut &[0xEE][..]).is_err());
    }
}

// endregion: automotive_diag impls
