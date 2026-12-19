#![cfg_attr(not(feature = "tokio"), no_std)]

pub use automotive_diag;

pub mod codec;
pub mod error;
pub mod ext;
pub mod header;
pub mod message;
pub mod payload;
pub mod session;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
