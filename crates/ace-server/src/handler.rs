// region: Imports

use crate::nrc::NrcError;

// endregion: Imports

// region: ServerHandler

/// Application-level hook trait for UDS service handling.
///
/// The server state machine calls these hooks when a valid, session-permitted, security-cleared
/// request arrives that requires application data or action. The server handles all protocol
/// framing, session management, security access state, and periodic scheduling internally - the
/// handler only sees the decoded parameters.
///
/// # Required vs Optional Hooks
///
/// Required hooks have no default implementation - the compiler enforces them. Optional hooks
/// default to NRC 0x11 (Service Not Supported). Override only the services your ECU actually
/// supports.
///
/// # Buffer Convention
///
/// Response data is written into the provided `buf` slice. The return value is the number of valid
/// bytes written. The server sends only `buf[..len]`.
///
/// # Error Mapping
///
/// `type Error` must implement [`NrcError`] + `Into<u8>`. The server converts handler errors
/// directly to NRC bytes in the negative response.
pub trait ServerHandler {
    type Error: NrcError;

    // region: Required Hooks

    /// Reads the value of a data identifier into `buf`.
    ///
    /// Called for `ReadDataByIdentifier` (0x22) and periodic scheduling (0x2A). Returns the number
    /// of bytes written into `buf`.
    fn read_did(&self, did: u16, buf: &mut [u8]) -> Result<usize, Self::Error>;

    /// Writes a value to a data identifier.
    ///
    /// Called for `WriteDataByIdentifier` (0x2E).
    fn write_did(&mut self, did: u16, data: &[u8]) -> Result<(), Self::Error>;

    /// Accepts or refuses an ECU Reset.
    ///
    /// Called for `EcuReset` (0x11). Reset Types: 0x01 Hard Reset, 0x02 KeyOffOnReset, 0x03
    /// SoftReset. A refused reset is sent as the NRC the hook returns.
    ///
    /// The hook must not reset the device. The server is sans-IO: when this hook runs nothing has
    /// been sent, and the positive response is only queued in the outbox afterwards. The sequence
    /// is:
    ///
    /// 1. This hook validates the request and returns `Ok(())` or an NRC.
    /// 2. On `Ok`, the server queues the positive response (unless suppressed) and records the
    ///    reset type.
    /// 3. The application drains the outbox and sends the frames.
    /// 4. The application calls `UdsServer::take_pending_reset` and resets the device if it
    ///    returns `Some`.
    fn ecu_reset(&mut self, reset_type: u8) -> Result<(), Self::Error>;

    // endregion: Required Hooks

    // region: Optional Hooks

