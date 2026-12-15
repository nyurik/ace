# ISO-TP frame vectors

`tests/isotp_vectors_test.rs` runs every `*.txt` file in this directory. A file drives a
`Reassembler` (the receiver) and a `Segmenter` (the sender) with timestamped frames and checks
each result. All data is synthetic.

## Format

One statement per line; `#` starts a comment.

- `config key=value ...` changes the configuration and starts fresh state machines.
- `case <name>` names the following steps in failure messages and starts fresh state machines
  with the current configuration.
- `<time> <action> [bytes] -> <result> [args]` is one step. `<time>` is in milliseconds since
  the start of the case (up to three decimals: `0.5` is 500 µs).

Frames are raw PCI bytes: the addressing byte of extended or mixed addressing is not part of
them (`ace-can` leaves it to the caller). Byte lists are two-digit hex tokens, `seq:N` (`N`
bytes 00, 01, 02, ... wrapping at FF) and `fill:N:XX` (`N` bytes `XX`).

### Configuration keys

| Key | Default | Meaning |
|---|---|---|
| `addressing` | `normal` | `normal`, `extended` or `mixed` |
| `frame` | `8` | sender frame length (`max_frame_data_len`): 8 classic, up to 64 CAN FD |
| `bs`, `stmin` | `0`, `0` | block size and STmin the receiver advertises |
| `rx_padding`, `tx_padding` | `none` | padding byte (`0xCC`) or `none` |
| `n_as`, `n_bs`, `n_cr` | `1000` | timers in ms |
| `rx_buf`, `tx_buf` | `4095` | buffer size: 16, 64 or 4095 |

### Actions and results

| Action | Calls | Results |
|---|---|---|
| `rx <bytes>` | `Reassembler::feed_at` | `progress`, `complete <message>`, `fc <frame>`, `aborted <frame>` (a new first frame replaced a reception), `err <error>` |
| `poll_rx` | `Reassembler::poll_timeout` | `ok`, `err <error>` |
| `reset_rx` | `Reassembler::reset` | `ok` |
| `send <payload>` | `Segmenter::start` | `ok`, `err <error>` |
| `tx` | `Segmenter::next_frame_at` | `frame <bytes>`, `wait_fc`, `done`, `sep <time>` (STmin not over until `<time>`), `err <error>` |
| `fc <bytes>` | `Segmenter::handle_flow_control_at` | `ok`, `err <error>` |
| `confirm` | `Segmenter::frame_confirmed` | `ok` |
| `poll_tx` | `Segmenter::poll_timeout` | `ok`, `err <error>` |
| `reset_tx` | `Segmenter::reset` | `ok` |

A flow control result (`fc`, `aborted`) is compared as it goes on the wire, i.e. padded when
`rx_padding` is set. An `<error>` is either the `IsoTpError` variant name (`SequenceError`) or
its full `Debug` form (`SequenceError { expected: 1, actual: 2 }`).

After the first failing step the rest of that case is skipped, so one mistake is reported once.

## Example

```text
config bs=0 stmin=0
case a 10-byte request in two frames
0  rx 10 0A 00 01 02 03 04 05  -> fc 30 00 00
1  rx 21 06 07 08 09           -> complete seq:10
```
