//! AIR16 standalone PDF decision verifier.
//!
//! Reuses the production `crates/assessment/src/report/pdf/decision.rs`
//! verbatim (no copied assertions, no redefinitions): the PDF decision
//! assertions live once in the shared block
//! `specs/verus/assessment_air16_pdf_block.rs`, included below by #[path].
//!
//! The `evidence` module shim maps the production include paths so the
//! single-file verifier resolves `crate::evidence::status` the same way the
//! full crate does (`crates/assessment/src/evidence/status.rs` is
//! self-contained and pulls no other crate modules).

#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/evidence/status.rs"]
pub mod section_status;

pub mod evidence {
    pub mod status {
        pub use crate::section_status::*;
    }
}

#[path = "../../crates/assessment/src/report/pdf/decision.rs"]
mod pdf_decision;

#[path = "assessment_air16_pdf_block.rs"]
mod pdf_proof_block;

fn main() {}
