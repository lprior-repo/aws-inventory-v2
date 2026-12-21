//! Savings-CSV projection for the wec202 EC2 waste checks.
//!
//! Pure, deterministic, table-driven; no I/O. The projection joins pricing
//! only on proven quantities: a [`Classification::Priced`] row carries the
//! computed monthly cost delta as its priced component, so no billing claim
//! is ever derived from the hygiene flag alone. Every unpriced outcome
//! (`NotAssessed`, `NotEligible`, `Excluded`, `BelowThreshold`) is emitted
//! with an explicit unpriced reason — unknown or partial evidence is never a
//! zero, a negative, or a proof of completion.

use super::{CheckId, Classification, NotAssessedReason};

/// One per-subject finding handed to the projection by the consuming
/// boundary. The subject ID is the stable deployed-instance identity; the
/// check ID and classification come from a `classify` call on that subject's
/// own evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Stable identity of the deployed instance the finding is about.
    pub subject_id: i128,
    /// Which wec202 check produced the classification.
    pub check: CheckId,
    /// The classification for this (subject, check) pair.
    pub classification: Classification,
}

impl Finding {
    /// Construct a finding for one deployed subject and check.
    pub const fn new(subject_id: i128, check: CheckId, classification: Classification) -> Self {
        Self {
            subject_id,
            check,
            classification,
        }
    }
}

/// Why a projected row carries no priced savings component.
///
/// Row text is produced by `row_for` directly; the enum is the typed contract
/// for callers that need to inspect the unpriced cause without parsing CSV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum UnpricedReason {
    /// Evidence insufficient: the classification's not-assessed reason.
    NotAssessed(NotAssessedReason),
    /// The instance kind does not match this check's eligible kinds.
    NotEligible,
    /// Protection or retention blocks cleanup guidance.
    Excluded(&'static str),
    /// The signal gate or threshold rejected the delta; the delta itself is
    /// not a savings claim.
    BelowThreshold,
}

/// Maximum encoded subject-ID length before the projection rejects the row.
pub const MAX_SUBJECT_ID_DIGITS: usize = 39;

/// Why a row cannot be projected at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec202ProjectionError {
    /// The encoded row would exceed the bounded output width.
    RowTooLong,
    /// The classification carries a negative delta, which cannot be priced.
    InvalidDelta,
    /// The same subject and check produced conflicting classifications.
    ConflictingFinding,
}

/// The bounded, table-driven CSV row for one finding.
///
/// Header order (mirrors the consuming savings boundary):
/// `subject_id,check_id,priced,amount_cents,unpriced_reason`.
const HEADER: &str = "subject_id,check_id,priced,amount_cents,unpriced_reason";

/// Encode the savings CSV for a batch of findings.
///
/// Deterministic pure transformation; no I/O. Exact duplicates for the same
/// subject and check collapse to their first occurrence; conflicting results
/// for that key reject the whole batch before any row is encoded. Distinct
/// subjects or checks retain their own rows. The header is always emitted
/// first. Unknown or partial evidence yields an explicit `unpriced_reason`,
/// never an amount.
pub fn encode_savings_csv_for_findings(
    findings: &[Finding],
) -> Result<String, Wec202ProjectionError> {
    let unique = unique_findings(findings)?;
    let mut rows: Vec<String> = Vec::new();
    rows.push(HEADER.to_string());
    for finding in unique {
        rows.push(row_for(finding)?);
    }
    let mut csv = rows.join("\n");
    csv.push('\n');
    Ok(csv)
}

/// Collapse exact duplicate evidence while preserving first-seen key order.
fn unique_findings(findings: &[Finding]) -> Result<Vec<&Finding>, Wec202ProjectionError> {
    let mut unique: Vec<&Finding> = Vec::new();
    for finding in findings {
        match unique.iter().find(|existing| {
            existing.subject_id == finding.subject_id && existing.check == finding.check
        }) {
            Some(existing) if *existing == finding => {}
            Some(_) => return Err(Wec202ProjectionError::ConflictingFinding),
            None => unique.push(finding),
        }
    }
    Ok(unique)
}

