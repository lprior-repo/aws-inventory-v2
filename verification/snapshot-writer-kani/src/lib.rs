#![forbid(unsafe_code)]

#[allow(
    dead_code,
    reason = "the binary uses every item; these harnesses use some"
)]
#[path = "../../../src/snapshot_command/plan/decision.rs"]
mod decision;
#[cfg(kani)]
#[path = "../../../src/snapshot_command/plan/proofs.rs"]
mod proofs;
