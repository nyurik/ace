use ace_core::{CodecError, FrameIter};
use ace_macros::FrameCodec;
use automotive_diag::uds::{FormulaIdentifierByte, ScalingExtensionByte};
use automotive_diag::uds2020::DataIdentifierWord;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReadScalingDataByIdentifierRequest<'a> {
    pub data_identifiers: FrameIter<'a, DataIdentifierWord>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReadScalingDataByIdentifierResponse<'a> {
    pub data_identifier: DataIdentifierWord,
    pub scaling_bytes: FrameIter<'a, ScalingByte<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ScalingByte<'a> {
    pub high_nibble: ScalingByteHighNibble,
    pub low_nibble: ScalingByteLowNibble,
    pub extension: ScalingByteExtension<'a>,
}

impl<'a> ace_core::codec::FrameRead<'a> for ScalingByte<'a> {
    type Error = UdsError;
    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let byte = *buf
            .first()
            .ok_or(UdsError::from(CodecError::LengthMismatch {
                expected: 1,
                actual: 0,
            }))?;
        *buf = &buf[1..];

        let high_nibble = ScalingByteHighNibble::decode(&mut &[byte >> 4][..])?;
        let low_nibble = ScalingByteLowNibble::decode(&mut &[byte & 0x0F][..])?;
        let length = (byte & 0x0F) as usize;

        let extension = match &high_nibble {
            ScalingByteHighNibble::BitMappedReportedWithoutMask => {
                let mut ext_buf = ace_core::codec::take_n(buf, length).map_err(UdsError::from)?;
                ScalingByteExtension::BitMappedReportedWithoutMask(
                    BitMappedReportedWithoutMask::decode(&mut ext_buf)?,
                )
            }
            ScalingByteHighNibble::Formula => {
                let mut ext_buf = ace_core::codec::take_n(buf, length).map_err(UdsError::from)?;
                ScalingByteExtension::Formula(Formula::decode(&mut ext_buf)?)
            }
            ScalingByteHighNibble::UnitFormat => {
                let mut ext_buf = ace_core::codec::take_n(buf, length).map_err(UdsError::from)?;
                ScalingByteExtension::UnitFormat(ScalingExtensionByte::decode(&mut ext_buf)?)
            }
            ScalingByteHighNibble::StateAndConnectionType => {
                let mut ext_buf = ace_core::codec::take_n(buf, length).map_err(UdsError::from)?;
                ScalingByteExtension::StateAndConnectionType(StateAndConnectionType::decode(
                    &mut ext_buf,
                )?)
            }
            _ => ScalingByteExtension::None,
        };

        Ok(Self {
            high_nibble,
            low_nibble,
            extension,
        })
    }
}

impl ace_core::codec::FrameWrite for ScalingByte<'_> {
    type Error = UdsError;
    fn encode<W: ace_core::codec::Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        let high: u8 = match &self.high_nibble {
            ScalingByteHighNibble::UnsignedNumeric => 0x0,
            ScalingByteHighNibble::SignedNumberic => 0x1,
            ScalingByteHighNibble::BitMappedReportedWithoutMask => 0x2,
            ScalingByteHighNibble::BitMappedReportedWithMask => 0x3,
            ScalingByteHighNibble::BinaryCodedDecimal => 0x4,
            ScalingByteHighNibble::StateEncodedVariable => 0x5,
            ScalingByteHighNibble::ASCII => 0x6,
            ScalingByteHighNibble::SignedFloatingPoint => 0x7,
            ScalingByteHighNibble::Packet => 0x8,
            ScalingByteHighNibble::Formula => 0x9,
            ScalingByteHighNibble::UnitFormat => 0xA,
            ScalingByteHighNibble::StateAndConnectionType => 0xB,
            ScalingByteHighNibble::IsoSaeReserved(v) => *v,
        };

        let low: u8 = match &self.low_nibble {
            ScalingByteLowNibble::NumberOfBytes(n) => *n,
        };

        buf.write_bytes(&[(high << 4) | low])
            .map_err(UdsError::from)?;

        match &self.extension {
            ScalingByteExtension::BitMappedReportedWithoutMask(inner) => inner.encode(buf)?,
            ScalingByteExtension::Formula(inner) => inner.encode(buf)?,
            ScalingByteExtension::UnitFormat(inner) => inner.encode(buf)?,
            ScalingByteExtension::StateAndConnectionType(inner) => inner.encode(buf)?,
            ScalingByteExtension::None => {}
        }

        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
