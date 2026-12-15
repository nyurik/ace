# `ace-proto`

[![GitHub repo](https://img.shields.io/badge/github-oxibus/ace-8da0cb?logo=github)](https://github.com/oxibus/ace)
[![crates.io version](https://img.shields.io/crates/v/ace-proto)](https://crates.io/crates/ace-proto)
[![crate usage](https://img.shields.io/crates/d/ace-proto)](https://crates.io/crates/ace-proto)
[![docs.rs status](https://img.shields.io/docsrs/ace-proto)](https://docs.rs/ace-proto)
[![crates.io license](https://img.shields.io/crates/l/ace-proto)](https://github.com/oxibus/ace/blob/main/LICENSE-APACHE)
[![CI build status](https://github.com/oxibus/ace/actions/workflows/ci.yml/badge.svg)](https://github.com/oxibus/ace/actions)
[![Codecov](https://codecov.io/gh/oxibus/ace/graph/badge.svg?component=ace-proto)](https://app.codecov.io/gh/oxibus/ace/components)

Raw frame wrappers with no protocol knowledge. Provides `UdsFrame<'a>`, `UdsFrameMut<'a>`, `DoipFrame<'a>`, `DoipFrameMut<'a>`, and CAN frame types (`CanFrame`, `CanFrameMut`, `CanFdFrame`, `CanFdFrameMut`).

These types wrap byte slices and provide structural access — length, index, iteration. Protocol semantics are added by extension traits in `ace-uds` and `ace-doip`.
