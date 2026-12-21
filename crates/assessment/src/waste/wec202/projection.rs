//! Savings-CSV projection for the wec202 EC2 waste checks.
//!
//! Pure, deterministic, table-driven; no I/O. The projection joins pricing
//! only on proven quantities: a [`Classification::Priced`] row carries the
//! computed monthly cost delta as its priced component, so no billing claim
//! is ever derived from the hygiene flag alone. Every unpriced outcome
//! (`NotAssessed`, `NotEligible`, `Excluded`, `BelowThreshold`) is emitted
//! with an explicit unpriced reason — unknown or partial evidence is never a
//! zero, a negative, or a proof of completion.

use super::{CheckId, Classification, NotAssessedReason, PriceBoundAssessment};

use crate::snapshot::s03::ResourceIdentity;

/// One per-subject finding handed to the projection by the consuming
/// boundary. Bound findings retain the complete canonical resource identity;
/// pure findings use their caller-supplied subject ID without a scope.
#[derive(Clone, PartialEq, Eq)]
pub struct Finding<'a> {
    identity: Option<ResourceIdentity<'a>>,
    bound_identity_digest: Option<[u8; 32]>,
    subject_id: String,
    check: CheckId,
    classification: Classification,
}

impl<'a> Finding<'a> {
    /// Construct an unbound pure-classifier result; projection rejects prices
    /// unless they came from a price-bound assessment.
    pub fn unbound(subject_id: i128, check: CheckId, classification: Classification) -> Self {
        Self {
            identity: None,
            bound_identity_digest: None,
            subject_id: subject_id.to_string(),
            check,
            classification,
        }
    }

    /// Construct a finding from a price-backed result bound to its resource identity.
    pub fn from_assessment(assessment: PriceBoundAssessment<'a>) -> Self {
        let identity = *assessment.identity();
        Self {
            identity: Some(identity),
            bound_identity_digest: Some(assessment.resource_identity_digest()),
            subject_id: identity.id().to_owned(),
            check: assessment.check(),
            classification: assessment.classification(),
        }
    }

    pub const fn check(&self) -> CheckId {
        self.check
    }

    pub const fn classification(&self) -> Classification {
        self.classification
    }