#[repr(u8)]
pub enum ScalingByteHighNibble {
    #[frame(id = 0x0)]
    UnsignedNumeric,
    #[frame(id = 0x1)]
    SignedNumberic,
    #[frame(id = 0x2)]
    BitMappedReportedWithoutMask,
    #[frame(id = 0x3)]
    BitMappedReportedWithMask,
    #[frame(id = 0x4)]
    BinaryCodedDecimal,
    #[frame(id = 0x5)]
    StateEncodedVariable,
    #[frame(id = 0x6)]
    ASCII,
    #[frame(id = 0x7)]
    SignedFloatingPoint,
    #[frame(id = 0x8)]
    Packet,
    #[frame(id = 0x9)]
    Formula,
    #[frame(id = 0xA)]
    UnitFormat,
    #[frame(id = 0xB)]
    StateAndConnectionType,
    #[frame(id_pat = "0xC..=0xF")]
    IsoSaeReserved(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
#[repr(u8)]
pub enum ScalingByteLowNibble {
    #[frame(id_pat = "0x0..=0xF")]
    NumberOfBytes(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ScalingByteExtension<'a> {
    BitMappedReportedWithoutMask(BitMappedReportedWithoutMask<'a>),
    Formula(Formula<'a>),
    UnitFormat(ScalingExtensionByte),
    StateAndConnectionType(StateAndConnectionType),
    None,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct BitMappedReportedWithoutMask<'a> {
    pub mask_byte: u8,
    pub remaining: &'a [u8],
}

impl<'a> ace_core::codec::FrameRead<'a> for BitMappedReportedWithoutMask<'a> {
    type Error = UdsError;
    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let mask_byte = *buf
            .first()
            .ok_or(UdsError::from(CodecError::LengthMismatch {
                expected: 1,
                actual: 0,
            }))?;
        *buf = &buf[1..];

        let remaining = *buf;
        *buf = &buf[buf.len()..];

        Ok(Self {
            mask_byte,
            remaining,
        })
    }
}

impl ace_core::codec::FrameWrite for BitMappedReportedWithoutMask<'_> {
    type Error = UdsError;
    fn encode<W: ace_core::codec::Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        buf.write_bytes(&[self.mask_byte]).map_err(UdsError::from)?;
        buf.write_bytes(self.remaining).map_err(UdsError::from)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct Formula<'a> {
    pub formula_identifier: FormulaIdentifierByte,
    pub c0_high_byte: u8,
    pub c0_low_byte: u8,
    pub remaining: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct StateAndConnectionType {
    pub activity: StateAndConnectionTypeActivity,
    pub signal: StateAndConnectionTypeSignal,
    pub input_signal: StateAndConnectionTypeInputSignal,
    pub resistor: StateAndConnectionTypeResistor,
}

impl<'a> ace_core::codec::FrameRead<'a> for StateAndConnectionType {
    type Error = UdsError;
    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let byte = *buf
            .first()
            .ok_or(UdsError::from(CodecError::LengthMismatch {
                expected: 1,
                actual: 0,
            }))?;
        *buf = &buf[1..];

        let activity = match byte & 0x07 {
            0x00 => StateAndConnectionTypeActivity::NotActive,
            0x01 => StateAndConnectionTypeActivity::ActiveFunction1,
            0x02 => StateAndConnectionTypeActivity::ErrorDetected,
            0x03 => StateAndConnectionTypeActivity::NotAvailable,
            0x04 => StateAndConnectionTypeActivity::ActiveFunction2,
            v => StateAndConnectionTypeActivity::Reserved(v),
        };

        let signal = match (byte >> 3) & 0x03 {
            0x00 => StateAndConnectionTypeSignal::SignalAtLowLevel,
            0x01 => StateAndConnectionTypeSignal::SignalAtMiddleLevel,
            0x02 => StateAndConnectionTypeSignal::SignalAtHighLevel,
            _ => StateAndConnectionTypeSignal::Reserved,
        };

        let input_signal = match (byte >> 5) & 0x01 {
            0x00 => StateAndConnectionTypeInputSignal::InputSignal,
            _ => StateAndConnectionTypeInputSignal::NotDefined,
        };

        let resistor = match (byte >> 6) & 0x03 {
            0x00 => StateAndConnectionTypeResistor::NotAvailableInEcuConnector,
            0x01 => StateAndConnectionTypeResistor::PullDownResistor,
            0x02 => StateAndConnectionTypeResistor::PullUpResistor,
            _ => StateAndConnectionTypeResistor::PullUpAndPullDown,
        };

        Ok(Self {
            activity,
            signal,
            input_signal,
            resistor,
        })
    }
}

impl ace_core::codec::FrameWrite for StateAndConnectionType {
    type Error = UdsError;
    fn encode<W: ace_core::codec::Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        let activity_bits: u8 = match self.activity {
            StateAndConnectionTypeActivity::NotActive => 0x00,
            StateAndConnectionTypeActivity::ActiveFunction1 => 0x01,
            StateAndConnectionTypeActivity::ErrorDetected => 0x02,
            StateAndConnectionTypeActivity::NotAvailable => 0x03,
            StateAndConnectionTypeActivity::ActiveFunction2 => 0x04,
            StateAndConnectionTypeActivity::Reserved(v) => v,
        };

        let signal_bits: u8 = match self.signal {
            StateAndConnectionTypeSignal::SignalAtLowLevel => 0x00,
            StateAndConnectionTypeSignal::SignalAtMiddleLevel => 0x01,
            StateAndConnectionTypeSignal::SignalAtHighLevel => 0x02,
            StateAndConnectionTypeSignal::Reserved => 0x03,
        };

        let input_signal_bit: u8 = match self.input_signal {
            StateAndConnectionTypeInputSignal::InputSignal => 0x00,
            StateAndConnectionTypeInputSignal::NotDefined => 0x01,
        };

        let resistor_bits: u8 = match self.resistor {
            StateAndConnectionTypeResistor::NotAvailableInEcuConnector => 0x00,
            StateAndConnectionTypeResistor::PullDownResistor => 0x01,
            StateAndConnectionTypeResistor::PullUpResistor => 0x02,
            StateAndConnectionTypeResistor::PullUpAndPullDown => 0x03,
        };

        let byte =
            activity_bits | (signal_bits << 3) | (input_signal_bit << 5) | (resistor_bits << 6);

        buf.write_bytes(&[byte]).map_err(UdsError::from)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
#[repr(u8)]
pub enum StateAndConnectionTypeActivity {
    #[frame(id = 0x00)]
    NotActive,
    #[frame(id = 0x01)]
    ActiveFunction1,
    #[frame(id = 0x02)]
    ErrorDetected,
    #[frame(id = 0x03)]
    NotAvailable,
    #[frame(id = 0x04)]
    ActiveFunction2,
    #[frame(id_pat = "0x05..=0x07")]
    Reserved(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
#[repr(u8)]
pub enum StateAndConnectionTypeSignal {
    #[frame(id = 0x00)]
    SignalAtLowLevel,
    #[frame(id = 0x01)]
    SignalAtMiddleLevel,
    #[frame(id = 0x02)]
    SignalAtHighLevel,
    #[frame(id = 0x03)]
    Reserved,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
#[repr(u8)]
pub enum StateAndConnectionTypeInputSignal {
    #[frame(id = 0x00)]
    InputSignal,
    #[frame(id = 0x01)]
    NotDefined,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
#[repr(u8)]
pub enum StateAndConnectionTypeResistor {
    #[frame(id = 0x00)]
    NotAvailableInEcuConnector,
    #[frame(id = 0x01)]
    PullDownResistor,
    #[frame(id = 0x02)]
    PullUpResistor,
    #[frame(id = 0x03)]
    PullUpAndPullDown,
}
