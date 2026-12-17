#![no_std]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

pub mod client;
pub mod config;
pub mod error;
pub mod event;
pub mod node;
pub mod pending;

pub use error::ClientError;
// pub use node::{SIM_MAX_FRAME, SIM_MAX_OUTBOX};
