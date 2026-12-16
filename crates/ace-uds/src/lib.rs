#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod constants;
pub mod error;
pub mod ext;
pub mod message;

pub use automotive_diag;
pub use error::{UdsError, ValidationError};