/// Encode one bounded CSV row for a single finding.
fn row_for(finding: &Finding) -> Result<String, Wec202ProjectionError> {
    let subject = subject_id_text(finding.subject_id)?;
    let (priced, amount, unpriced) = match finding.classification {
        Classification::Priced { monthly_savings } => {
            if monthly_savings <= 0 {
                return Err(Wec202ProjectionError::InvalidDelta);
            }
            // Bounds are already enforced: the subject ID encodes within
            // MAX_SUBJECT_ID_DIGITS and any i128 encodes within 40 bytes.
            ("true", monthly_savings.to_string(), String::new())
        }
        Classification::BelowThreshold { .. } => {
            ("false", String::new(), "below-threshold".to_string())
        }
        Classification::NotAssessed(reason) => (
            "false",
            String::new(),
            unpriced_not_assessed(reason).to_string(),
        ),
        Classification::NotEligible => ("false", String::new(), "not-eligible".to_string()),
        Classification::Excluded(exclusion) => (
            "false",
            String::new(),
            exclusion_text(exclusion).to_string(),
        ),
    };
    Ok(format!(
        "{},{},{},{},{}",
        subject,
        finding.check.as_str(),
        priced,
        amount,
        unpriced
    ))
}

/// The explicit unpriced reason for a not-assessed classification.
fn unpriced_not_assessed(reason: NotAssessedReason) -> &'static str {
    match reason {
        NotAssessedReason::MissingObservation => "missing-observation",
        NotAssessedReason::ShortObservationWindow => "short-observation-window",
        NotAssessedReason::InvalidQuantity => "invalid-quantity",
        NotAssessedReason::InvalidConfig => "invalid-config",
        NotAssessedReason::InvalidCost => "invalid-cost",
        NotAssessedReason::MissingSourceCost => "missing-source-cost",
        NotAssessedReason::MissingTargetCost => "missing-target-cost",
        NotAssessedReason::InvalidPriceQuote => "invalid-price-quote",
        NotAssessedReason::ArithmeticOverflow => "arithmetic-overflow",
    }
}

/// The explicit unpriced reason for a protection/retention exclusion.
fn exclusion_text(exclusion: super::Exclusion) -> &'static str {
    match exclusion {
        super::Exclusion::Protection => "excluded-protection",
        super::Exclusion::Retention => "excluded-retention",
    }
}

