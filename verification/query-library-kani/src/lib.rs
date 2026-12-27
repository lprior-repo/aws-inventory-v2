#![forbid(unsafe_code)]

#[allow(
    dead_code,
    reason = "the binary uses every item; these harnesses use some"
)]
#[path = "../../../src/query_command/decision.rs"]
mod decision;
