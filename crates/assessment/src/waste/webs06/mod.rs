//! webs06 — EBS waste checks and their production savings intake.
//!
//! - [`checks`]: the pure classification core (legacy magnetic rate gap,
//!   oversized filesystem with guest evidence).
//! - [`intake`]: the typed, current-only, findings-driven savings projection
//!   with exact identity binding.

pub mod checks;
mod flux_core;
pub mod intake;

pub use checks::{
    CheckId, Classification, EbsRates, FilesystemObservation, Finding, Guidance, NoFindingReason,
    NotAssessedReason, Protection, VolumeEvidence, VolumeId, VolumeType, classify, evaluate_webs06,
    finding_for, guidance_for, threshold_classification,
};
pub use intake::{
    IntakeError, PricingAuthority, Webs06Identity, amount_text, current_savings_recommendation, write_amount_text,
};
