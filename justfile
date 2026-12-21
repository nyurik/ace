#!/usr/bin/env just --justfile

# How to call the current just executable. Note that just_executable() may have `\` in Windows paths, so we need to quote it.
just := quote(just_executable())
# cargo-binstall needs a workaround due to caching when used in CI
binstall_args := if env('CI', '') != '' {'--no-confirm --no-track --disable-telemetry'} else {''}

# Crates that must stay no_std. ace-api, ace-tests and ace-transport are host-side, ace-macros is a proc-macro.
no_std_crates := '--workspace --exclude ace-api --exclude ace-macros --exclude ace-tests --exclude ace-transport'
# Features that need std, so they are never built for bare-metal targets
host_features := 'default,std,serde,tokio'
# Symbols that only exist if the optimiser could not remove a panic path
panic_symbols := 'core::panicking|slice_index_fail|slice_start_index|slice_end_index|unwrap_failed|expect_failed|panic_bounds_check|unreachable_display|panic_const|str::slice_error'

# if running in CI, treat warnings as errors by setting CARGO_BUILD_WARNINGS to 'deny' unless it is already set
# Use `CI=true just ci-test` to run the same tests as in GitHub CI.
# Use `just env-info` to see the current value of CARGO_BUILD_WARNINGS
ci_mode := if env('CI', '') != '' {'1'} else {''}
export CARGO_BUILD_WARNINGS := env('CARGO_BUILD_WARNINGS', if ci_mode == '1' {'deny'} else {'warn'})
export RUST_BACKTRACE := env('RUST_BACKTRACE', if ci_mode == '1' {'1'} else {'0'})

@_default:
    {{just}} --list

# Accept the current output of the insta snapshot tests, then review the diff
bless *args:  (cargo-install 'cargo-insta')
    cargo insta test --accept --workspace --exclude ace-macros --all-features {{args}}

# Build the project
build:
    cargo build --workspace --all-features --all-targets

# Build each no_std crate on its own for bare-metal targets, with every feature combination they support
build-embedded:  (cargo-install 'cargo-hack')
    rustup target add thumbv7em-none-eabihf thumbv6m-none-eabi riscv32imc-unknown-none-elf
    cargo hack build --target=thumbv7em-none-eabihf {{no_std_crates}} --feature-powerset --exclude-features {{host_features}}
    # Cortex-M0 and RISC-V (no atomics extension) lack atomic CAS, which `bytes` needs for `alloc`
    cargo hack build --target=thumbv6m-none-eabi --target=riscv32imc-unknown-none-elf {{no_std_crates}} --feature-powerset --exclude-features {{host_features}},alloc

# Quick compile without building a binary
check:
    cargo check --workspace --all-features --all-targets

# Generate code coverage report to upload to codecov.io
ci-coverage: env-info && \
            (coverage '--codecov --output-path target/llvm-cov/codecov.info')
    # ATTENTION: the full file path above is used in the CI workflow
    mkdir -p target/llvm-cov

# Run all bare-metal checks as expected by CI
ci-embedded: env-info build-embedded test-no-panic && assert-git-is-clean

# Run all lints as expected by CI
ci-lint: env-info test-fmt clippy test-doc deny package && assert-git-is-clean

# Run all tests as expected by CI
ci-test: env-info test test-features && assert-git-is-clean

# Run all tests as expected by CI using the MSRV toolchain
ci-test-msrv:
    RUSTUP_TOOLCHAIN="$({{just}} get-msrv)" {{just}} ci-test

# Clean all build artifacts
clean:
    cargo clean

# TODO: these existing lints are relaxed for now and will be addressed later. Fixing them means
# renaming public items (breaking). Remove the `-A` flags as each one is fixed.
# Run cargo clippy to lint the code
clippy *args:
    cargo clippy --workspace --all-features --all-targets {{args}} -- \
        -A clippy::enum_variant_names \
        -A clippy::wrong_self_convention \
        -A clippy::upper_case_acronyms

# Warnings are not denied here: `test` is the warnings gate, and ace-macros' trybuild project always warns.
# Generate code coverage report. Will install `cargo llvm-cov` if missing.
coverage *args='--no-clean --open':  (cargo-install 'cargo-llvm-cov') (cargo-install 'cargo-nextest')
    CARGO_BUILD_WARNINGS=warn cargo llvm-cov nextest --workspace --all-features --all-targets --include-build-script {{args}}

# Check licenses, bans, sources and advisories
deny *args='check':  (cargo-install 'cargo-deny')
    cargo deny {{args}}

# Build and open code documentation
docs *args='--open':
    DOCS_RS=1 cargo doc --no-deps {{args}} --workspace --all-features

# Print environment info
env-info:
    @echo "Running {{if ci_mode == '1' {'in CI mode'} else {'in dev mode'} }} on {{os()}} / {{arch()}}"
    @echo "PWD {{justfile_directory()}}"
    {{just}} --version
    rustc --version
    cargo --version
    rustup --version
    @echo "CARGO_BUILD_WARNINGS='$CARGO_BUILD_WARNINGS'"
    @echo "RUST_BACKTRACE='$RUST_BACKTRACE'"

# Reformat all code `cargo fmt`. If nightly is available, use it for better results
fmt:
    #!/usr/bin/env bash
    set -euo pipefail
    if (rustup toolchain list | grep nightly && rustup component list --toolchain nightly | grep rustfmt) &> /dev/null; then
        echo 'Reformatting Rust code using nightly Rust fmt to sort imports'
        cargo +nightly fmt --all -- --config imports_granularity=Module,group_imports=StdExternalCrate
    else
        echo 'Reformatting Rust with the stable cargo fmt.  Install nightly with `rustup install nightly` for better results'
        cargo fmt --all
    fi

