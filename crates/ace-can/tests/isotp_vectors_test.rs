//! Runs the ISO-TP frame vectors in `tests/vectors/*.txt`.
//!
//! Each vector file drives a `Reassembler` (receiver) and a `Segmenter` (sender) with timestamped
//! frames and checks every result. The format is described in `tests/vectors/README.md`.

use std::fmt::Debug;
use std::fs;
use std::path::Path;

use ace_can::IsoTpError;
use ace_can::isotp::address::IsoTpAddressingMode;
use ace_can::isotp::reassembler::{ReassembleResult, Reassembler, ReassemblerConfig};
use ace_can::isotp::segmenter::{SegmentResult, Segmenter, SegmenterConfig};
use ace_core::clock::{Duration, Instant};

// region: Configuration

#[derive(Clone)]
struct Config {
    addressing: IsoTpAddressingMode,
    frame: usize,
    block_size: u8,
    st_min: u8,
    rx_padding: Option<u8>,
    tx_padding: Option<u8>,
    n_as: Duration,
    n_bs: Duration,
    n_cr: Duration,
    rx_buf: usize,
    tx_buf: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            addressing: IsoTpAddressingMode::Normal,
            frame: 8,
            block_size: 0,
            st_min: 0,
            rx_padding: None,
            tx_padding: None,
            n_as: Duration::from_millis(1_000),
            n_bs: Duration::from_millis(1_000),
            n_cr: Duration::from_millis(1_000),
            rx_buf: 4095,
            tx_buf: 4095,
        }
    }
}

impl Config {
    fn apply(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "addressing" => {
                self.addressing = match value {
                    "normal" => IsoTpAddressingMode::Normal,
                    "extended" => IsoTpAddressingMode::Extended,
                    "mixed" => IsoTpAddressingMode::Mixed,
                    _ => return Err(format!("unknown addressing `{value}`")),
                }
            }
            "frame" => self.frame = parse_num(value)?,
            "bs" => self.block_size = parse_num(value)?,
            "stmin" => self.st_min = parse_num(value)?,
            "rx_padding" => self.rx_padding = parse_padding(value)?,
            "tx_padding" => self.tx_padding = parse_padding(value)?,
            "n_as" => self.n_as = Duration::from_micros(parse_ms(value)?),
            "n_bs" => self.n_bs = Duration::from_micros(parse_ms(value)?),
            "n_cr" => self.n_cr = Duration::from_micros(parse_ms(value)?),
            "rx_buf" => self.rx_buf = parse_num(value)?,
            "tx_buf" => self.tx_buf = parse_num(value)?,
            _ => return Err(format!("unknown config key `{key}`")),
        }
        Ok(())
    }
}

// endregion: Configuration

// region: State machines of a few buffer sizes

/// Buffer sizes are const generics, so a vector picks one of these.
const SIZES: &str = "16, 64 or 4095";

enum Rx {
    S16(Reassembler<16>),
    S64(Reassembler<64>),
    S4095(Box<Reassembler<4095>>),
}

enum Tx {
    S16(Segmenter<16>),
    S64(Segmenter<64>),
    S4095(Box<Segmenter<4095>>),
}

macro_rules! each {
    ($value:expr, $enum:ident, $inner:ident => $body:expr) => {
        match $value {
            $enum::S16($inner) => $body,
            $enum::S64($inner) => $body,
            $enum::S4095($inner) => $body,
        }
    };
}

fn new_rx(config: &Config) -> Result<Rx, String> {
    let rx_config = ReassemblerConfig {
        addressing_mode: config.addressing.clone(),
        block_size: config.block_size,
        st_min: config.st_min,
        padding: config.rx_padding,
        n_cr: config.n_cr,
    };
    Ok(match config.rx_buf {
        16 => Rx::S16(Reassembler::new(rx_config)),
        64 => Rx::S64(Reassembler::new(rx_config)),
        4095 => Rx::S4095(Box::new(Reassembler::new(rx_config))),
        n => return Err(format!("rx_buf {n}: use {SIZES}")),
    })
}

