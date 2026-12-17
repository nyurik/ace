#![no_std]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

pub mod bus;
pub mod can_bus;
pub mod clock;
pub mod fault;
pub mod io;
pub mod node;
pub mod rng;
pub mod tcp_bus;
pub mod trace;
pub mod two_tier_runner;
