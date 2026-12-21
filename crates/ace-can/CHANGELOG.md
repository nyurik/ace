# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.0](https://github.com/oxibus/ace/compare/ace-can-v0.7.0...ace-can-v0.8.0) - 2026-12-21

### Added

- *(can)* [**breaking**] optional limit on consecutive FC WAIT frames on the sender ([#41](https://github.com/oxibus/ace/pull/41))
- *(can)* read-only state accessors on the segmenter ([#38](https://github.com/oxibus/ace/pull/38))
- *(can)* opt-in classic CAN length checks in the reassembler ([#36](https://github.com/oxibus/ace/pull/36))

### Fixed

- *(can)* CAN FD single frames use the escape form above 8 bytes ([#40](https://github.com/oxibus/ace/pull/40))
- *(can)* leave room for the address byte in extended/mixed addressing ([#39](https://github.com/oxibus/ace/pull/39))

### Other

- compile the README examples as doctests ([#37](https://github.com/oxibus/ace/pull/37))

## [0.7.0](https://github.com/oxibus/ace/compare/ace-can-v0.6.1...ace-can-v0.7.0) - 2026-12-15

### Added

- feat(defmt), feat(server), fix: defmt support, 9 UDS service hooks, audit hardening ([#15](https://github.com/oxibus/ace/pull/15))

### Fixed

- make workspace pass strict clippy CI
- close Phase 8 protocol and timing gaps
- correct the declared MSRV after dependency validation
- honour the advertised ISO-TP block size and expire security state on reset
- [**breaking**] make capacity limits enforceable and their errors explicit
- tests

### Other

- format toml files ([#26](https://github.com/oxibus/ace/pull/26))
- add LICENSE-MIT, match published versions, add README badges ([#23](https://github.com/oxibus/ace/pull/23))
- run just fmt ([#22](https://github.com/oxibus/ace/pull/22))
- bump deps ([#19](https://github.com/oxibus/ace/pull/19))
- prepare 0.6.0 release discipline
- add runnable consumer subset examples
- establish release verification and MSRV matrix
- baseline - warning-clean and ace-api rename with styles
- release 0.5.5
- release 0.5.3
- release 0.5.2
- release 0.5.1
- Release
- release 0.4.0
- Add Constant Generics to struct/enum definitions to allow for heapless memory
- release 0.3.1
- bump to 0.3.0
- bump versions for 0.2.2
- Release
- Release
- update tomls
- Initial Commit