/// Bounded decimal encoding of the subject ID; negative IDs are rejected by
/// the caller's contract, so only non-negative values reach the projection
/// through `classify`-backed findings. A negative ID is still encoded safely
/// (it cannot overflow the bound) to keep the projection total.
fn subject_id_text(subject_id: i128) -> Result<String, Wec202ProjectionError> {
    let text = subject_id.to_string();
    if text.len() > MAX_SUBJECT_ID_DIGITS {
        return Err(Wec202ProjectionError::RowTooLong);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::super::{
        CheckId, Classification, Exclusion, InstanceEvidence, InstanceKind, NotAssessedReason,
        ObservationEvidence, Wec202Config,
    };
    use super::*;

    fn cfg() -> Wec202Config {
        Wec202Config::default()
    }

    fn obs(lookback: Option<i128>) -> ObservationEvidence {
        ObservationEvidence {
            lookback_days: lookback,
            required_min_days: 14,
        }
    }

    fn mem_inst(gib: i128, peak: Option<i128>, cost: i128, target: i128) -> InstanceEvidence {
        InstanceEvidence {
            kind: InstanceKind::MemoryOptimized,
            provisioned_memory_gib: gib,
            observed_peak_memory_gib: peak,
            accelerator_count: 0,
            observed_peak_accelerator_pct: None,
            observation: obs(Some(30)),
            monthly_cost_cents: Some(cost),
            target_monthly_cost_cents: Some(target),
            exclusion: None,
        }
    }

    fn priced_finding(subject_id: i128) -> Finding {
        let classification = super::super::classify(
            CheckId::OversizedMemory,
            mem_inst(256, Some(32), 50000, 25000),
            cfg(),
        );
        Finding::new(subject_id, CheckId::OversizedMemory, classification)
    }

    #[test]
    fn header_is_always_emitted() {
        let csv = encode_savings_csv_for_findings(&[]).expect("empty batch projects");
        assert_eq!(
            csv,
            "subject_id,check_id,priced,amount_cents,unpriced_reason\n"
        );
    }

    #[test]
    fn priced_row_carries_delta_and_check_id() {
        let csv =
            encode_savings_csv_for_findings(&[priced_finding(1)]).expect("priced finding projects");
        assert_eq!(
            csv,
            "subject_id,check_id,priced,amount_cents,unpriced_reason\n\
             1,wec202.oversized_memory,true,25000,\n"
        );
    }

    #[test]
    fn not_assessed_row_carries_explicit_reason_and_no_amount() {
        let inst = InstanceEvidence {
            observed_peak_memory_gib: None,
            ..mem_inst(256, Some(32), 50000, 25000)
        };
        let finding = Finding {
            subject_id: 7,
            check: CheckId::OversizedMemory,
            classification: super::super::classify(CheckId::OversizedMemory, inst, cfg()),
        };
        let csv = encode_savings_csv_for_findings(&[finding]).expect("projects");
        assert_eq!(
            csv,
            "subject_id,check_id,priced,amount_cents,unpriced_reason\n\
             7,wec202.oversized_memory,false,,missing-observation\n"
        );
    }

    #[test]
    fn exclusion_row_blocks_cleanup_guidance_with_reason() {
        let inst = InstanceEvidence {
            exclusion: Some(Exclusion::Protection),
            ..mem_inst(256, Some(32), 50000, 25000)
        };
        let finding = Finding {
            subject_id: 9,
            check: CheckId::OversizedMemory,
            classification: super::super::classify(CheckId::OversizedMemory, inst, cfg()),
        };
        let csv = encode_savings_csv_for_findings(&[finding]).expect("projects");
        assert_eq!(
            csv,
            "subject_id,check_id,priced,amount_cents,unpriced_reason\n\
             9,wec202.oversized_memory,false,,excluded-protection\n"
        );
    }

    #[test]
    fn accelerator_row_uses_its_own_id() {
        let inst = InstanceEvidence {
            kind: InstanceKind::AcceleratedComputing,
            provisioned_memory_gib: 96,
            observed_peak_memory_gib: None,
            accelerator_count: 4,
            observed_peak_accelerator_pct: Some(5),
            observation: obs(Some(30)),
            monthly_cost_cents: Some(60000),
            target_monthly_cost_cents: Some(40000),
            exclusion: None,
        };
        let finding = Finding {
            subject_id: 3,
            check: CheckId::UnderusedAccelerator,
            classification: super::super::classify(CheckId::UnderusedAccelerator, inst, cfg()),
        };
        let csv = encode_savings_csv_for_findings(&[finding]).expect("projects");
        assert_eq!(
            csv,
            "subject_id,check_id,priced,amount_cents,unpriced_reason\n\
             3,wec202.underused_accelerator,true,20000,\n"
        );
    }

    #[test]
    fn distinct_subjects_keep_their_own_check_ids_and_priced_rows() {
        let accelerator = Finding::new(
            2,
            CheckId::UnderusedAccelerator,
            Classification::Priced {
                monthly_savings: 20000,
            },
        );
        let csv =
            encode_savings_csv_for_findings(&[priced_finding(1), accelerator]).expect("projects");
        assert_eq!(
            csv,
            "subject_id,check_id,priced,amount_cents,unpriced_reason\n\\
             1,wec202.oversized_memory,true,25000,\n\\
             2,wec202.underused_accelerator,true,20000,\n"
        );
    }

    #[test]
    fn exact_duplicate_same_key_collapses_to_one_row() {
        let finding = priced_finding(1);
        let csv = encode_savings_csv_for_findings(&[finding, priced_finding(2), finding, finding])
            .expect("exact duplicates collapse");
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1], "1,wec202.oversized_memory,true,25000,");
        assert_eq!(lines[2], "2,wec202.oversized_memory,true,25000,");
    }

    #[test]
    fn conflicting_same_key_rejects_entire_batch() {
        let conflicting = Finding::new(
            1,
            CheckId::OversizedMemory,
            Classification::Priced {
                monthly_savings: 24000,
            },
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[priced_finding(1), conflicting]),
            Err(Wec202ProjectionError::ConflictingFinding)
        );
    }

    #[test]
    fn same_subject_with_different_checks_keeps_both_rows() {
        let accelerator = Finding::new(
            1,
            CheckId::UnderusedAccelerator,
            Classification::Priced {
                monthly_savings: 20000,
            },
        );
        let csv = encode_savings_csv_for_findings(&[priced_finding(1), accelerator])
            .expect("different check keys remain distinct");
        assert_eq!(csv.lines().count(), 3);
    }

    #[test]
    fn valid_then_invalid_row_rejected_not_partial() {
        // A classification carrying a non-positive delta can never be priced.
        let bad = Finding {
            subject_id: 4,
            check: CheckId::OversizedMemory,
            classification: Classification::Priced { monthly_savings: 0 },
        };
        assert_eq!(
            encode_savings_csv_for_findings(&[priced_finding(1), bad]),
            Err(Wec202ProjectionError::InvalidDelta)
        );
    }
}
