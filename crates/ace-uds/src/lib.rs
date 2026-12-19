#![no_std]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod constants;
pub mod error;
pub mod ext;
pub mod message;

pub use automotive_diag;
pub use error::{UdsError, ValidationError};