fn new_tx(config: &Config) -> Result<Tx, String> {
    let tx_config = SegmenterConfig {
        addressing_mode: config.addressing.clone(),
        max_frame_data_len: config.frame,
        padding: config.tx_padding,
        n_as: config.n_as,
        n_bs: config.n_bs,
    };
    Ok(match config.tx_buf {
        16 => Tx::S16(Segmenter::new(tx_config)),
        64 => Tx::S64(Segmenter::new(tx_config)),
        4095 => Tx::S4095(Box::new(Segmenter::new(tx_config))),
        n => return Err(format!("tx_buf {n}: use {SIZES}")),
    })
}

// endregion: State machines of a few buffer sizes

// region: Parsing helpers

fn parse_num<T: TryFrom<u64>>(value: &str) -> Result<T, String> {
    let n = match value.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => value.parse(),
    }
    .map_err(|_| format!("bad number `{value}`"))?;
    T::try_from(n).map_err(|_| format!("number out of range `{value}`"))
}

fn parse_padding(value: &str) -> Result<Option<u8>, String> {
    match value {
        "none" => Ok(None),
        _ => parse_num(value).map(Some),
    }
}

/// Milliseconds, optionally with a fraction (`0.5`), as microseconds.
fn parse_ms(value: &str) -> Result<u64, String> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if fraction.len() > 3 {
        return Err(format!("`{value}`: at most 3 decimals (microseconds)"));
    }
    let whole: u64 = whole.parse().map_err(|_| format!("bad time `{value}`"))?;
    let fraction: u64 = if fraction.is_empty() {
        0
    } else {
        format!("{fraction:0<3}")
            .parse()
            .map_err(|_| format!("bad time `{value}`"))?
    };
    Ok(whole * 1_000 + fraction)
}

/// Bytes from hex tokens (`3E`), `seq:N` (0, 1, 2, ... wrapping at 256) and `fill:N:XX`.
fn parse_bytes(tokens: &[&str]) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    for token in tokens {
        if let Some(n) = token.strip_prefix("seq:") {
            let n: usize = parse_num(n)?;
            bytes.extend((0..n).map(|i| (i % 256) as u8));
        } else if let Some(rest) = token.strip_prefix("fill:") {
            let (n, byte) = rest
                .split_once(':')
                .ok_or_else(|| format!("`{token}`: use fill:N:XX"))?;
            let n: usize = parse_num(n)?;
            let byte = u8::from_str_radix(byte, 16).map_err(|_| format!("bad byte `{byte}`"))?;
            bytes.extend(std::iter::repeat_n(byte, n));
        } else {
            let byte =
                u8::from_str_radix(token, 16).map_err(|_| format!("bad hex byte `{token}`"))?;
            if token.len() != 2 {
                return Err(format!("hex byte `{token}` must have two digits"));
            }
            bytes.push(byte);
        }
    }
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// An error matches `expected` when its `Debug` form equals it, or when `expected` is just the
/// variant name.
fn check_error(actual: &IsoTpError, expected: &str) -> Result<(), String> {
    let debug = format!("{actual:?}");
    let variant = debug.split([' ', '(', '{']).next().unwrap_or("");
    if debug == expected || variant == expected {
        Ok(())
    } else {
        Err(format!("expected error `{expected}`, got `{debug}`"))
    }
}

fn unexpected<T: Debug>(expected: &str, actual: T) -> String {
    format!("expected `{expected}`, got `{actual:?}`")
}

// endregion: Parsing helpers

// region: Runner

struct Runner {
    rx: Rx,
    tx: Tx,
}

impl Runner {
    fn new(config: Config) -> Result<Self, String> {
        Ok(Self {
            rx: new_rx(&config)?,
            tx: new_tx(&config)?,
        })
    }