    pub fn subject_id(&self) -> &str {
        &self.subject_id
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

/// Maximum canonical resource-ID length accepted by the inventory identity.
pub const MAX_SUBJECT_ID_BYTES: usize = 4096;

/// Maximum CSV payload width, allowing CSV quotes to double the 4096-byte ID.
const MAX_ROW_BYTES: usize = 8704;

/// Why a row cannot be projected at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wec202ProjectionError {
    /// The encoded row would exceed the bounded output width.
    RowTooLong,
    /// The classification carries a negative delta, which cannot be priced.
    InvalidDelta,
    /// Pure, unbound classification cannot be projected as priced savings.
    UnboundPricedFinding,
    /// The same subject and check produced conflicting classifications.
    ConflictingFinding,
}

/// The bounded, table-driven CSV row for one finding.
///
/// Header retains the existing savings fields and appends canonical resource scope:
/// Bound findings retain local `subject_id` and append `account_id`, `region`,
/// and `resource_kind`; unbound findings leave those scope columns empty.
const HEADER: &str =
    "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind";

/// Encode the savings CSV for a batch of findings.
///
/// Deterministic pure transformation; no I/O. Exact duplicates for the same
/// scoped subject and check collapse to their first occurrence; conflicting
/// results for that key reject the whole batch before any row is encoded.
/// Distinct canonical identities or checks retain their own rows. The header
/// is always emitted first. Unknown or partial evidence yields an explicit
/// `unpriced_reason`, never an amount.
pub fn encode_savings_csv_for_findings(
    findings: &[Finding<'_>],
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
fn unique_findings(findings: &[Finding<'_>]) -> Result<Vec<&Finding<'_>>, Wec202ProjectionError> {
    let mut unique: Vec<&Finding<'_>> = Vec::new();
    for finding in findings {
        match unique.iter().find(|existing| {
            existing.identity == finding.identity
                && existing.subject_id == finding.subject_id
                && existing.check == finding.check
        }) {
            Some(existing) if *existing == finding => {}
            Some(_) => return Err(Wec202ProjectionError::ConflictingFinding),
            None => unique.push(finding),
        }
    }
    Ok(unique)
}

/// Encode one bounded CSV row for a single finding.
fn row_for(finding: &Finding<'_>) -> Result<String, Wec202ProjectionError> {
    let subject = csv_field(&subject_id_text(&finding.subject_id)?);
    let (account, region, kind) = match finding.identity {
        Some(identity) => (identity.account(), identity.region(), identity.kind()),
        None => ("", "", ""),
    };
    let (priced, amount, unpriced) = match finding.classification {
        Classification::Priced { monthly_savings } => {
            if monthly_savings <= 0 {
                return Err(Wec202ProjectionError::InvalidDelta);
            }
            if finding.identity.as_ref().is_none_or(|identity| {
                identity.kind() != "aws::ec2::instance"
                    || identity.id() != finding.subject_id
                    || Some(super::resource_identity_digest(identity))
                        != finding.bound_identity_digest
            }) {
                return Err(Wec202ProjectionError::UnboundPricedFinding);
            }
            // Bounds are already enforced by subject_id_text and the classifier.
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
    let row = format!(
        "{},{},{},{},{},{},{},{}",
        subject,
        finding.check.as_str(),
        priced,
        amount,
        unpriced,
        csv_field(account),
        csv_field(region),
        csv_field(kind)
    );
    if row.len() > MAX_ROW_BYTES {
        return Err(Wec202ProjectionError::RowTooLong);
    }
    Ok(row)
}

fn csv_field(value: &str) -> String {
    if value
        .bytes()
        .any(|byte| matches!(byte, b',' | b'"' | b'\r' | b'\n'))
    {
        let mut field = String::with_capacity(value.len() + 2);
        field.push('"');
        for character in value.chars() {
            if character == '"' {
                field.push('"');
            }
            field.push(character);
        }
        field.push('"');
        field
    } else {
        value.to_owned()
    }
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
        NotAssessedReason::InvalidRemediationTarget => "invalid-remediation-target",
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

/// Bounded encoding of the subject ID. Inventory identities admit at most
/// 4096 bytes; unbound pure findings remain bounded by that same limit.
fn subject_id_text(subject_id: &str) -> Result<String, Wec202ProjectionError> {
    if subject_id.len() > MAX_SUBJECT_ID_BYTES {
        return Err(Wec202ProjectionError::RowTooLong);
    }
    Ok(subject_id.to_owned())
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
            #[cfg(not(inventory_verus))]
            resource_identity_digest: None,
            instance_type_digest: None,
            exclusion: None,
        }
    }

    fn pure_projection_finding(subject_id: i128) -> Finding {
        Finding::unbound(
            subject_id,
            CheckId::OversizedMemory,
            Classification::NotEligible,
        )
    }

    #[test]
    fn header_is_always_emitted() {
        assert_eq!(
            encode_savings_csv_for_findings(&[]),
            Ok("subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n".to_owned())
        );
    }

    #[test]
    fn not_assessed_row_carries_explicit_reason_and_no_amount() {
        let inst = InstanceEvidence {
            observed_peak_memory_gib: None,
            ..mem_inst(256, Some(32), 50000, 25000)
        };
        let finding = Finding::unbound(
            7,
            CheckId::OversizedMemory,
            super::super::classify(CheckId::OversizedMemory, inst, cfg()),
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[finding]),
            Ok(concat!(
                "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
                "7,wec202.oversized_memory,false,,missing-observation,,,\n"
            ).to_owned())
        );
    }

    #[test]
    fn exclusion_row_blocks_cleanup_guidance_with_reason() {
        let inst = InstanceEvidence {
            exclusion: Some(Exclusion::Protection),
            ..mem_inst(256, Some(32), 50000, 25000)
        };
        let finding = Finding::unbound(
            9,
            CheckId::OversizedMemory,
            super::super::classify(CheckId::OversizedMemory, inst, cfg()),
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[finding]),
            Ok(concat!(
                "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
                "9,wec202.oversized_memory,false,,excluded-protection,,,\n"
            ).to_owned())
        );
    }

    #[cfg(not(inventory_verus))]
    #[test]
    fn price_bound_assessment_projects_priced_amount_for_its_identity() -> Result<(), String> {
        let identity =
            ResourceIdentity::new("123456789012", "us-east-1", "aws::ec2::instance", "101")
                .map_err(|error| error.to_string())?;
        let resource_identity_digest = super::super::resource_identity_digest(&identity);
        let assessment = PriceBoundAssessment {
            identity,
            resource_identity_digest,
            check: CheckId::OversizedMemory,
            classification: Classification::Priced {
                monthly_savings: 25_000,
            },
        };
        let actual = encode_savings_csv_for_findings(&[Finding::from_assessment(assessment)])
            .map_err(|error| format!("{error:?}"))?;
        let expected = "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n\
             101,wec202.oversized_memory,true,25000,,123456789012,us-east-1,aws::ec2::instance\n";
        if actual != expected {
            return Err(format!("unexpected projection: {actual:?}"));
        }
        Ok(())
    }

    #[cfg(not(inventory_verus))]
    #[test]
    fn priced_finding_rejects_subject_relabeling() -> Result<(), String> {
        let identity =
            ResourceIdentity::new("123456789012", "us-east-1", "aws::ec2::instance", "101")
                .map_err(|error| error.to_string())?;
        let digest = super::super::resource_identity_digest(&identity);
        let finding = Finding {
            identity: Some(identity),
            bound_identity_digest: Some(digest),
            subject_id: "202".to_owned(),
            check: CheckId::OversizedMemory,
            classification: Classification::Priced {
                monthly_savings: 25_000,
            },
        };
        if encode_savings_csv_for_findings(&[finding])
            != Err(Wec202ProjectionError::UnboundPricedFinding)
        {
            return Err("relabelled priced finding was accepted".to_owned());
        }
        Ok(())
    }

    #[test]
    fn unbound_priced_classification_is_rejected() {
        let finding = Finding::unbound(
            3,
            CheckId::UnderusedAccelerator,
            Classification::Priced {
                monthly_savings: 20_000,
            },
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[finding]),
            Err(Wec202ProjectionError::UnboundPricedFinding)
        );
    }

    #[test]
    fn distinct_subjects_keep_their_own_check_ids_and_unpriced_rows() {
        let accelerator = Finding::unbound(
            2,
            CheckId::UnderusedAccelerator,
            Classification::NotEligible,
        );
        let csv = encode_savings_csv_for_findings(&[pure_projection_finding(1), accelerator]);
        assert_eq!(
            csv,
            Ok(concat!(
                "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
                "1,wec202.oversized_memory,false,,not-eligible,,,\n",
                "2,wec202.underused_accelerator,false,,not-eligible,,,\n"
            ).to_owned())
        );
    }

    #[test]
    fn exact_duplicate_same_key_collapses_to_one_row() {
        let finding = pure_projection_finding(1);
        assert_eq!(
            encode_savings_csv_for_findings(&[
                finding,
                pure_projection_finding(2),
                finding,
                finding,
            ]),
            Ok(concat!(
                "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
                "1,wec202.oversized_memory,false,,not-eligible,,,\n",
                "2,wec202.oversized_memory,false,,not-eligible,,,\n"
            ).to_owned())
        );
    }

    #[test]
    fn conflicting_same_key_rejects_entire_batch() {
        let conflicting = Finding::unbound(
            1,
            CheckId::OversizedMemory,
            Classification::BelowThreshold { delta: 900 },
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[pure_projection_finding(1), conflicting]),
            Err(Wec202ProjectionError::ConflictingFinding)
        );
    }

    #[test]
    fn same_subject_with_different_checks_keeps_both_rows() {
        let accelerator = Finding::unbound(
            1,
            CheckId::UnderusedAccelerator,
            Classification::NotEligible,
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[pure_projection_finding(1), accelerator]),
            Ok(concat!(
                "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
                "1,wec202.oversized_memory,false,,not-eligible,,,\n",
                "1,wec202.underused_accelerator,false,,not-eligible,,,\n"
            ).to_owned())
        );
    }

    #[cfg(not(inventory_verus))]
    #[test]
    fn distinct_scoped_identities_keep_rows_and_same_scope_conflicts_in_both_orders()
    -> Result<(), String> {
        let first_identity =
            ResourceIdentity::new("123456789012", "us-east-1", "aws::ec2::instance", "101")
                .map_err(|error| error.to_string())?;
        let second_identity =
            ResourceIdentity::new("210987654321", "us-east-1", "aws::ec2::instance", "101")
                .map_err(|error| error.to_string())?;
        let third_identity =
            ResourceIdentity::new("123456789012", "us-west-2", "aws::ec2::instance", "101")
                .map_err(|error| error.to_string())?;
        let priced = |identity| {
            let digest = super::super::resource_identity_digest(&identity);
            Finding::from_assessment(PriceBoundAssessment {
                identity,
                resource_identity_digest: digest,
                check: CheckId::OversizedMemory,
                classification: Classification::Priced {
                    monthly_savings: 25_000,
                },
            })
        };
        let first = priced(first_identity);
        let second = priced(second_identity);
        let expected = concat!(
            "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
            "101,wec202.oversized_memory,true,25000,,123456789012,us-east-1,aws::ec2::instance\n",
            "101,wec202.oversized_memory,true,25000,,210987654321,us-east-1,aws::ec2::instance\n"
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[first, second]),
            Ok(expected.to_owned())
        );
        let reverse_expected = concat!(
            "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
            "101,wec202.oversized_memory,true,25000,,210987654321,us-east-1,aws::ec2::instance\n",
            "101,wec202.oversized_memory,true,25000,,123456789012,us-east-1,aws::ec2::instance\n"
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[second, first]),
            Ok(reverse_expected.to_owned())
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[first, first]),
            Ok(concat!(
                "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n",
                "101,wec202.oversized_memory,true,25000,,123456789012,us-east-1,aws::ec2::instance\n"
            ).to_owned())
        );
        let third = priced(third_identity);
        let third_csv = encode_savings_csv_for_findings(&[first, third]).unwrap();
        assert!(third_csv.contains(
            "101,wec202.oversized_memory,true,25000,,123456789012,us-west-2,aws::ec2::instance\n"
        ));
        let adverse = Finding::from_assessment(PriceBoundAssessment {
            identity: first_identity,
            resource_identity_digest: super::super::resource_identity_digest(&first_identity),
            check: CheckId::OversizedMemory,
            classification: Classification::Excluded(Exclusion::Protection),
        });
        assert_eq!(
            encode_savings_csv_for_findings(&[first, adverse]),
            Err(Wec202ProjectionError::ConflictingFinding)
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[adverse, first]),
            Err(Wec202ProjectionError::ConflictingFinding)
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[first, first]),
            encode_savings_csv_for_findings(&[first])
        );
        assert_eq!(
            encode_savings_csv_for_findings(&[adverse, adverse]),
            encode_savings_csv_for_findings(&[adverse])
        );
        assert!(encode_savings_csv_for_findings(&[adverse]).is_ok());
        assert!(encode_savings_csv_for_findings(&[first]).is_ok());
        Ok(())
    }

    #[test]
    fn valid_then_invalid_row_rejected_not_partial() {
        // A classification carrying a non-positive delta can never be priced.
        let bad = Finding {
            identity: None,
            bound_identity_digest: None,
            subject_id: "4".to_owned(),
            check: CheckId::OversizedMemory,
            classification: Classification::Priced { monthly_savings: 0 },
        };
        assert_eq!(
            encode_savings_csv_for_findings(&[pure_projection_finding(1), bad]),
            Err(Wec202ProjectionError::InvalidDelta)
        );
    }
}