    /// Executes a routine control operation.
    ///
    /// Called for `Routine Control` (0x31). Sub-Functions: 0x01 Start Routine, 0x02 Stop Routine,
    /// 0x03 Request Routine Results.
    ///
    /// Return the number of bytes written into `buf`.
    fn routine_control(
        &mut self,
        _routine_id: u16,
        _sub_function: u8,
        _data: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Controls communication on a network channel.
    ///
    /// Called for `CommunicationControl` (0x28). The positive response is 0x68 and the control
    /// type, which the server sends itself, so the hook returns only accept or refuse.
    fn communication_control(
        &mut self,
        _control_type: u8,
        _comm_type: u8,
    ) -> Result<(), Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Initiates a data download session.
    ///
    /// Called for `RequestDownload` (0x34). `compression_method` is the high nibble of the
    /// dataFormatIdentifier and `encrypting_method` the low nibble. The address and size are the
    /// raw bytes the request's addressAndLengthFormatIdentifier names, low nibble for the address.
    ///
    /// Returns max block length encoded in `buf`. An `Ok` opens the transfer, and the server then
    /// accepts TransferData blocks from counter 0x01.
    fn request_download(
        &mut self,
        _memory_address: &[u8],
        _memory_size: &[u8],
        _compression_method: u8,
        _encrypting_method: u8,
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Controls an input or output signal
    ///
    /// Called for `InputOutputControlByIdentifier` (0x2F).
    ///
    /// The server refuses the request with NRC 0x31 unless the DID lists the active session in
    /// `DidConfig::io_control_in` (set it with `DidConfig::io_controllable`). Writability
    /// (`writable_in`) is not consulted. Behaviour change: a DID that is only readable or only
    /// writable gets NRC 0x31 for 0x2F until it is marked IO-controllable.
    ///
    /// Returns the number of bytes written into `buf`.
    fn io_control(
        &mut self,
        _did: u16,
        _parameter: u8,
        _control_state: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Transfers a block of data.
    ///
    /// Called for `TransferData` (0x36) only while a download is open and the counter is the next
    /// one. The server advances the counter when this returns `Ok`.
    ///
    /// Returns the number of bytes written into `buf`.
    fn transfer_data(
        &mut self,
        _block_sequence_counter: u8,
        _data: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Finalises a data transfer session.
    ///
    /// Called for `RequestTransferExit` (0x37).
    ///
    /// Returns the number of bytes written into `buf`.
    fn request_transfer_exit(
        &mut self,
        _parameter_record: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Initiates a file transfer operation.
    ///
    /// Called for `RequestFileTransfer` (0x38).
    ///
    /// Returns the number of bytes written into `buf`.
    fn request_file_transfer(
        &mut self,
        _operation: u8,
        _path: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Clears stored diagnostic trouble codes.
    ///
    /// Called for `ClearDiagnosticInformation` (0x14). The server has already checked that the
    /// request is 3 bytes (`group_of_dtc`), or 4 with a `memory_selection` byte, and answers
    /// with a positive response when this returns `Ok`.
    ///
    /// `group_of_dtc` is the raw 3-byte group. `0xFFFFFF` means all DTCs. Return
    /// `request_out_of_range` (NRC 0x31) for a group this ECU does not support.
    ///
    /// Clearing can take long. Return `response_pending` (NRC 0x78) to accept the request and
    /// finish later: the server sends the 0x78 and the application then calls
    /// `UdsServer::complete_pending` (positive response `0x54`) or `UdsServer::fail_pending`.
    fn clear_dtc(
        &mut self,
        _group_of_dtc: [u8; 3],
        _memory_selection: Option<u8>,
    ) -> Result<(), Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Whether this ECU supports a `ReadDTCInformation` (0x19) report type.
    ///
    /// Asked once the request has a sub-function byte (otherwise NRC 0x13), and before the
    /// report type's own length check: ISO 14229-1 answers an unsupported sub-function with
    /// NRC 0x12, and a wrong length for it (NRC 0x13) only for a supported one. `sub_function`
    /// has the suppress bit cleared. The default supports every report type the server decodes.
    fn supports_dtc_report_type(&self, _sub_function: u8) -> bool {
        true
    }

    /// Reads diagnostic trouble code information.
    ///
    /// Called for `ReadDTCInformation` (0x19). Before this is called the server has checked that
    /// `sub_function` is a report type it decodes, and that `parameters` has the length that report
    /// type needs. Reserved and unsupported report types (0x0F to 0x13 among them) are refused with
    /// NRC 0x12, and a wrong length with NRC 0x13.
    ///
    /// `parameters` holds the request bytes after the sub-function, for example the status mask
    /// or the DTC number. Write the response bytes that follow the sub-function (the response
    /// begins with `[sub_function]`, which the server adds) into `buf`, and return how many.
    fn read_dtc_information(
        &mut self,
        _sub_function: u8,
        _parameters: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Switches DTC setting on or off.
    ///
    /// Called for `ControlDTCSetting` (0x85) after the server has checked the request length
    /// and accepted the setting type, which is `0x01` (on) or `0x02` (off), or a
    /// manufacturer or supplier specific value. The server tracks the on/off state itself (see
    /// `UdsServer::dtc_setting_enabled`) and returns it to on when the session returns to the
    /// default session. This hook lets the application act on the change, or refuse it.
    ///
    /// The default accepts every setting, because the state is kept by the server and many
    /// ECUs need nothing else. Override it to refuse, for example with
    /// `conditions_not_correct` (NRC 0x22).
    ///
    /// Return `response_pending` (NRC 0x78) to accept the request and finish later. The server
    /// sends the 0x78 and leaves the setting as it is. The application then calls
    /// `UdsServer::complete_pending`, which applies the change and sends the positive response,
    /// or `UdsServer::fail_pending`, which leaves the setting unchanged.
    fn control_dtc_setting(
        &mut self,
        _setting_type: u8,
        _option_record: &[u8],
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    /// Reads memory for `ReadMemoryByAddress` (0x23).
    ///
    /// `memory_address` and `memory_size` are the request's raw bytes, split by the server from the
    /// addressAndLengthFormatIdentifier. The server reads no memory itself. Write the data record
    /// into `buf` and return its length. The positive response is 0x63 followed by those bytes.
    fn read_memory_by_address(
        &self,
        _memory_address: &[u8],
        _memory_size: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Reads scaling data for `ReadScalingDataByIdentifier` (0x24).
    ///
    /// Called only for a DID the server reports as readable in the active session, with its
    /// security level unlocked, as for `ReadDataByIdentifier`. Write the scaling bytes into `buf`
    /// and return their length. The positive response is 0x64, the DID, then those bytes.
    fn read_scaling_data(&self, _did: u16, _buf: &mut [u8]) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Runs an `Authentication` (0x29) sub-function.
    ///
    /// `sub_function` is the sub-function byte without the suppress bit. `data` is the raw request
    /// bytes after it. The server refuses reserved sub-functions (0x09 to 0x7F) with NRC 0x12
    /// before this hook runs. Write the reply after the sub-function into `buf` and return its
    /// length. The positive response is 0x69, the sub-function, then those bytes.
    fn authentication(
        &mut self,
        _sub_function: u8,
        _data: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Defines or clears a dynamically defined data identifier (`DynamicallyDefineDataIdentifier`,
    /// 0x2C).
    ///
    /// `sub_function` is 0x01 (define by identifier), 0x02 (define by memory address) or 0x03
    /// (clear). `data_identifier` is the DDID the request names, and `data` is the raw bytes after
    /// it. Return `Ok(())` to accept the definition. The positive response is 0x6C, the
    /// sub-function and the DDID, which the server sends itself. Reserved sub-functions are
    /// refused with NRC 0x12 before this hook runs.
    fn dynamically_define_data_identifier(
        &mut self,
        _sub_function: u8,
        _data_identifier: u16,
        _data: &[u8],
    ) -> Result<(), Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Starts an upload for `RequestUpload` (0x35).
    ///
    /// The server reads no memory. This hook decides the whole reply: write the
    /// lengthFormatIdentifier and maxNumberOfBlockLength into `buf` and return their length. The
    /// positive response is 0x75 followed by those bytes. `data_format_identifier` is the raw
    /// byte: high nibble compression method, low nibble encrypting method.
    fn request_upload(
        &mut self,
        _data_format_identifier: u8,
        _memory_address: &[u8],
        _memory_size: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Accepts memory data for `WriteMemoryByAddress` (0x3D).
    ///
    /// The server writes no memory. The hook receives the raw address and size bytes and the data
    /// record, and decides what to do with them. Return `Ok(())` to accept. The positive response
    /// is 0x7D, then the address-and-length byte, the address and the size, which the server
    /// sends itself.
    fn write_memory_by_address(
        &mut self,
        _memory_address: &[u8],
        _memory_size: &[u8],
        _data_record: &[u8],
    ) -> Result<(), Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Runs a `SecuredDataTransmission` (0x84) request.
    ///
    /// `request` is the raw bytes after the SID. The server checks the envelope's lengths and
    /// answers NRC 0x13 on a mismatch. This hook decides the whole reply: write the bytes after the
    /// response SID into `buf` and return their length. The positive response is 0xC4 followed by
    /// those bytes.
    fn secured_data_transmission(
        &mut self,
        _request: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Runs a `ResponseOnEvent` (0x86) sub-function.
    ///
    /// `sub_function` is the sub-function byte without the suppress bit: bit 6 is the storeEvent
    /// flag and bits 0 to 5 are the event type. The server refuses reserved event types (0x02 and
    /// 0x0A to 0x3F) with NRC 0x12. Write the reply after the event type into `buf` and return its
    /// length. The positive response is 0xC6, the event type without bit 6, then those bytes.
    fn response_on_event(
        &mut self,
        _sub_function: u8,
        _data: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    /// Runs a `LinkControl` (0x87) sub-function.
    ///
    /// `link_control_type` is 0x01, 0x02 or 0x03, or a manufacturer or supplier value (0x40 to
    /// 0x7E). The server refuses other values with NRC 0x12. `data` is the raw bytes after the
    /// type. Write the reply after the type into `buf` and return its length. The positive
    /// response is 0xC7, the type, then those bytes.
    fn link_control(
        &mut self,
        _link_control_type: u8,
        _data: &[u8],
        _buf: &mut [u8],
    ) -> Result<usize, Self::Error> {
        Err(Self::Error::service_not_supported())
    }

    // endregion: Optional Hooks
}

// endregion: ServerHandler
