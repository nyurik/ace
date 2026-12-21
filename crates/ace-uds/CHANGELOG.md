# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.0](https://github.com/oxibus/ace/compare/ace-uds-v0.7.0...ace-uds-v0.8.0) - 2026-12-21

### Added

- [**breaking**] use automotive_diag DIDs, DTC groups, unit formats ([#42](https://github.com/oxibus/ace/pull/42))
- [**breaking**] use automotive_diag for UDS and DoIP definitions ([#25](https://github.com/oxibus/ace/pull/25))

### Other

- update automotive_diag to 0.6 ([#52](https://github.com/oxibus/ace/pull/52))
- compile the README examples as doctests ([#37](https://github.com/oxibus/ace/pull/37))

## [0.7.0](https://github.com/oxibus/ace/compare/ace-uds-v0.6.1...ace-uds-v0.7.0) - 2026-12-15

### Added

- feat(defmt), feat(server), fix: defmt support, 9 UDS service hooks, audit hardening ([#15](https://github.com/oxibus/ace/pull/15))
- Add repr conversions to FrameCodec to support easy conversions

### Fixed

- Fix Functional Group addressing for encoding
- further dtc struct support and fixes
- make workspace pass strict clippy CI
- correct the declared MSRV after dependency validation
- [**breaking**] make capacity limits enforceable and their errors explicit
- tests

### Other

- move CI into just, switch to release-plz, add coverage ([#21](https://github.com/oxibus/ace/pull/21))
- format toml files ([#26](https://github.com/oxibus/ace/pull/26))
- add LICENSE-MIT, match published versions, add README badges ([#23](https://github.com/oxibus/ace/pull/23))
- run just fmt ([#22](https://github.com/oxibus/ace/pull/22))
- bump deps ([#19](https://github.com/oxibus/ace/pull/19))
- Merge pull request #11 from samp-reston/fix/clear_dtc
- prepare 0.6.0 release discipline
- establish release verification and MSRV matrix
- baseline - warning-clean and ace-api rename with styles
- release 0.5.5
- release 0.5.3
- release 0.5.2
- release 0.5.1
- Release
- Add alloc compatability with a Facade ACE crate
- release 0.4.0
- release 0.3.1
- bump to 0.3.0
- Introduce IntoOwned for ownership of data for Alloc consumers
- bump versions for 0.2.2
- Release
- Release
- update tomls
- Initial Commit
