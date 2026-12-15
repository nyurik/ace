#!/usr/bin/env just --justfile

# How to call the current just executable (quoted: Windows paths may contain `\`).
just := quote(just_executable())
# cargo-binstall needs a workaround due to caching when used in CI
binstall_args := if env('CI', '') != '' {'--no-confirm --no-track --disable-telemetry'} else {''}

# In CI, treat warnings as errors unless CARGO_BUILD_WARNINGS is already set.
# Use `CI=true just ci-test` to run the same checks as the GitHub workflow.
ci_mode := if env('CI', '') != '' {'1'} else {''}
export CARGO_BUILD_WARNINGS := env('CARGO_BUILD_WARNINGS', if ci_mode == '1' {'deny'} else {'warn'})
export RUST_BACKTRACE := env('RUST_BACKTRACE', if ci_mode == '1' {'1'} else {'0'})

@_default:
    {{just}} --list

# Build the whole workspace
build:
    cargo build --workspace --all-features --all-targets

# Quick compile without building binaries
check:
    cargo check --workspace --all-features --all-targets

# Run everything the lint job in CI runs
ci-lint: env-info test-fmt clippy test-doc (deny 'check bans licenses sources') && assert-git-is-clean

# Run all tests as expected by CI (feature/target matrix is ci/verify-matrix.sh)
ci-test: env-info test && assert-git-is-clean

# Generate a code coverage report for codecov.io
ci-coverage: env-info && \
            (coverage '--codecov --output-path target/llvm-cov/codecov.info')
    mkdir -p target/llvm-cov

# Clean all build artifacts
clean:
    cargo clean

# Run cargo clippy
# TODO: these existing lints are relaxed for now and will be addressed later. Fixing them means
# renaming public items (breaking). Remove the `-A` flags as each one is fixed.
clippy *args:
    cargo clippy --workspace --all-features --all-targets {{args}} -- \
        -A clippy::enum_variant_names \
        -A clippy::wrong_self_convention \
        -A clippy::upper_case_acronyms

# Generate code coverage. Installs `cargo llvm-cov` if missing.
coverage *args='--no-clean --open':  (cargo-install 'cargo-llvm-cov')
    cargo llvm-cov --workspace --all-features --all-targets --include-build-script {{args}}

# Check licenses, bans, sources and advisories. CI gates on all but advisories (heapless =0.9.2 has open advisories).
deny *args='check': (cargo-install 'cargo-deny')
    cargo deny {{args}}

# Build (and open) the documentation
docs *args='--open':
    DOCS_RS=1 cargo doc --no-deps {{args}} --workspace --all-features

# Print environment info
env-info:
    @echo "Running in {{if ci_mode == '1' {'CI mode'} else {'dev mode'} }} on {{os()}} / {{arch()}}"
    @echo "PWD {{justfile_directory()}}"
    {{just}} --version
    rustc --version
    cargo --version
    @echo "CARGO_BUILD_WARNINGS='$CARGO_BUILD_WARNINGS'"
    @echo "RUST_BACKTRACE='$RUST_BACKTRACE'"

# Reformat Rust code. Uses nightly (if installed) to also sort imports.
fmt:
    #!/usr/bin/env bash
    set -euo pipefail
    if (rustup toolchain list | grep nightly && rustup component list --toolchain nightly | grep rustfmt) &> /dev/null; then
        cargo +nightly fmt --all -- --config imports_granularity=Module,group_imports=StdExternalCrate
    else
        echo 'Using stable rustfmt. Install nightly for import sorting.'
        cargo fmt --all
    fi

# Sort Cargo.toml files with cargo-sort (not part of the CI gate yet)
fmt-toml *args:  (cargo-install 'cargo-sort')
    cargo sort --workspace --grouped {{args}}

# Run the canonical feature/target matrix on the embedded target
matrix:  (rustup-add-target 'thumbv7em-none-eabihf')
    sh ci/verify-matrix.sh

# Verify the MSRV of every crate (needs cargo-msrv)
msrv:  (cargo-install 'cargo-msrv')
    sh ci/verify-msrv.sh

# Check semver compatibility with the published version
semver *args:  (cargo-install 'cargo-semver-checks')
    sh ci/verify-semver.sh {{args}}

# Run all unit and integration tests. Warnings are denied in CI mode everywhere except ace-macros:
# its trybuild tests build a throwaway project that copies the root `[workspace.dependencies]`,
# and Cargo warns about the entries that project does not use.
test:
    cargo test --workspace --exclude ace-macros --all-features --all-targets
    cargo test --workspace --exclude ace-macros --all-features --doc
    CARGO_BUILD_WARNINGS=warn cargo test -p ace-macros --all-features --all-targets
    CARGO_BUILD_WARNINGS=warn cargo test -p ace-macros --all-features --doc

# Test documentation generation
test-doc:  (docs '')

# Test code formatting
test-fmt:
    cargo fmt --all -- --check

# Find unused dependencies (needs nightly)
udeps:  (cargo-install 'cargo-udeps')
    cargo +nightly udeps --workspace --all-features --all-targets

# Update dependencies, including breaking changes
update:  (cargo-install 'cargo-upgrade' 'cargo-edit')
    cargo upgrade --incompatible --compatible ignore
    cargo update
    # ci/panic-check is a standalone workspace with its own lock, and CI builds it with --locked
    cargo update --manifest-path ci/panic-check/Cargo.toml

# Fail in CI mode if the working tree is dirty
[private]
assert-git-is-clean:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n "$(git status --porcelain --untracked-files=all)" ]; then
        >&2 echo "::error::git repo is not clean. Make sure build artifacts are in .gitignore and no tracked files changed."
        if [[ "{{ci_mode}}" == "1" ]]; then
            git status
            git add . --intent-to-add
            git --no-pager diff
            exit 1
        fi
    fi

# Install a cargo tool if it is missing
[private]
cargo-install $COMMAND $INSTALL_CMD='' *args='':
    #!/usr/bin/env bash
    set -euo pipefail
    unset CARGO_BUILD_WARNINGS
    if ! command -v $COMMAND > /dev/null; then
        echo "$COMMAND could not be found. Installing..."
        if ! command -v cargo-binstall > /dev/null; then
            cargo install ${INSTALL_CMD:-$COMMAND} --locked {{args}}
        else
            cargo binstall ${INSTALL_CMD:-$COMMAND} {{binstall_args}} --locked {{args}}
        fi
    fi

# Add a rustup target if it is missing
[private]
rustup-add-target target:
    #!/usr/bin/env sh
    set -eu
    rustup target list --installed | grep -q {{quote(target)}} || rustup target add {{quote(target)}}
