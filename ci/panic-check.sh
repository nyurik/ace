#!/usr/bin/env sh
set -eu

# Builds the reference firmware in ci/panic-check (a UDS server with a stub handler) in release
# mode for a bare-metal target and fails if the linked ELF still calls into the panic machinery.
# A panic path that the optimiser cannot remove is a path where bad input can reach a panic.
#
# Limit: this covers the code the firmware calls (request handling, tick, outbox, reset). It does
# not prove other crates or other handler code are panic-free.

JOBS="${CARGO_BUILD_JOBS:-2}"
TARGET="thumbv7em-none-eabihf"
DIR="$(dirname "$0")/panic-check"

cargo build --release --locked --manifest-path "$DIR/Cargo.toml" --target "$TARGET" -j "$JOBS"

ELF="$DIR/target/$TARGET/release/panic-check"
PATTERN='core::panicking|slice_index_fail|slice_start_index|slice_end_index|unwrap_failed|expect_failed|panic_bounds_check|unreachable_display|panic_const|str::slice_error'

if nm -C "$ELF" | grep -E "$PATTERN"; then
    echo "panic-check: the firmware still links panic paths (listed above)" >&2
    exit 1
fi
echo "panic-check: no panic symbols in $ELF"
