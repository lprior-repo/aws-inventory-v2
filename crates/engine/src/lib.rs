#![forbid(unsafe_code)]
#![deny(unused_must_use)]

#[cfg(test)]
extern crate self as inventory_engine;

pub mod cadence;
pub mod inventory;
pub mod limiter;
mod postgres_version;
pub mod sql;
