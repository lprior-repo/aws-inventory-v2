//! The pure, dependency-free modules of `aws-inventory cost`, compiled on
//! their own so `cargo kani` checks their harnesses without building the
//! whole workspace (whose other crates' `cfg(kani)` code does not compile).

#[path = "../../../src/cost_command/convert.rs"]
pub mod convert;
#[path = "../../../src/cost_command/fold.rs"]
pub mod fold;
