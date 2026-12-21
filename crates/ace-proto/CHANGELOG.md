# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.0](https://github.com/oxibus/ace/compare/ace-proto-v0.7.0...ace-proto-v0.8.0) - 2026-12-21

### Added

- [**breaking**] use automotive_diag for UDS and DoIP definitions ([#25](https://github.com/oxibus/ace/pull/25))

### Other

- compile the README examples as doctests ([#37](https://github.com/oxibus/ace/pull/37))

## [0.7.0](https://github.com/oxibus/ace/compare/ace-proto-v0.6.1...ace-proto-v0.7.0) - 2026-12-15

### Added

- feat(defmt), feat(server), fix: defmt support, 9 UDS service hooks, audit hardening ([#15](https://github.com/oxibus/ace/pull/15))
- [**breaking**] make addressing a property of the frame and honour functional suppression
- Add repr conversions to FrameCodec to support easy conversions

### Fixed

- make workspace pass strict clippy CI
- correct the declared MSRV after dependency validation
- [**breaking**] make capacity limits enforceable and their errors explicit
- tests

### Other

- format toml files ([#26](https://github.com/oxibus/ace/pull/26))
- add LICENSE-MIT, match published versions, add README badges ([#23](https://github.com/oxibus/ace/pull/23))
- run just fmt ([#22](https://github.com/oxibus/ace/pull/22))
- bump deps ([#19](https://github.com/oxibus/ace/pull/19))
- prepare 0.6.0 release discipline
- establish release verification and MSRV matrix
- release 0.5.5
- release 0.5.3
- release 0.5.2
- release 0.5.1
- Release
- release 0.4.0
- release 0.3.1
- bump to 0.3.0
- bump versions for 0.2.2
- Release
- Release
- update tomls
- Initial Commit