    /// Runs one `<time> <action> [args] -> <result> [args]` line.
    fn step(&mut self, line: &str) -> Result<(), String> {
        let (action, expected) = line
            .split_once("->")
            .ok_or("missing `-> <expected result>`")?;
        let action: Vec<&str> = action.split_whitespace().collect();
        let expected: Vec<&str> = expected.split_whitespace().collect();
        let [time, verb, args @ ..] = action.as_slice() else {
            return Err("expected `<time ms> <action> ...`".into());
        };
        let [want, want_args @ ..] = expected.as_slice() else {
            return Err("empty expected result".into());
        };
        let now = Instant::from_micros(parse_ms(time)?);
        let want_text = want_args.join(" ");

        match *verb {
            "rx" => {
                let frame = parse_bytes(args)?;
                let result = each!(&mut self.rx, Rx, r => r.feed_at(&frame, now));
                self.check_rx(result, want, want_args)
            }
            "send" => {
                let payload = parse_bytes(args)?;
                let result = each!(&mut self.tx, Tx, s => s.start(&payload));
                check_unit(result, want, &want_text)
            }
            "tx" => {
                let mut buf = [0u8; 64];
                let result = each!(&mut self.tx, Tx, s => s.next_frame_at(&mut buf, now));
                match (result, *want) {
                    (Ok(SegmentResult::Frame { len }), "frame") => {
                        let expected = parse_bytes(want_args)?;
                        if buf[..len] == expected[..] {
                            Ok(())
                        } else {
                            Err(format!(
                                "expected frame `{}`, got `{}`",
                                hex(&expected),
                                hex(&buf[..len])
                            ))
                        }
                    }
                    (Ok(SegmentResult::WaitForFlowControl), "wait_fc") => Ok(()),
                    (Ok(SegmentResult::Complete), "done") => Ok(()),
                    (Ok(SegmentResult::WaitForSeparation { ready_at }), "sep") => {
                        let expected = parse_ms(&want_text)?;
                        if ready_at.as_micros() == expected {
                            Ok(())
                        } else {
                            Err(format!(
                                "expected ready at {expected} us, got {} us",
                                ready_at.as_micros()
                            ))
                        }
                    }
                    (Err(error), "err") => check_error(&error, &want_text),
                    (other, _) => Err(unexpected(&expected.join(" "), other)),
                }
            }
            "fc" => {
                let frame = parse_bytes(args)?;
                let result = each!(&mut self.tx, Tx, s => s.handle_flow_control_at(&frame, now));
                check_unit(result, want, &want_text)
            }
            "confirm" => {
                each!(&mut self.tx, Tx, s => s.frame_confirmed(now));
                check_unit(Ok(()), want, &want_text)
            }
            "poll_tx" => {
                let result = each!(&mut self.tx, Tx, s => s.poll_timeout(now));
                check_unit(result, want, &want_text)
            }
            "poll_rx" => {
                let result = each!(&mut self.rx, Rx, r => r.poll_timeout(now));
                check_unit(result, want, &want_text)
            }
            "reset_rx" => {
                each!(&mut self.rx, Rx, r => r.reset());
                check_unit(Ok(()), want, &want_text)
            }
            "reset_tx" => {
                each!(&mut self.tx, Tx, s => s.reset());
                check_unit(Ok(()), want, &want_text)
            }
            _ => Err(format!("unknown action `{verb}`")),
        }
    }

