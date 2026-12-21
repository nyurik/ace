# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.0](https://github.com/oxibus/ace/compare/ace-server-v0.7.0...ace-server-v0.8.0) - 2026-12-21

### Added

- [**breaking**] use automotive_diag DIDs, DTC groups, unit formats ([#42](https://github.com/oxibus/ace/pull/42))
- [**breaking**] use automotive_diag for UDS and DoIP definitions ([#25](https://github.com/oxibus/ace/pull/25))
- *(server)* configurable default session ([#34](https://github.com/oxibus/ace/pull/34))
- *(server)* add UdsServer::handler and handler_mut ([#46](https://github.com/oxibus/ace/pull/46))

### Fixed

- *(server)* ask the handler whether a DTC report type is supported before checking the length ([#45](https://github.com/oxibus/ace/pull/45))
- *(server)* convert the pending request SID to u8 ([#50](https://github.com/oxibus/ace/pull/50))
- *(server)* repeat 0x78 before the response-pending timeout runs out ([#35](https://github.com/oxibus/ace/pull/35))
- *(server)* accept suppressed TesterPresent while request is pending ([#32](https://github.com/oxibus/ace/pull/32))

### Other

- update automotive_diag to 0.6 ([#52](https://github.com/oxibus/ace/pull/52))
- [**breaking**] rename P2/P2* timing API to response_timeout / response_pending_timeout ([#51](https://github.com/oxibus/ace/pull/51))
- use automotive_diag constants in server, client and gateway ([#43](https://github.com/oxibus/ace/pull/43))
- compile the README examples as doctests ([#37](https://github.com/oxibus/ace/pull/37))

## [0.7.0](https://github.com/oxibus/ace/compare/ace-server-v0.6.1...ace-server-v0.7.0) - 2026-12-15

### Added

- feat(defmt), feat(server), fix: defmt support, 9 UDS service hooks, audit hardening ([#15](https://github.com/oxibus/ace/pull/15))
- [**breaking**] answer handler errors, honour 0x78, validate response sources, and model many connections
- [**breaking**] make addressing a property of the frame and honour functional suppression

### Fixed

- make workspace pass strict clippy CI
- close Phase 8 protocol and timing gaps
- correct the declared MSRV after dependency validation
- honour the advertised ISO-TP block size and expire security state on reset
- [**breaking**] make capacity limits enforceable and their errors explicit
- make the no_std claim true and document consumer subsets
- tests

### Other

- format toml files ([#26](https://github.com/oxibus/ace/pull/26))
- add LICENSE-MIT, match published versions, add README badges ([#23](https://github.com/oxibus/ace/pull/23))
- run just fmt ([#22](https://github.com/oxibus/ace/pull/22))
- bump deps ([#19](https://github.com/oxibus/ace/pull/19))
- add repo tooling and make CI=1 just ci-test / ci-lint pass ([#16](https://github.com/oxibus/ace/pull/16))
- add coding standards + glossary, drop dangling ADR references
- harden beta clippy and GitLab caching
- prepare 0.6.0 release discipline
- index runnable consumer examples
- add runnable consumer subset examples
- establish release verification and MSRV matrix
- lock in that service support does not depend on addressing mode
- move foundation abstractions from ace-sim into ace-core
- baseline - warning-clean and ace-api rename with styles
- release 0.5.5
- release 0.5.3
- release 0.5.2
- release 0.5.1
- Release
- Add alloc compatability with a Facade ACE crate
- release 0.4.0
- Add Constant Generics to struct/enum definitions to allow for heapless memory
- release 0.3.1
- bump to 0.3.0
- Introduce IntoOwned for ownership of data for Alloc consumers
- bump versions for 0.2.2
- Release
- Release
- update tomls
- Initial Commit
