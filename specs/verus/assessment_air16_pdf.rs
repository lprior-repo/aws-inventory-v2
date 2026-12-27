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