    fn check_rx(
        &self,
        result: Result<ReassembleResult, IsoTpError>,
        want: &str,
        want_args: &[&str],
    ) -> Result<(), String> {
        match (result, want) {
            (Ok(ReassembleResult::InProgress), "progress") => Ok(()),
            (Ok(ReassembleResult::Complete { len }), "complete") => {
                let expected = parse_bytes(want_args)?;
                let actual = each!(&self.rx, Rx, r => r.message(len).map(<[u8]>::to_vec));
                if actual.as_deref() == Some(&expected[..]) {
                    Ok(())
                } else {
                    Err(format!(
                        "expected message `{}`, got `{:?}`",
                        hex(&expected),
                        actual.map(|m| hex(&m))
                    ))
                }
            }
            (Ok(ReassembleResult::FlowControl { frame, .. }), "fc")
            | (
                Ok(ReassembleResult::SessionAborted {
                    flow_control: frame,
                    ..
                }),
                "aborted",
            ) => {
                // The flow control as it goes on the wire: padded when `rx_padding` is set.
                let mut wire = [0u8; 8];
                wire[..3].copy_from_slice(&frame);
                let len =
                    each!(&self.rx, Rx, r => r.pad(&mut wire, 3)).map_err(|e| format!("{e:?}"))?;
                let expected = parse_bytes(want_args)?;
                if wire[..len] == expected[..] {
                    Ok(())
                } else {
                    Err(format!(
                        "expected flow control `{}`, got `{}`",
                        hex(&expected),
                        hex(&wire[..len])
                    ))
                }
            }
            (Err(error), "err") => check_error(&error, &want_args.join(" ")),
            (other, _) => Err(unexpected(want, other)),
        }
    }
}

fn check_unit(result: Result<(), IsoTpError>, want: &str, want_text: &str) -> Result<(), String> {
    match (result, want) {
        (Ok(()), "ok") => Ok(()),
        (Err(error), "err") => check_error(&error, want_text),
        (other, _) => Err(unexpected(want, other)),
    }
}

/// Runs one vector file and returns its failures (`file:line: message`) and its step count.
fn run_file(path: &Path) -> (Vec<String>, usize) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = fs::read_to_string(path).expect("readable vector file");
    let mut failures = Vec::new();
    let mut steps = 0;
    let mut config = Config::default();
    let mut case = String::from("(start)");
    let mut runner: Option<Runner> = None;
    let mut skip_case = false;

    for (index, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let at = format!("{name}:{} [{case}]", index + 1);

        if let Some(rest) = line.strip_prefix("config ") {
            for pair in rest.split_whitespace() {
                let result = pair
                    .split_once('=')
                    .ok_or_else(|| format!("`{pair}`: use key=value"))
                    .and_then(|(key, value)| config.apply(key, value));
                if let Err(message) = result {
                    failures.push(format!("{at}: {message}"));
                }
            }
            runner = None;
            continue;
        }
        if let Some(rest) = line.strip_prefix("case ") {
            case = rest.trim().to_string();
            runner = None;
            skip_case = false;
            continue;
        }
        if skip_case {
            continue;
        }
        if runner.is_none() {
            match Runner::new(config.clone()) {
                Ok(r) => runner = Some(r),
                Err(message) => {
                    failures.push(format!("{at}: {message}"));
                    skip_case = true;
                    continue;
                }
            }
        }
        let Some(r) = runner.as_mut() else {
            continue;
        };
        steps += 1;
        if let Err(message) = r.step(line) {
            failures.push(format!("{at}: `{line}`: {message}"));
            // Later steps of a failed case would only report follow-on errors.
            skip_case = true;
        }
    }
    (failures, steps)
}

// endregion: Runner

#[test]
fn isotp_vectors() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("tests/vectors exists")
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no vector files in {}", dir.display());

    let mut failures = Vec::new();
    for file in &files {
        let (file_failures, steps) = run_file(file);
        assert!(steps > 0, "{} has no steps", file.display());
        failures.extend(file_failures);
    }
    assert!(
        failures.is_empty(),
        "{} vector failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The runner itself must report a wrong expectation, or a vector could never fail.
#[test]
fn a_wrong_expectation_fails() {
    let mut runner = Runner::new(Config::default()).expect("default config");
    assert!(runner.step("0 rx 02 3E 00 -> complete 3E 00").is_ok());
    assert!(runner.step("0 rx 02 3E 00 -> complete 3E 01").is_err());
    assert!(runner.step("0 rx 02 3E 00 -> progress").is_err());
    assert!(runner.step("0 rx 00 00 -> err InvalidLength").is_err());
    assert!(runner.step("0 rx 00 00 -> err EmptySingleFrame").is_ok());
    assert!(runner.step("0 send 01 02 -> ok").is_ok());
    assert!(runner.step("0 tx -> frame 02 01 03").is_err());
}
