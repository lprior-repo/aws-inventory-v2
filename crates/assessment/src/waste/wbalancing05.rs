//! Balancing hygiene policy: unreferenced shared listeners and duplicate
//! overlapping load-balancer footprints. The pure decision core, production
//! pricing adapter, and deterministic public batch consumer live in submodules.

pub mod core;
mod pricing;

#[cfg(test)]
mod tests;

pub use core::decision::threshold_met;
pub use core::*;
pub use pricing::*;
