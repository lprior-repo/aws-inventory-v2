#![forbid(unsafe_code)]

// `decision.rs` declares its own `proofs` module (cfg(kani)), read from
// `src/report_command/decision/proofs.rs`.
#[allow(
    dead_code,
    reason = "the binary uses every item; these harnesses use some"
)]
#[path = "../../../src/report_command/decision.rs"]
mod decision;