# Reformat all Cargo.toml files using cargo-sort (not part of the CI gate yet)
fmt-toml *args:  (cargo-install 'cargo-sort')
    cargo sort --workspace --grouped {{args}}

# Get a package field from the metadata
get-crate-field field package='ace-core':  (assert-cmd 'jq')
    @cargo metadata --no-deps --format-version 1 | jq -e -r '.packages | map(select(.name == "{{package}}")) | first | .{{field}} // error("Field \"{{field}}\" is missing in Cargo.toml for package {{package}}")'

# Get the minimum supported Rust version (MSRV) for the crate
get-msrv package='ace-core':  (get-crate-field 'rust_version' package)

# --no-verify: verifying would build each crate against the crates.io release of any sibling crate
# whose version is unchanged, so a cross-crate API change would fail until release-plz bumps it.
# release-plz publishes in dependency order, which is where the real build check happens.
# Package all publishable crates and check their manifests and file lists (ace-tests and ace-transport are publish = false)
package:
    cargo package --workspace --exclude ace-tests --exclude ace-transport --locked --no-verify

# Run release-plz, e.g. `just release update` to preview the next release locally
release *args:  (cargo-install 'release-plz')
    release-plz {{args}}

# Check semver compatibility with the published version of each crate
semver *args:  (cargo-install 'cargo-semver-checks')
    cargo semver-checks --workspace --exclude ace-macros {{args}}

# Warnings are denied in CI everywhere except ace-macros: its trybuild tests build a throwaway project
# that copies the root `[workspace.dependencies]`, and Cargo warns about the entries that project does not use.
# Run all unit, integration and doc tests
test:  (cargo-install 'cargo-nextest')
    cargo nextest run --workspace --exclude ace-macros --all-features --all-targets
    CARGO_BUILD_WARNINGS=warn cargo nextest run --package ace-macros --all-features --all-targets
    cargo test --doc --workspace --all-features

# Test documentation generation
test-doc:  (docs '')

# Check each feature of every crate on its own, and test feature subsets hidden by workspace feature unification
test-features:  (cargo-install 'cargo-hack')
    cargo hack check --workspace --each-feature --all-targets
    cargo hack test --package ace-core --package ace-tests --each-feature --all-targets

# Test code formatting
test-fmt:
    cargo fmt --all -- --check

# Build the reference firmware in tests/no-panic and fail if its ELF links any panic path
test-no-panic:  (rustup-add-target 'thumbv7em-none-eabihf')
    #!/usr/bin/env bash
    set -euo pipefail
    # tests/no-panic is a standalone workspace. Seed its (untracked) lockfile from the root one so it
    # uses the same pinned dependencies, and stays in sync with crate versions bumped by release-plz.
    cp Cargo.lock tests/no-panic/Cargo.lock
    cargo build --release --manifest-path tests/no-panic/Cargo.toml --target thumbv7em-none-eabihf --target-dir target/no-panic
    symbols="$(nm -C target/no-panic/thumbv7em-none-eabihf/release/no-panic)"
    if grep -E '{{panic_symbols}}' <<< "$symbols"; then
        echo "The firmware links the panic paths listed above" >&2
        exit 1
    fi

# Find unused dependencies. Uses `cargo-udeps`
udeps:  (cargo-install 'cargo-udeps')
    cargo +nightly udeps --workspace --all-features --all-targets

# Update all dependencies, including breaking changes. Requires nightly toolchain (install with `rustup install nightly`)
update:  (cargo-install 'cargo-upgrade' 'cargo-edit')
    cargo upgrade --incompatible --compatible ignore
    cargo update
    cargo upgrade --incompatible --compatible ignore --manifest-path tests/no-panic/Cargo.toml

# Ensure that a certain command is available
[private]
assert-cmd command:
    @if ! type {{command}} > /dev/null; then \
        echo "Command '{{command}}' could not be found. Please make sure it has been installed on your computer." ;\
        exit 1 ;\
    fi

# Make sure the git repo has no uncommitted changes. Fails if CI envvar is set.
[private]
assert-git-is-clean:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "$(git status --porcelain --untracked-files=all)" ]; then
        >&2 echo "::error::git repo is not clean. Make sure compilation and tests artifacts are in the .gitignore, and no repo files are modified."
        if [[ "{{ci_mode}}" == "1" ]]; then
            >&2 echo "::group::git status"
            git status
            >&2 echo "::endgroup::"
            >&2 echo "::group::git diff (tracked changes)"
            git add . --intent-to-add
            git --no-pager diff
            >&2 echo "::endgroup::"
            exit 1
        else
            >&2 echo "git repo is not clean, but not failing because CI mode is not enabled."
        fi
    fi

# Check if a certain Cargo command is installed, and install it if needed
[private]
cargo-install $COMMAND $INSTALL_CMD='' *args='':
    #!/usr/bin/env bash
    set -euo pipefail
    unset CARGO_BUILD_WARNINGS
    if ! command -v $COMMAND > /dev/null; then
        echo "$COMMAND could not be found. Installing..."
        if ! command -v cargo-binstall > /dev/null; then
            set -x
            cargo install ${INSTALL_CMD:-$COMMAND} --locked {{args}}
            { set +x; } 2>/dev/null
        else
            set -x
            cargo binstall ${INSTALL_CMD:-$COMMAND} {{binstall_args}} --locked {{args}}
            { set +x; } 2>/dev/null
        fi
    fi

# Check if cargo target is already installed, and install if needed
[private]
rustup-add-target target:
    #!/usr/bin/env sh
    set -eu
    rustup target list --installed | grep -q {{quote(target)}} || rustup target add {{quote(target)}}
