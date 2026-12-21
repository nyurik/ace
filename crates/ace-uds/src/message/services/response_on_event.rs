use ace_core::{CodecError, FrameIter, FrameRead, FrameWrite};
use ace_macros::FrameCodec;
use automotive_diag::uds2020::ResponseOnEventType;

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct ResponseOnEventRequest<'a> {
    pub storage_state: StorageState,
    pub event_type: EventType<'a>,
}

#[repr(u8)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum StorageState {
    #[frame(id = 0x00)]
    DoNotStoreEvent,
    #[frame(id = 0x01)]
    StoreEvent,
}

#[repr(u8)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum EventType<'a> {
    #[frame(id = ResponseOnEventType::StopResponseOnEvent)]
    StopResponseOnEvent(StopResponseOnEvent),
    #[frame(id = ResponseOnEventType::OnDtcStatusChange)]
    OnDtcStatusChange(OnDtcStatusChange<'a>),
    #[frame(id = ResponseOnEventType::OnChangeOfDataIdentifier)]
    OnChangeOfDataIdentifier(OnChangeOfDataIdentifier<'a>),
    #[frame(id = ResponseOnEventType::ReportActivatedEvents)]
    ReportActivatedEvents(ReportActivatedEvents),
    #[frame(id = ResponseOnEventType::StartResponseOnEvent)]
    StartResponseOnEvent(StartResponseOnEvent),
    #[frame(id = ResponseOnEventType::ClearResponseOnEvent)]
    ClearResponseOnEvent(ClearResponseOnEvent),
    #[frame(id = ResponseOnEventType::OnComparisonOfValues)]
    OnComparisonOfValues(OnComparisonOfValues<'a>),
    #[frame(id = ResponseOnEventType::ReportMostRecentDtcOnStatusChange)]
    ReportMostRecentDtcOnStatusChange(ReportMostRecentDtcOnStatusChange),
    #[frame(id = ResponseOnEventType::ReportDtcRecordInformationOnDtcStatusChange)]
    ReportDtcRecordInformationOnDtcStatusChange(ReportDtcRecordInformationOnDtcStatusChange<'a>),
    #[frame(id_pat = "0x02 | 0x0A..=0x3F")]
    IsoSaeReserved(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct StopResponseOnEvent {
    pub event_window_time: EventWindowTime,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct OnDtcStatusChange<'a> {
    pub event_window_time: EventWindowTime,
    pub dtc_status_mask: u8,
    pub service_to_respond_to_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct OnChangeOfDataIdentifier<'a> {
    pub event_window_time: EventWindowTime,
    pub data_identifier: u16,
    pub service_to_respond_to_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportActivatedEvents {
    pub event_window_time: EventWindowTime,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct StartResponseOnEvent {
    pub event_window_time: EventWindowTime,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ClearResponseOnEvent {
    pub event_window_time: EventWindowTime,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct OnComparisonOfValues<'a> {
    pub event_window_time: EventWindowTime,
    pub event_type_record: [u8; 10],
    pub service_to_response_to_record: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportMostRecentDtcOnStatusChange {
    pub event_window_time: EventWindowTime,
    pub dtc_status_mask: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportDtcRecordInformationOnDtcStatusChange<'a> {
    pub event_window_time: EventWindowTime,
    pub dtc_status_mask: u8,
    pub read_dtc_information_sub_function: u8,
    pub read_dtc_information_parameters: &'a [u8],
}

impl<'a> ace_core::codec::FrameRead<'a> for ResponseOnEventRequest<'a> {
    type Error = UdsError;
    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        let byte = *buf
            .first()
            .ok_or(UdsError::from(CodecError::LengthMismatch {
                expected: 1,
                actual: 0,
            }))?;
        *buf = &buf[1..];

        let storage_state = if byte & ResponseOnEventType::STORAGE_STATE_BIT == 0 {
            StorageState::DoNotStoreEvent
        } else {
            StorageState::StoreEvent
        };

        let raw_event_type = byte & ResponseOnEventType::EVENT_TYPE_MASK;
        let event_type = match ResponseOnEventType::from_repr(raw_event_type) {
            Some(ResponseOnEventType::StopResponseOnEvent) => {
                EventType::StopResponseOnEvent(StopResponseOnEvent::decode(buf)?)
            }
            Some(ResponseOnEventType::OnDtcStatusChange) => {
                EventType::OnDtcStatusChange(OnDtcStatusChange::decode(buf)?)
            }
            Some(ResponseOnEventType::OnChangeOfDataIdentifier) => {
                EventType::OnChangeOfDataIdentifier(OnChangeOfDataIdentifier::decode(buf)?)
            }
            Some(ResponseOnEventType::ReportActivatedEvents) => {
                EventType::ReportActivatedEvents(ReportActivatedEvents::decode(buf)?)
            }
            Some(ResponseOnEventType::StartResponseOnEvent) => {
                EventType::StartResponseOnEvent(StartResponseOnEvent::decode(buf)?)
            }
            Some(ResponseOnEventType::ClearResponseOnEvent) => {
                EventType::ClearResponseOnEvent(ClearResponseOnEvent::decode(buf)?)
            }
            Some(ResponseOnEventType::OnComparisonOfValues) => {
                EventType::OnComparisonOfValues(OnComparisonOfValues::decode(buf)?)
            }
            Some(ResponseOnEventType::ReportMostRecentDtcOnStatusChange) => {
                EventType::ReportMostRecentDtcOnStatusChange(
                    ReportMostRecentDtcOnStatusChange::decode(buf)?,
                )
            }
            Some(ResponseOnEventType::ReportDtcRecordInformationOnDtcStatusChange) => {
                EventType::ReportDtcRecordInformationOnDtcStatusChange(
                    ReportDtcRecordInformationOnDtcStatusChange::decode(buf)?,
                )
            }
            // Not defined (0x02, 0x0A..=0x3F) or a variant added to the non-exhaustive enum.
            _ => EventType::IsoSaeReserved(raw_event_type),
        };

        Ok(Self {
            storage_state,
            event_type,
        })
    }
}

impl ace_core::codec::FrameWrite for ResponseOnEventRequest<'_> {
    type Error = UdsError;
    fn encode<W: ace_core::codec::Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        let storage_bit: u8 = match self.storage_state {
            StorageState::DoNotStoreEvent => 0,
            StorageState::StoreEvent => ResponseOnEventType::STORAGE_STATE_BIT,
        };

        let event_bits: u8 = match &self.event_type {
            EventType::StopResponseOnEvent(_) => ResponseOnEventType::StopResponseOnEvent as u8,
            EventType::OnDtcStatusChange(_) => ResponseOnEventType::OnDtcStatusChange as u8,
            EventType::OnChangeOfDataIdentifier(_) => {
                ResponseOnEventType::OnChangeOfDataIdentifier as u8
            }
            EventType::ReportActivatedEvents(_) => ResponseOnEventType::ReportActivatedEvents as u8,
            EventType::StartResponseOnEvent(_) => ResponseOnEventType::StartResponseOnEvent as u8,
            EventType::ClearResponseOnEvent(_) => ResponseOnEventType::ClearResponseOnEvent as u8,
            EventType::OnComparisonOfValues(_) => ResponseOnEventType::OnComparisonOfValues as u8,
            EventType::ReportMostRecentDtcOnStatusChange(_) => {
                ResponseOnEventType::ReportMostRecentDtcOnStatusChange as u8
            }
            EventType::ReportDtcRecordInformationOnDtcStatusChange(_) => {
                ResponseOnEventType::ReportDtcRecordInformationOnDtcStatusChange as u8
            }
            EventType::IsoSaeReserved(v) => *v,
        };

        buf.write_bytes(&[storage_bit | event_bits])
            .map_err(UdsError::from)?;

        match &self.event_type {
            EventType::StopResponseOnEvent(inner) => inner.encode(buf)?,
            EventType::OnDtcStatusChange(inner) => inner.encode(buf)?,
            EventType::OnChangeOfDataIdentifier(inner) => inner.encode(buf)?,
            EventType::ReportActivatedEvents(inner) => inner.encode(buf)?,
            EventType::StartResponseOnEvent(inner) => inner.encode(buf)?,
            EventType::ClearResponseOnEvent(inner) => inner.encode(buf)?,
            EventType::OnComparisonOfValues(inner) => inner.encode(buf)?,
            EventType::ReportMostRecentDtcOnStatusChange(inner) => inner.encode(buf)?,
            EventType::ReportDtcRecordInformationOnDtcStatusChange(inner) => inner.encode(buf)?,
            EventType::IsoSaeReserved(_) => {}
        }

        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ResponseOnEventResponse<'a> {
    ReportActivatedEventsResponse(ReportActivatedEventsResponse<'a>),
    AllButReportActivatedEvents(AllButReportActivatedEvents<'a>),
}

impl<'a> FrameRead<'a> for ResponseOnEventResponse<'a> {
    type Error = UdsError;

    fn decode(buf: &mut &'a [u8]) -> Result<Self, Self::Error> {
        // Peek at the event type byte - do not consume it.
        // Both inner structs read it themselves as their first field.
        let event_type = *buf
            .first()
            .ok_or(UdsError::from(CodecError::LengthMismatch {
                expected: 1,
                actual: 0,
            }))?;

        if event_type == ResponseOnEventType::ReportActivatedEvents as u8 {
            Ok(Self::ReportActivatedEventsResponse(
                ReportActivatedEventsResponse::decode(buf)?,
            ))
        } else {
            Ok(Self::AllButReportActivatedEvents(
                AllButReportActivatedEvents::decode(buf)?,
            ))
        }
    }
}

impl FrameWrite for ResponseOnEventResponse<'_> {
    type Error = UdsError;

    fn encode<W: ace_core::codec::Writer>(&self, buf: &mut W) -> Result<(), Self::Error> {
        match self {
            Self::ReportActivatedEventsResponse(inner) => inner.encode(buf),
            Self::AllButReportActivatedEvents(inner) => inner.encode(buf),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum EventTypeValue {
    #[frame(id = ResponseOnEventType::StopResponseOnEvent)]
    StopResponseOnEvent,
    #[frame(id = ResponseOnEventType::OnDtcStatusChange)]
    OnDtcStatusChange,
    #[frame(id = ResponseOnEventType::OnChangeOfDataIdentifier)]
    OnChangeOfDataIdentifier,
    #[frame(id = ResponseOnEventType::ReportActivatedEvents)]
    ReportActivatedEvents,
    #[frame(id = ResponseOnEventType::StartResponseOnEvent)]
    StartResponseOnEvent,
    #[frame(id = ResponseOnEventType::ClearResponseOnEvent)]
    ClearResponseOnEvent,
    #[frame(id = ResponseOnEventType::OnComparisonOfValues)]
    OnComparisonOfValues,
    #[frame(id = ResponseOnEventType::ReportMostRecentDtcOnStatusChange)]
    ReportMostRecentDtcOnStatusChange,
    #[frame(id = ResponseOnEventType::ReportDtcRecordInformationOnDtcStatusChange)]
    ReportDtcRecordInformationOnDtcStatusChange,
    #[frame(id_pat = "0x02 | 0x0A..=0x3F")]
    IsoSaeReserved(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct AllButReportActivatedEvents<'a> {
    pub event_type: EventTypeValue,
    pub number_of_identified_events: u8,
    pub event_window_time: EventWindowTime,
    pub remaining: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ReportActivatedEventsResponse<'a> {
    pub event_type: EventTypeValue,
    pub number_of_activated_events: u8,
    pub events: FrameIter<'a, Event<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct Event<'a> {
    pub event_window_time: EventWindowTime,
    pub remaining: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum EventWindowTime {
    #[frame(id_pat = "0x00..=0x01 | 0x09..=0xFF")]
    IsoSaeReserved(u8),
    #[frame(id = 0x02)]
    InfiniteTimeToResponse,
    #[frame(id = 0x03)]
    ShortEventWindowTime,
    #[frame(id = 0x04)]
    MediumEventWindowTime,
    #[frame(id = 0x05)]
    LongEventWindowTime,
    #[frame(id = 0x06)]
    PowerWindowTime,
    #[frame(id = 0x07)]
    IgnitionWindowTime,
    #[frame(id = 0x08)]
    ManufacturerTriggerEventWindowTime,
}
