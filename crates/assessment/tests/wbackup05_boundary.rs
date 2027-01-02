#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]
#![cfg(not(inventory_verus))]

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p02::{PriceIndex, ingest_offer_file};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wbackup05::{
    AbsenceProofStatus, BackupConsumerError, BackupEvidence, BackupKind, BackupStorageClass,
    CheckId, Classification, ClusterInventoryStatus, ClusterOwnershipStatus, EvidenceUnavailable,
    ObservationInterval, ObservationStatus, ProtectionStatus, RecommendationError, RetentionStatus,
    ScopedMonthlyRate, UnpricedReason, VaultLockStatus, assess, assess_current_batch,
    priced_recommendation,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use serde_json::json;
const BACKUP_SKU: &str = "BACKUP-WARM-STORAGE";
const BACKUP_DIMENSION: &str = "BACKUP-WARM-STORAGE.TERM.MONTH";
fn vault_evidence_scope(resource: &ResourceKey) -> String {
    format!(
        "aws/{}/{}",
        resource.account.as_str(),
        resource.region.as_str()
    )
}

fn vault_evidence_source(resource: &ResourceKey) -> Vec<u8> {
    vault_evidence_scope(resource).into_bytes()
}
const THRESHOLD: i128 = 100;
const LOOKBACK: i128 = 30;
const PERIOD: u64 = 1;

fn key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::RDS::DBClusterSnapshot")?,
        id: ResourceId::parse("22")?,
    })
}

fn key_with_id(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    let mut key = key()?;
    key.id = ResourceId::parse(id)?;
    Ok(key)
}

fn backup_recovery_point_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Backup::RecoveryPoint")?,
        id: ResourceId::parse("vault-7")?,
    })
}

fn scoped_backup_key(account: &str, region: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::RDS::DBClusterSnapshot")?,
        id: ResourceId::parse("22")?,
    })
}

fn scoped_cluster_refs(key: &ResourceKey) -> (String, String) {
    let prefix = format!(
        "backup-source://{}/{}/{}/{}",
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str()
    );
    (
        format!("{prefix}/cluster-inventory"),
        format!("{prefix}/cluster-absence"),
    )
}

fn report_finding(subject: &[u8], rule: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let id = subject
        .strip_prefix(b"backup://rp/")
        .ok_or("invalid Backup fixture subject")?;
    let resource = key_with_id(std::str::from_utf8(id)?)?;
    let scope = format!(
        "aws/{}/{}",
        resource.account.as_str(),
        resource.region.as_str()
    );
    report_finding_from(subject, rule, scope.as_bytes())
}

fn report_finding_from(
    subject: &[u8],
    rule: &[u8],
    evidence_source: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    let id = subject
        .strip_prefix(b"backup://rp/")
        .ok_or("invalid Backup fixture subject")?;
    let mut resource = key_with_id(std::str::from_utf8(id)?)?;
    if rule == b"backup.vault_lock_cleanup_excluded" {
        resource.kind = Kind::parse("AWS::Backup::RecoveryPoint")?;
        let source = vault_evidence_source(&resource);
        return report_finding_for_resource(rule, &source, &resource);
    }
    report_finding_for_resource(rule, evidence_source, &resource)
}

fn report_finding_for_resource(
    rule: &[u8],
    evidence_source: &[u8],
    resource: &ResourceKey,
) -> Result<Finding, Box<dyn Error>> {
    let account_scope = format!("aws/{}", resource.account.as_str());
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, account_scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1_735_689_600_000,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
    })?;
    let subject = resource.id.as_str().as_bytes();
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: rule,
            rule_version: b"1",
            subject_key: &subject,
            evidence_source,
            evidence_reference: EvidenceReference::from_bytes([21; 32]),
            period: PERIOD,
            envelope,
        },
    )?)
}

fn view_for_scoped_findings<'a>(
    findings: &'a [Finding],
    keys: &'a [ResourceKey],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage: Vec<_> = findings
        .iter()
        .zip(keys)
        .map(|(finding, key)| {
            ResourceCoverageEvidence::new(
                key,
                Eligibility::Eligible,
                true,
                finding.evidence_source(),
            )
        })
        .collect();
    let finding_refs: Vec<_> = findings.iter().collect();
    let source_links: Vec<_> = findings
        .iter()
        .zip(keys)
        .map(|(finding, key)| (key, finding.evidence_source()))
        .collect();
    let bindings: Vec<_> = findings
        .iter()
        .zip(keys)
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wbackup05",
            status: SectionStatus::Partial,
            findings: &finding_refs,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(keys.len())?,
                observed: u32::try_from(keys.len())?,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        finding.evidence_source(),
    )];
    let bindings = [FindingResourceBinding::new(finding, key)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wbackup05",
            status: SectionStatus::Partial,
            findings: &[finding],
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(key, finding.evidence_source())],
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = if cost_consent {
        RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent()
    } else {
        RedactionPolicy::new(&accounts, &resources, &contacts)
    };
    Ok(share_view(view, &policy)?)
}

fn backup_price_index(amount: &str) -> Result<PriceIndex, Box<dyn Error>> {
    backup_price_index_with_tiers(amount, None)
}

fn backup_price_index_with_tiers(
    amount: &str,
    additional_tier: Option<(&str, &str)>,
) -> Result<PriceIndex, Box<dyn Error>> {
    let mut terms = serde_json::Map::new();
    let mut add_tier = |term: &str, begin: &str, end: &str, price: &str| {
        let code = format!("{BACKUP_SKU}.{term}.MONTH");
        terms.insert(
            format!("{BACKUP_SKU}.{term}"),
            json!({
                "sku": BACKUP_SKU,
                "offerTermCode": term,
                "effectiveDate": "2026-01-01T00:00:00Z",
                "termAttributes": {},
                "priceDimensions": {(code.as_str()): {
                    "rateCode": code,
                    "description": "AWS Backup warm storage",
                    "unit": "GB-Mo",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": price}
                }}
            }),
        );
    };
    add_tier(
        "TERM",
        "0",
        additional_tier.map_or("Inf", |(begin, _)| begin),
        amount,
    );
    if let Some((begin, price)) = additional_tier {
        add_tier("TERM2", begin, "Inf", price);
    }
    let source = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-19T23:59:59Z",
        "products": {(BACKUP_SKU): {
            "sku": BACKUP_SKU,
            "attributes": {
                "regionCode": "us-east-1",
                "servicecode": "AWSBackup",
                "operation": "Storage",
                "storagetype": "Warm"
            }
        }},
        "terms": {"OnDemand": {(BACKUP_SKU): terms}}
    }))?;
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1")?,
        &source,
    )?)
}

fn monthly_price_lookup() -> inventory_assessment::waste::wbackup05::BackupPriceLookup<'static> {
    inventory_assessment::waste::wbackup05::BackupPriceLookup {
        sku: BACKUP_SKU,
        dimension_code: BACKUP_DIMENSION,
    }
}
const SYNTHETIC_RATE: ScopedMonthlyRate<'static> = ScopedMonthlyRate {
    scaled_usd_per_gigabyte_month: 2_500_000_000,
    unit: inventory_assessment::waste::wbackup05::PriceUnit::GigabyteMonth,
    fractional_digits: 2,
    currency: "USD",
    dependency_scope: "aws/123456789012/us-east-1",
    effective_from_ms: 0,
    effective_through_ms: i64::MAX,
    source: "test-only:synthetic-projection-fixture",
};

fn priced_orphan() -> BackupEvidence<'static> {
    BackupEvidence {
        recovery_point_id: Some("22"),
        dependency_scope: Some("aws/123456789012/us-east-1"),
        snapshot_age_days: Some(91),
        measured_monthly_charge_minor: Some(13_422),
        measured_monthly_charge_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/22/measured-monthly-charge",
        ),
        binding_quote_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/22/binding-quote",
        ),
        cluster_inventory_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/22/cluster-inventory",
        ),
        cluster_absence_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/22/cluster-absence",
        ),
        cluster_inventory_status: ClusterInventoryStatus::Complete,
        vault_lock_mode: Some("governance"),
        vault_lock_mode_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/22/vault-lock-mode",
        ),
        retention_expires_at_ms: Some(0),
        retention_expires_at_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/22/retention-expires-at",
        ),
        kind: Some(BackupKind::ClusterSnapshot),
        observation_interval: Some(ObservationInterval {
            started_at_ms: 0,
            observed_at_ms: 45 * 86_400_000,
        }),
        observation_status: ObservationStatus::Complete,
        stored_gib: Some(500),
        storage_class: Some(BackupStorageClass::Warm),
        rate: Some(SYNTHETIC_RATE),
        vault_lock_status: VaultLockStatus::Disabled,
        cluster_absence_proof_status: AbsenceProofStatus::Trusted,
        cluster_ownership_status: ClusterOwnershipStatus::Absent,
        protection_status: ProtectionStatus::None,
        retention_status: RetentionStatus::None,
    }
}

fn monthly_recommendation<'a>(
    finding_view: inventory_assessment::evidence::view::FindingView<'a>,
    currency: &'a str,
    amount_out: &'a mut String,
) -> Result<
    Option<inventory_assessment::report::csv::savings::SavingsRecommendationInput<'a>>,
    Box<dyn Error>,
> {
    Ok(priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        priced_orphan(),
        THRESHOLD,
        LOOKBACK,
        finding_view,
        currency,
        BillingPeriod::Monthly,
        amount_out,
    )?)
}

#[test]
fn public_batch_recovers_after_rejected_evidence_without_inventing_price_or_savings()
-> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let evidence = BackupEvidence {
        observation_interval: Some(ObservationInterval {
            started_at_ms: 1_767_225_600_000,
            observed_at_ms: 1_772_323_200_000,
        }),
        measured_monthly_charge_minor: None,
        measured_monthly_charge_ref: None,
        binding_quote_ref: None,
        rate: None,
        ..priced_orphan()
    };
    let price_index = backup_price_index("0.25")?;
    let lookup = monthly_price_lookup();
    let progressive_index = backup_price_index_with_tiers("0.05", Some(("100", "0.03")))?;
    let progressive_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        evidence,
        Some((&progressive_index, lookup)),
        THRESHOLD,
        LOOKBACK,
    )];
    let progressive_result = assess_current_batch(&view, &safe, &progressive_rows)?;
    assert_eq!(
        progressive_result.assessments[0].findings[1].outcome,
        Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge)
    );
    assert_eq!(progressive_result.savings_csv, SAVINGS_CSV_HEADER);

    let accepted_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        evidence,
        Some((&price_index, lookup)),
        THRESHOLD,
        LOOKBACK,
    )];
    let accepted = assess_current_batch(&view, &safe, &accepted_rows)?;
    assert_eq!(accepted.assessments.len(), 1);
    assert_eq!(
        accepted.assessments[0].findings[1].outcome,
        Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge)
    );
    let accepted_findings = &accepted
        .assessments
        .first()
        .ok_or("accepted batch has no assessment")?
        .findings;
    let accepted_orphan = accepted_findings
        .get(1)
        .ok_or("accepted assessment has no orphan finding")?;
    let accepted_vault = accepted_findings
        .first()
        .ok_or("accepted assessment has no vault finding")?;
    assert_eq!(accepted_orphan.recovery_point_id.as_deref(), Some("22"));
    assert_eq!(
        accepted.assessments[0]
            .resource
            .as_ref()
            .map(|resource| resource.id.as_str()),
        Some("22")
    );

    assert_eq!(
        accepted_orphan.dependency_scope.as_deref(),
        Some("aws/123456789012/us-east-1")
    );
    assert_eq!(
        accepted_orphan.outcome,
        Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge)
    );
    assert_eq!(accepted_vault.outcome, Classification::NotMatched);
    assert_eq!(
        accepted_orphan.unpriced_reason,
        Some("orphan snapshot has no measured charge")
    );
    assert_eq!(accepted.savings_csv, SAVINGS_CSV_HEADER);

    let short_lookback_evidence = BackupEvidence {
        observation_interval: Some(ObservationInterval {
            started_at_ms: 0,
            observed_at_ms: 86_400_000,
        }),
        ..evidence
    };
    let short_lookback_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        short_lookback_evidence,
        Some((&price_index, lookup)),
        THRESHOLD,
        1,
    )];
    assert!(matches!(
        assess_current_batch(&view, &safe, &short_lookback_rows),
        Err(BackupConsumerError::FindingBinding)
    ));

    let short_policy_with_complete_interval = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        evidence,
        Some((&price_index, lookup)),
        THRESHOLD,
        1,
    )];
    assert!(matches!(
        assess_current_batch(&view, &safe, &short_policy_with_complete_interval),
        Err(BackupConsumerError::FindingBinding)
    ));
    let one_day_override_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        evidence,
        Some((&price_index, lookup)),
        THRESHOLD,
        1,
    )];
    assert!(matches!(
        assess_current_batch(&view, &safe, &one_day_override_rows),
        Err(BackupConsumerError::FindingBinding)
    ));

    let rejected_evidence = BackupEvidence {
        observation_interval: None,
        ..evidence
    };
    let rejected_after_valid = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        rejected_evidence,
        Some((&price_index, lookup)),
        THRESHOLD,
        LOOKBACK,
    )];
    let rejected_after_valid_result = assess_current_batch(&view, &safe, &rejected_after_valid)?;
    assert_eq!(
        rejected_after_valid_result.assessments[0].findings[1].outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
    );
    assert_eq!(
        rejected_after_valid_result.assessments[0].findings[1].recovery_point_id,
        None
    );
    assert!(
        rejected_after_valid_result.assessments[0].findings[1]
            .unpriced_reason
            .is_some()
    );
    assert_eq!(rejected_after_valid_result.savings_csv, SAVINGS_CSV_HEADER);

    let recovered_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        evidence,
        Some((&price_index, lookup)),
        THRESHOLD,
        LOOKBACK,
    )];
    let recovered = assess_current_batch(&view, &safe, &recovered_rows)?;
    assert_eq!(recovered.assessments.len(), 1);
    assert_eq!(
        recovered.assessments[0].findings[1].outcome,
        Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge)
    );
    assert_eq!(
        recovered.assessments[0].findings[1]
            .recovery_point_id
            .as_deref(),
        Some("22")
    );
    assert_eq!(
        recovered.assessments[0].findings[1].unpriced_reason,
        Some("orphan snapshot has no measured charge")
    );
    assert_eq!(recovered.savings_csv, SAVINGS_CSV_HEADER);

    let missing_scope = BackupEvidence {
        dependency_scope: None,
        ..evidence
    };
    let missing_scope_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        missing_scope,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    let missing_scope_result = assess_current_batch(&view, &safe, &missing_scope_rows)?;
    assert_eq!(
        missing_scope_result.assessments[0].findings[1].outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
    );
    assert_eq!(
        missing_scope_result.assessments[0].findings[1].recovery_point_id,
        None
    );
    assert!(
        missing_scope_result.assessments[0].findings[1]
            .unpriced_reason
            .is_some()
    );
    assert_eq!(missing_scope_result.savings_csv, SAVINGS_CSV_HEADER);

    let active = BackupEvidence {
        cluster_ownership_status: ClusterOwnershipStatus::Active,
        ..evidence
    };
    let active_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        active,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    let active_result = assess_current_batch(&view, &safe, &active_rows)?;
    assert_eq!(
        active_result.assessments[0].findings[1].outcome,
        Classification::NotMatched
    );
    assert_eq!(active_result.savings_csv, SAVINGS_CSV_HEADER);

    let duplicate_rows = [accepted_rows[0], accepted_rows[0]];
    assert!(matches!(
        assess_current_batch(&view, &safe, &duplicate_rows),
        Err(BackupConsumerError::DuplicateBinding)
    ));
    Ok(())
}

#[test]
fn public_batch_rejects_findings_from_mixed_account_region_scopes() -> Result<(), Box<dyn Error>> {
    let keys = [
        scoped_backup_key("111111111111", "us-east-1")?,
        scoped_backup_key("222222222222", "us-west-2")?,
    ];
    let first_scope = format!(
        "aws/{}/{}",
        keys[0].account.as_str(),
        keys[0].region.as_str()
    );
    let second_scope = format!(
        "aws/{}/{}",
        keys[1].account.as_str(),
        keys[1].region.as_str()
    );
    let findings = [
        report_finding_for_resource(
            b"backup.orphaned_cluster_snapshot",
            first_scope.as_bytes(),
            &keys[0],
        )?,
        report_finding_for_resource(
            b"backup.orphaned_cluster_snapshot",
            second_scope.as_bytes(),
            &keys[1],
        )?,
    ];
    assert!(view_for_scoped_findings(&findings[..1], &keys[1..]).is_err());
    let view = view_for_scoped_findings(&findings, &keys)?;
    let safe = safe_report(&view, true)?;
    let finding_for = |key: &ResourceKey| {
        view.findings()
            .find(|finding| finding.resource() == key)
            .ok_or("scoped report finding missing")
    };
    let first = finding_for(&keys[0])?;
    let second = finding_for(&keys[1])?;
    let (first_inventory, first_absence) = scoped_cluster_refs(&keys[0]);
    let (second_inventory, second_absence) = scoped_cluster_refs(&keys[1]);
    let first_evidence = BackupEvidence {
        recovery_point_id: Some(keys[0].id.as_str()),
        dependency_scope: Some(first_scope.as_str()),
        measured_monthly_charge_minor: None,
        measured_monthly_charge_ref: None,
        binding_quote_ref: None,
        cluster_inventory_ref: Some(first_inventory.as_str()),
        cluster_absence_ref: Some(first_absence.as_str()),
        ..priced_orphan()
    };
    let second_evidence = BackupEvidence {
        recovery_point_id: Some(keys[1].id.as_str()),
        dependency_scope: Some(second_scope.as_str()),
        measured_monthly_charge_minor: None,
        measured_monthly_charge_ref: None,
        binding_quote_ref: None,
        cluster_inventory_ref: Some(second_inventory.as_str()),
        cluster_absence_ref: Some(second_absence.as_str()),
        ..priced_orphan()
    };
    let evidence = first_evidence;
    let first_row = (
        CheckId::OrphanedClusterSnapshot,
        first,
        evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    let second_row = (
        CheckId::OrphanedClusterSnapshot,
        second,
        second_evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    );

    for row in [first_row, second_row] {
        let result = assess_current_batch(&view, &safe, &[row])?;
        assert_eq!(result.assessments.len(), 1);
        let orphan = &result.assessments[0].findings[1];
        assert_eq!(orphan.recovery_point_id.as_deref(), Some("22"));
        assert_eq!(
            orphan.outcome,
            Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge)
        );
        assert!(orphan.unpriced_reason.is_some());
        assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    }
    for rows in [[first_row, second_row], [second_row, first_row]] {
        assert!(matches!(
            assess_current_batch(&view, &safe, &rows),
            Err(BackupConsumerError::MixedScope)
        ));
    }

    let first_replay = assess_current_batch(&view, &safe, &[first_row])?;
    let repeated_replay = assess_current_batch(&view, &safe, &[first_row])?;
    assert_eq!(first_replay.assessments, repeated_replay.assessments);
    assert_eq!(first_replay.savings_csv, repeated_replay.savings_csv);
    assert!(matches!(
        assess_current_batch(&view, &safe, &[first_row, first_row]),
        Err(BackupConsumerError::DuplicateBinding)
    ));
    let active = BackupEvidence {
        cluster_ownership_status: ClusterOwnershipStatus::Active,
        ..evidence
    };
    let conflicting_row = (
        CheckId::OrphanedClusterSnapshot,
        first,
        active,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    for rows in [[first_row, conflicting_row], [conflicting_row, first_row]] {
        assert!(matches!(
            assess_current_batch(&view, &safe, &rows),
            Err(BackupConsumerError::DuplicateBinding)
        ));
    }

    let adverse = BackupEvidence {
        observation_interval: None,
        ..evidence
    };
    let adverse_row = (
        CheckId::OrphanedClusterSnapshot,
        first,
        adverse,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    let rejected = assess_current_batch(&view, &safe, &[adverse_row])?;
    assert_eq!(
        rejected.assessments[0].findings[1].outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
    );
    assert_eq!(rejected.assessments[0].findings[1].recovery_point_id, None);
    assert!(
        rejected.assessments[0].findings[1]
            .unpriced_reason
            .is_some()
    );
    assert_eq!(rejected.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = assess_current_batch(&view, &safe, &[first_row])?;
    assert_eq!(
        recovered.assessments[0].findings[1].outcome,
        Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge)
    );
    assert_eq!(
        recovered.assessments[0].findings[1]
            .recovery_point_id
            .as_deref(),
        Some("22")
    );
    assert_eq!(recovered.savings_csv, SAVINGS_CSV_HEADER);

    let mut vault_keys = keys.clone();
    for vault_key in &mut vault_keys {
        vault_key.kind = Kind::parse("AWS::Backup::RecoveryPoint")?;
    }
    let vault_findings = [
        report_finding_for_resource(
            b"backup.vault_lock_cleanup_excluded",
            &vault_evidence_source(&vault_keys[0]),
            &vault_keys[0],
        )?,
        report_finding_for_resource(
            b"backup.vault_lock_cleanup_excluded",
            &vault_evidence_source(&vault_keys[1]),
            &vault_keys[1],
        )?,
    ];
    let vault_view = view_for_scoped_findings(&vault_findings, &vault_keys)?;
    let vault_safe = safe_report(&vault_view, true)?;
    let vault_finding_for = |key: &ResourceKey| {
        vault_view
            .findings()
            .find(|finding| finding.resource() == key)
            .ok_or("scoped vault finding missing")
    };
    let vault_first = vault_finding_for(&vault_keys[0])?;
    let vault_second = vault_finding_for(&vault_keys[1])?;
    let first_scope = vault_evidence_scope(&vault_keys[0]);
    let first_mode_ref = format!(
        "backup-source://{}/{}/{}/{}/vault-lock-mode",
        vault_keys[0].account.as_str(),
        vault_keys[0].region.as_str(),
        vault_keys[0].kind.as_str(),
        vault_keys[0].id.as_str()
    );
    let first_retention_ref = format!(
        "backup-source://{}/{}/{}/{}/retention-expires-at",
        vault_keys[0].account.as_str(),
        vault_keys[0].region.as_str(),
        vault_keys[0].kind.as_str(),
        vault_keys[0].id.as_str()
    );
    let second_scope = vault_evidence_scope(&vault_keys[1]);
    let second_mode_ref = format!(
        "backup-source://{}/{}/{}/{}/vault-lock-mode",
        vault_keys[1].account.as_str(),
        vault_keys[1].region.as_str(),
        vault_keys[1].kind.as_str(),
        vault_keys[1].id.as_str()
    );
    let second_retention_ref = format!(
        "backup-source://{}/{}/{}/{}/retention-expires-at",
        vault_keys[1].account.as_str(),
        vault_keys[1].region.as_str(),
        vault_keys[1].kind.as_str(),
        vault_keys[1].id.as_str()
    );
    let vault_evidence_first = BackupEvidence {
        dependency_scope: Some(first_scope.as_str()),
        recovery_point_id: Some(vault_keys[0].id.as_str()),
        vault_lock_mode_ref: Some(first_mode_ref.as_str()),
        retention_expires_at_ref: Some(first_retention_ref.as_str()),
        kind: Some(BackupKind::RecoveryPoint),
        vault_lock_status: VaultLockStatus::Enabled,
        ..evidence
    };
    let vault_evidence_second = BackupEvidence {
        dependency_scope: Some(second_scope.as_str()),
        recovery_point_id: Some(vault_keys[1].id.as_str()),
        vault_lock_mode_ref: Some(second_mode_ref.as_str()),
        retention_expires_at_ref: Some(second_retention_ref.as_str()),
        kind: Some(BackupKind::RecoveryPoint),
        vault_lock_status: VaultLockStatus::Enabled,
        ..evidence
    };
    let mismatched_scope_row = (
        CheckId::VaultLockExcludedCleanup,
        vault_second,
        vault_evidence_first,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    assert!(matches!(
        assess_current_batch(&vault_view, &vault_safe, &[mismatched_scope_row]),
        Err(BackupConsumerError::FindingBinding)
    ));
    let other_resource_mode = format!(
        "backup-source://{}/{}/{}/{}/vault-lock-mode",
        vault_keys[1].account.as_str(),
        vault_keys[1].region.as_str(),
        vault_keys[1].kind.as_str(),
        vault_keys[1].id.as_str()
    );
    let wrong_mode_binding = BackupEvidence {
        vault_lock_mode_ref: Some(other_resource_mode.as_str()),
        ..vault_evidence_first
    };
    assert!(matches!(
        assess_current_batch(
            &vault_view,
            &vault_safe,
            &[(
                CheckId::VaultLockExcludedCleanup,
                vault_first,
                wrong_mode_binding,
                None,
                THRESHOLD,
                LOOKBACK
            )]
        ),
        Err(BackupConsumerError::FindingBinding)
    ));
    let vault_first_row = (
        CheckId::VaultLockExcludedCleanup,
        vault_first,
        vault_evidence_first,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    let vault_second_row = (
        CheckId::VaultLockExcludedCleanup,
        vault_second,
        vault_evidence_second,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    for rows in [
        [vault_first_row, vault_second_row],
        [vault_second_row, vault_first_row],
    ] {
        let result = assess_current_batch(&vault_view, &vault_safe, &rows)?;
        assert_eq!(result.assessments.len(), 2);
        assert_eq!(
            result.assessments[0].resource.as_ref(),
            Some(rows[0].1.resource())
        );
        assert_eq!(
            result.assessments[1].resource.as_ref(),
            Some(rows[1].1.resource())
        );
        for assessment in &result.assessments {
            let vault = &assessment.findings[0];
            assert_eq!(vault.recovery_point_id.as_deref(), Some("22"));
            assert_eq!(vault.outcome, Classification::Excluded);
            assert!(vault.unpriced_reason.is_some());
        }
        assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    }
    let vault_replay = assess_current_batch(&vault_view, &vault_safe, &[vault_first_row])?;
    let repeated_vault_replay = assess_current_batch(&vault_view, &vault_safe, &[vault_first_row])?;
    assert_eq!(vault_replay.assessments, repeated_vault_replay.assessments);
    assert_eq!(vault_replay.savings_csv, repeated_vault_replay.savings_csv);
    assert!(matches!(
        assess_current_batch(
            &vault_view,
            &vault_safe,
            &[vault_first_row, vault_first_row]
        ),
        Err(BackupConsumerError::DuplicateBinding)
    ));
    let unlocked = BackupEvidence {
        vault_lock_status: VaultLockStatus::Disabled,
        retention_expires_at_ms: Some(0),
        ..vault_evidence_first
    };
    let conflicting_vault_row = (
        CheckId::VaultLockExcludedCleanup,
        vault_first,
        unlocked,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    for rows in [
        [vault_first_row, conflicting_vault_row],
        [conflicting_vault_row, vault_first_row],
    ] {
        assert!(matches!(
            assess_current_batch(&vault_view, &vault_safe, &rows),
            Err(BackupConsumerError::DuplicateBinding)
        ));
    }
    let adverse_vault = BackupEvidence {
        vault_lock_mode: None,
        ..vault_evidence_first
    };
    for unknown_evidence in [
        adverse_vault,
        BackupEvidence {
            vault_lock_mode: Some("unknown"),
            ..vault_evidence_first
        },
        BackupEvidence {
            vault_lock_mode: Some("mystery"),
            ..vault_evidence_first
        },
        BackupEvidence {
            retention_expires_at_ms: Some(-1),
            ..vault_evidence_first
        },
        BackupEvidence {
            retention_expires_at_ms: None,
            ..vault_evidence_first
        },
        BackupEvidence {
            vault_lock_mode_ref: None,
            ..vault_evidence_first
        },
        BackupEvidence {
            retention_expires_at_ref: None,
            ..vault_evidence_first
        },
        BackupEvidence {
            dependency_scope: Some("aws/other-account/us-east-1"),
            ..vault_evidence_first
        },
        BackupEvidence {
            recovery_point_id: Some("other-vault"),
            ..vault_evidence_first
        },
    ] {
        let result = assess_current_batch(
            &vault_view,
            &vault_safe,
            &[(
                CheckId::VaultLockExcludedCleanup,
                vault_first,
                unknown_evidence,
                None,
                THRESHOLD,
                LOOKBACK,
            )],
        )?;
        assert_eq!(
            result.assessments[0].findings[0].outcome,
            Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown)
        );
        assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    }
    let adverse_vault_row = (
        CheckId::VaultLockExcludedCleanup,
        vault_first,
        adverse_vault,
        None,
        THRESHOLD,
        LOOKBACK,
    );
    let rejected_vault = assess_current_batch(&vault_view, &vault_safe, &[adverse_vault_row])?;
    assert_eq!(
        rejected_vault.assessments[0].findings[0].outcome,
        Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown)
    );
    let mismatched_key = key()?;
    let mismatched_vault = report_finding_for_resource(
        b"backup.vault_lock_cleanup_excluded",
        b"aws/123456789012/us-east-1;vault-lock-mode=wrong;retention-expires-at=wrong",
        &mismatched_key,
    )?;
    let mismatched_view = view_for(&mismatched_vault, &mismatched_key)?;
    let mismatched_finding = mismatched_view
        .findings()
        .next()
        .ok_or("mismatched finding missing")?;
    let mismatched_result = assess_current_batch(
        &mismatched_view,
        &safe_report(&mismatched_view, true)?,
        &[(
            CheckId::VaultLockExcludedCleanup,
            mismatched_finding,
            vault_evidence_first,
            None,
            THRESHOLD,
            LOOKBACK,
        )],
    );
    assert!(matches!(
        mismatched_result,
        Err(BackupConsumerError::FindingBinding)
    ));
    assert_eq!(
        rejected_vault.assessments[0].findings[0].outcome,
        Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown)
    );
    assert_eq!(
        rejected_vault.assessments[0].findings[0].recovery_point_id,
        None
    );
    assert!(
        rejected_vault.assessments[0].findings[0]
            .unpriced_reason
            .is_some()
    );
    assert_eq!(rejected_vault.savings_csv, SAVINGS_CSV_HEADER);
    let recovered_vault = assess_current_batch(&vault_view, &vault_safe, &[vault_first_row])?;
    assert_eq!(
        recovered_vault.assessments[0].findings[0].outcome,
        Classification::Excluded
    );
    assert_eq!(
        recovered_vault.assessments[0].findings[0]
            .recovery_point_id
            .as_deref(),
        Some("22")
    );
    assert_eq!(recovered_vault.savings_csv, SAVINGS_CSV_HEADER);

    for blocked_evidence in [
        BackupEvidence {
            vault_lock_status: VaultLockStatus::Disabled,
            protection_status: ProtectionStatus::Enforced,
            ..vault_evidence_first
        },
        BackupEvidence {
            vault_lock_status: VaultLockStatus::Disabled,
            retention_status: RetentionStatus::Locked,
            ..vault_evidence_first
        },
    ] {
        let blocked_row = (
            CheckId::VaultLockExcludedCleanup,
            vault_first,
            blocked_evidence,
            None,
            THRESHOLD,
            LOOKBACK,
        );
        let blocked = assess_current_batch(&vault_view, &vault_safe, &[blocked_row])?;
        let result = &blocked.assessments[0].findings[0];
        assert_eq!(result.outcome, Classification::Excluded);
        assert_eq!(result.recovery_point_id.as_deref(), Some("22"));
        assert!(result.unpriced_reason.is_some());
        assert_eq!(blocked.savings_csv, SAVINGS_CSV_HEADER);

        let recovered_evidence = BackupEvidence {
            protection_status: ProtectionStatus::None,
            retention_status: RetentionStatus::None,
            vault_lock_status: VaultLockStatus::Disabled,
            retention_expires_at_ms: Some(0),
            ..blocked_evidence
        };
        let recovered_row = (
            CheckId::VaultLockExcludedCleanup,
            vault_first,
            recovered_evidence,
            None,
            THRESHOLD,
            LOOKBACK,
        );
        let clean_recovery = assess_current_batch(&vault_view, &vault_safe, &[recovered_row])?;
        assert_eq!(
            clean_recovery.assessments[0].findings[0].outcome,
            Classification::NotMatched
        );
        assert!(
            clean_recovery.assessments[0].findings[0]
                .unpriced_reason
                .is_some()
        );
        assert_eq!(clean_recovery.savings_csv, SAVINGS_CSV_HEADER);
    }
    Ok(())
}

#[test]
fn public_batch_keeps_vault_lock_excluded_cleanup_unpriced() -> Result<(), Box<dyn Error>> {
    let key = backup_recovery_point_key()?;
    let finding = report_finding_for_resource(
        b"backup.vault_lock_cleanup_excluded",
        &vault_evidence_source(&key),
        &key,
    )?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let evidence = BackupEvidence {
        recovery_point_id: Some("vault-7"),
        dependency_scope: Some("aws/123456789012/us-east-1"),
        kind: Some(BackupKind::RecoveryPoint),
        observation_interval: Some(ObservationInterval {
            started_at_ms: 0,
            observed_at_ms: 45 * 86_400_000,
        }),
        observation_status: ObservationStatus::Complete,
        stored_gib: Some(500),
        storage_class: Some(BackupStorageClass::Warm),
        rate: None,
        snapshot_age_days: Some(91),
        measured_monthly_charge_minor: None,
        measured_monthly_charge_ref: None,
        binding_quote_ref: None,
        cluster_inventory_ref: None,
        cluster_absence_ref: None,
        cluster_inventory_status: ClusterInventoryStatus::Complete,
        vault_lock_mode: Some("compliance"),
        vault_lock_mode_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/vault-lock-mode",
        ),
        retention_expires_at_ms: Some(1_767_225_600_000),
        retention_expires_at_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/retention-expires-at",
        ),
        vault_lock_status: VaultLockStatus::Enabled,
        cluster_absence_proof_status: AbsenceProofStatus::Trusted,
        cluster_ownership_status: ClusterOwnershipStatus::Absent,
        protection_status: ProtectionStatus::None,
        retention_status: RetentionStatus::None,
    };
    let rows = [(
        CheckId::VaultLockExcludedCleanup,
        finding_view,
        evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    )];

    let result = assess_current_batch(&view, &safe, &rows)?;
    assert_eq!(result.assessments.len(), 1);
    assert_eq!(
        result.assessments[0].findings[0].check_id,
        CheckId::VaultLockExcludedCleanup.as_str()
    );
    assert_eq!(
        result.assessments[0].findings[0]
            .recovery_point_id
            .as_deref(),
        Some("vault-7")
    );
    assert_eq!(
        result.assessments[0].findings[0].outcome,
        Classification::Excluded
    );
    assert!(result.assessments[0].findings[0].unpriced_reason.is_some());
    assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn public_batch_keeps_unlocked_vault_unmatched() -> Result<(), Box<dyn Error>> {
    let key = backup_recovery_point_key()?;
    let finding = report_finding_for_resource(
        b"backup.vault_lock_cleanup_excluded",
        &vault_evidence_source(&key),
        &key,
    )?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let evidence = BackupEvidence {
        recovery_point_id: Some("vault-7"),
        dependency_scope: Some("aws/123456789012/us-east-1"),
        kind: Some(BackupKind::RecoveryPoint),
        observation_interval: Some(ObservationInterval {
            started_at_ms: 0,
            observed_at_ms: 45 * 86_400_000,
        }),
        observation_status: ObservationStatus::Complete,
        stored_gib: Some(500),
        storage_class: Some(BackupStorageClass::Warm),
        rate: None,
        snapshot_age_days: Some(91),
        measured_monthly_charge_minor: None,
        measured_monthly_charge_ref: None,
        binding_quote_ref: None,
        cluster_inventory_ref: None,
        cluster_absence_ref: None,
        cluster_inventory_status: ClusterInventoryStatus::Complete,
        vault_lock_mode: Some("governance"),
        vault_lock_mode_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/vault-lock-mode",
        ),
        retention_expires_at_ms: Some(0),
        retention_expires_at_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/retention-expires-at",
        ),
        vault_lock_status: VaultLockStatus::Disabled,
        cluster_absence_proof_status: AbsenceProofStatus::Trusted,
        cluster_ownership_status: ClusterOwnershipStatus::Absent,
        protection_status: ProtectionStatus::None,
        retention_status: RetentionStatus::None,
    };
    let rows = [(
        CheckId::VaultLockExcludedCleanup,
        finding_view,
        evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    let result = assess_current_batch(&view, &safe, &rows)?;
    assert_eq!(
        result.assessments[0].findings[0].outcome,
        Classification::NotMatched
    );
    assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn priced_finding_and_duplicate_observation_project_one_row_per_assessment()
-> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::new();
    let recommendation = monthly_recommendation(finding_view, "USD", &mut amount_out)?
        .ok_or("priced finding must project")?;
    assert_eq!(recommendation.finding_id(), finding_view.stable_id());
    assert_eq!(recommendation.evidence_period(), PERIOD);
    assert!(matches!(
        encode_savings_csv(
            &view,
            &safe_report(&view, true)?,
            &[recommendation, recommendation]
        ),
        Err(inventory_assessment::report::csv::savings::SavingsProjectionError::UnboundEvidence)
    ));
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,134.22,USD,monthly,known\r\n"),
    );

    let mut duplicate_amount_out = String::new();
    let duplicate = monthly_recommendation(finding_view, "USD", &mut duplicate_amount_out)?
        .ok_or("duplicate observation must project")?;
    let duplicate_csv = encode_savings_csv(&view, &safe, &[duplicate])?;
    assert_eq!(duplicate_csv, csv);
    assert!(matches!(
        encode_savings_csv(&view, &safe, &[recommendation, duplicate]),
        Err(inventory_assessment::report::csv::savings::SavingsProjectionError::UnboundEvidence)
    ));
    Ok(())
}

#[test]
fn unknown_and_excluded_findings_project_no_row() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;

    for excluded in [
        BackupEvidence {
            protection_status: ProtectionStatus::Enforced,
            ..priced_orphan()
        },
        BackupEvidence {
            retention_status: RetentionStatus::Locked,
            ..priced_orphan()
        },
        BackupEvidence {
            vault_lock_status: VaultLockStatus::Enabled,
            ..priced_orphan()
        },
        BackupEvidence {
            vault_lock_status: VaultLockStatus::NotConfigured,
            ..priced_orphan()
        },
    ] {
        let assessment = assess(excluded, THRESHOLD, LOOKBACK);
        assert_eq!(assessment.findings[1].outcome, Classification::Excluded);
        let mut amount_out = String::from("stale");
        let excluded_recommendation = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            excluded,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        )?;
        assert!(excluded_recommendation.is_none());
        assert!(amount_out.is_empty());
    }

    let missing = Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    let active = BackupEvidence {
        cluster_ownership_status: ClusterOwnershipStatus::Active,
        ..priced_orphan()
    };
    let rejected_cases = [
        (
            BackupEvidence {
                stored_gib: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                observation_interval: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                dependency_scope: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                kind: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                kind: Some(BackupKind::RecoveryPoint),
                ..priced_orphan()
            },
            Classification::NotMatched,
        ),
        (active, Classification::NotMatched),
        (
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Enabled,
                ..active
            },
            Classification::NotMatched,
        ),
        (
            BackupEvidence {
                protection_status: ProtectionStatus::Enforced,
                ..active
            },
            Classification::NotMatched,
        ),
        (
            BackupEvidence {
                retention_status: RetentionStatus::Locked,
                ..active
            },
            Classification::NotMatched,
        ),
        (
            BackupEvidence {
                observation_status: ObservationStatus::Missing,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                protection_status: ProtectionStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                retention_status: RetentionStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                cluster_absence_proof_status: AbsenceProofStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                cluster_ownership_status: ClusterOwnershipStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Unknown,
                ..active
            },
            missing,
        ),
        (
            BackupEvidence {
                cluster_inventory_ref: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                cluster_absence_ref: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                cluster_inventory_status: ClusterInventoryStatus::Incomplete,
                ..priced_orphan()
            },
            Classification::NotAssessed(EvidenceUnavailable::IncompleteClusterInventory),
        ),
    ];
    for (rejected, expected) in rejected_cases {
        assert_eq!(
            assess(rejected, THRESHOLD, LOOKBACK).findings[1].outcome,
            expected
        );
        let mut amount_out = String::from("stale");
        let recommendation = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            rejected,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        )?;
        assert!(recommendation.is_none());
        assert!(amount_out.is_empty());
    }
    Ok(())
}

#[test]
fn vault_hygiene_boundary_preserves_its_explicit_unpriced_reason() -> Result<(), Box<dyn Error>> {
    let evidence = BackupEvidence {
        kind: Some(BackupKind::RecoveryPoint),
        vault_lock_status: VaultLockStatus::Enabled,
        ..priced_orphan()
    };
    let assessment = assess(evidence, THRESHOLD, LOOKBACK);
    let vault = &assessment.findings[0];
    let orphan = &assessment.findings[1];
    assert_eq!(vault.check_id, CheckId::VaultLockExcludedCleanup.as_str());
    assert_eq!(vault.outcome, Classification::Excluded);
    assert!(vault.unpriced_reason.is_some());
    assert_eq!(orphan.outcome, Classification::NotMatched);

    let key = backup_recovery_point_key()?;
    let finding = report_finding_for_resource(
        b"backup.vault_lock_cleanup_excluded",
        &vault_evidence_source(&key),
        &key,
    )?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let recommendation = priced_recommendation(
        CheckId::VaultLockExcludedCleanup,
        evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?;
    assert!(recommendation.is_none());
    assert!(amount_out.is_empty());
    let safe = safe_report(&view, true)?;
    assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn public_batch_vault_lock_rejection_after_success_recovers_and_rejects_duplicates()
-> Result<(), Box<dyn Error>> {
    let key = backup_recovery_point_key()?;
    let finding = report_finding_for_resource(
        b"backup.vault_lock_cleanup_excluded",
        &vault_evidence_source(&key),
        &key,
    )?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let disabled = BackupEvidence {
        recovery_point_id: Some("vault-7"),
        dependency_scope: Some("aws/123456789012/us-east-1"),
        kind: Some(BackupKind::RecoveryPoint),
        vault_lock_mode: Some("governance"),
        vault_lock_mode_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/vault-lock-mode",
        ),
        retention_expires_at_ms: Some(0),
        retention_expires_at_ref: Some(
            "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/retention-expires-at",
        ),
        cluster_ownership_status: ClusterOwnershipStatus::Absent,
        vault_lock_status: VaultLockStatus::Disabled,
        ..priced_orphan()
    };
    let valid_rows = [(
        CheckId::VaultLockExcludedCleanup,
        finding_view,
        disabled,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    let valid = assess_current_batch(&view, &safe, &valid_rows)?;
    assert_eq!(valid.assessments.len(), 1);
    assert_eq!(
        valid.assessments[0].findings[0].outcome,
        Classification::NotMatched
    );
    assert_eq!(
        valid.assessments[0].findings[0]
            .recovery_point_id
            .as_deref(),
        Some("vault-7")
    );
    assert_eq!(valid.savings_csv, SAVINGS_CSV_HEADER);

    let rejected_evidence = BackupEvidence {
        vault_lock_status: VaultLockStatus::Enabled,
        ..disabled
    };
    let rejected_rows = [(
        CheckId::VaultLockExcludedCleanup,
        finding_view,
        rejected_evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    let rejected = assess_current_batch(&view, &safe, &rejected_rows)?;
    assert_eq!(rejected.assessments.len(), 1);
    assert_eq!(
        rejected.assessments[0].findings[0].outcome,
        Classification::Excluded
    );
    assert_eq!(
        rejected.assessments[0].findings[0]
            .recovery_point_id
            .as_deref(),
        Some("vault-7")
    );
    assert!(
        rejected.assessments[0].findings[0]
            .unpriced_reason
            .is_some()
    );
    assert_eq!(rejected.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = assess_current_batch(&view, &safe, &valid_rows)?;
    assert_eq!(recovered.assessments.len(), 1);
    assert_eq!(
        recovered.assessments[0].findings[0].outcome,
        Classification::NotMatched
    );
    assert_eq!(recovered.savings_csv, SAVINGS_CSV_HEADER);

    assert!(matches!(
        assess_current_batch(&view, &safe, &[valid_rows[0], valid_rows[0]]),
        Err(BackupConsumerError::DuplicateBinding)
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xBACC_0501),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_batch_policy_outcomes_follow_independent_evidence_oracle(
        selector in 0u8..2,
        lock in 0u8..3,
        started_day in -2i64..3,
        observed_day in -2i64..40,
        active_owner in any::<bool>(),
        inventory in 0u8..2,
    ) {
        let check = if selector == 0 {
            CheckId::VaultLockExcludedCleanup
        } else {
            CheckId::OrphanedClusterSnapshot
        };
        let lookback_days = LOOKBACK;
        let kind = if check == CheckId::VaultLockExcludedCleanup {
            BackupKind::RecoveryPoint
        } else {
            BackupKind::ClusterSnapshot
        };
        let interval_covers = started_day >= 0
            && observed_day >= started_day
            && i128::from(observed_day - started_day) >= lookback_days;
        let expected = if !interval_covers {
            Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
        } else if check == CheckId::VaultLockExcludedCleanup && lock == 2 {
            Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown)
        } else if lock == 2 {
            Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
        } else if check == CheckId::VaultLockExcludedCleanup {
            if lock == 1 {
                Classification::Excluded
            } else {
                Classification::NotMatched
            }
        } else if inventory == 0 {
            Classification::NotAssessed(EvidenceUnavailable::IncompleteClusterInventory)
        } else if active_owner {
            Classification::NotMatched
        } else if lock == 1 {
            Classification::Excluded
        } else {
            Classification::Priced { monthly_savings: 13_422 }
        };
        let finding = if check == CheckId::VaultLockExcludedCleanup {
            let vault_key = backup_recovery_point_key()
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
            report_finding_for_resource(
                check.as_str().as_bytes(),
                &vault_evidence_source(&vault_key),
                &vault_key,
            )
        } else {
            report_finding(b"backup://rp/22", check.as_str().as_bytes())
        }
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let resource_key = if check == CheckId::VaultLockExcludedCleanup {
            backup_recovery_point_key()
        } else {
            key()
        }
        .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let view = view_for(&finding, &resource_key)
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let finding_view = view.findings().next().ok_or_else(|| {
            proptest::test_runner::TestCaseError::fail("fixture finding missing")
        })?;
        let safe = safe_report(&view, true)
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let mut evidence = priced_orphan();
        evidence.kind = Some(kind);
        if check == CheckId::VaultLockExcludedCleanup {
            evidence.recovery_point_id = Some("vault-7");
            evidence.dependency_scope = Some("aws/123456789012/us-east-1");
            evidence.vault_lock_mode_ref = Some(
                "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/vault-lock-mode",
            );
            evidence.retention_expires_at_ref = Some(
                "backup-source://123456789012/us-east-1/AWS::Backup::RecoveryPoint/vault-7/retention-expires-at",
            );
            evidence.vault_lock_mode = Some("governance");
            evidence.retention_expires_at_ms = Some(0);
            evidence.cluster_ownership_status = ClusterOwnershipStatus::Absent;
        } else {
            evidence.cluster_inventory_status = if inventory == 0 {
                ClusterInventoryStatus::Incomplete
            } else {
                ClusterInventoryStatus::Complete
            };
        }
        evidence.vault_lock_status = match lock {
            0 => VaultLockStatus::Disabled,
            1 => VaultLockStatus::Enabled,
            _ => VaultLockStatus::Unknown,
        };
        evidence.cluster_ownership_status = if active_owner {
            ClusterOwnershipStatus::Active
        } else {
            ClusterOwnershipStatus::Absent
        };
        evidence.observation_interval = Some(ObservationInterval {
            started_at_ms: started_day * 86_400_000,
            observed_at_ms: observed_day * 86_400_000,
        });
        evidence.rate = if check == CheckId::OrphanedClusterSnapshot {
            Some(
                ScopedMonthlyRate::new(
                    2_500_000_000,
                    inventory_assessment::waste::wbackup05::PriceUnit::GigabyteMonth,
                    2,
                    "USD",
                    "aws/123456789012/us-east-1",
                    (0, i64::MAX),
                    "test-only:synthetic-projection-fixture",
                )
                .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?,
            )
        } else {
            None
        };
        let rows = [(check, finding_view, evidence, None, THRESHOLD, lookback_days)];
        let result = assess_current_batch(&view, &safe, &rows)
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(result.assessments.len(), 1);
        let selected = if check == CheckId::VaultLockExcludedCleanup { 0 } else { 1 };
        let assessment = result.assessments.first().ok_or_else(|| {
            proptest::test_runner::TestCaseError::fail("batch has no assessment")
        })?;
        let finding = assessment.findings.get(selected).ok_or_else(|| {
            proptest::test_runner::TestCaseError::fail("selected policy finding missing")
        })?;
        prop_assert_eq!(finding.check_id, check.as_str());
        let expected_id = if matches!(expected, Classification::NotAssessed(_)) {
            None
        } else if check == CheckId::VaultLockExcludedCleanup {
            Some("vault-7")
        } else {
            Some("22")
        };
        prop_assert_eq!(finding.recovery_point_id.as_deref(), expected_id);
        prop_assert_eq!(finding.outcome, expected);
        if !matches!(expected, Classification::Priced { .. }) {
            prop_assert!(finding.unpriced_reason.is_some());
        }
        prop_assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
        let other = assessment.findings.get(1 - selected).ok_or_else(|| {
            proptest::test_runner::TestCaseError::fail("other policy finding missing")
        })?;
        prop_assert_ne!(other.check_id, check.as_str());
        let other_expected = if interval_covers {
            Classification::NotMatched
        } else {
            Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
        };
        prop_assert_eq!(other.outcome, other_expected);
    }
}

#[test]
fn valid_then_rejected_then_recovered_keeps_one_row_per_subject() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;

    let valid_finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let valid_view = view_for(&valid_finding, &key)?;
    let valid_finding_view = valid_view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::new();
    let valid_recommendation = monthly_recommendation(valid_finding_view, "USD", &mut amount_out)?
        .ok_or("valid case must project")?;
    let valid_safe = safe_report(&valid_view, true)?;
    assert_eq!(
        encode_savings_csv(&valid_view, &valid_safe, &[valid_recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,134.22,USD,monthly,known\r\n"),
    );

    let mut rejected_ev = priced_orphan();
    rejected_ev.cluster_absence_proof_status = AbsenceProofStatus::Unknown;
    let rejected_assessment = assess(rejected_ev, THRESHOLD, LOOKBACK);
    assert_eq!(
        rejected_assessment.findings[1].outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
    );
    let rejected_finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let rejected_view = view_for(&rejected_finding, &key)?;
    let rejected_finding_view = rejected_view
        .findings()
        .next()
        .ok_or("view has no finding")?;
    let mut rejected_amount_out = String::from("stale");
    let rejected_recommendation = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        rejected_ev,
        THRESHOLD,
        LOOKBACK,
        rejected_finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut rejected_amount_out,
    )?;
    assert!(rejected_recommendation.is_none());
    assert!(rejected_amount_out.is_empty());
    let rejected_safe = safe_report(&rejected_view, true)?;
    let rejected_csv = encode_savings_csv(&rejected_view, &rejected_safe, &[])?;
    assert_eq!(rejected_csv, SAVINGS_CSV_HEADER);
    assert!(!rejected_csv.contains(UNKNOWN_SAVINGS_COVERAGE));

    let recovered_finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let recovered_view = view_for(&recovered_finding, &key)?;
    let recovered_finding_view = recovered_view
        .findings()
        .next()
        .ok_or("view has no finding")?;
    let mut amount_out = String::new();
    let recovered_recommendation =
        monthly_recommendation(recovered_finding_view, "USD", &mut amount_out)?
            .ok_or("recovered case must project")?;
    let recovered_safe = safe_report(&recovered_view, true)?;
    assert_eq!(
        encode_savings_csv(
            &recovered_view,
            &recovered_safe,
            &[recovered_recommendation]
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,134.22,USD,monthly,known\r\n"),
    );
    Ok(())
}

#[test]
fn rejects_backup_evidence_attached_to_a_different_report_resource() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let evidence = BackupEvidence {
        rate: None,
        ..priced_orphan()
    };

    let wrong_id_key = key_with_id("other-recovery-point")?;
    assert!(view_for(&finding, &wrong_id_key).is_err());
    let wrong_id_finding = report_finding_for_resource(
        b"backup.orphaned_cluster_snapshot",
        b"aws/123456789012/us-east-1",
        &wrong_id_key,
    )?;
    let wrong_id_view = view_for(&wrong_id_finding, &wrong_id_key)?;
    let wrong_id_finding = wrong_id_view
        .findings()
        .next()
        .ok_or("wrong-ID view has no finding")?;
    let wrong_id_safe = safe_report(&wrong_id_view, true)?;
    let wrong_id_rows = [(
        CheckId::OrphanedClusterSnapshot,
        wrong_id_finding,
        evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    assert!(matches!(
        assess_current_batch(&wrong_id_view, &wrong_id_safe, &wrong_id_rows),
        Err(BackupConsumerError::FindingBinding)
    ));

    let mismatched_evidence = BackupEvidence {
        recovery_point_id: Some("different-recovery-point"),
        ..evidence
    };
    let mismatched_evidence_rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        mismatched_evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    assert!(matches!(
        assess_current_batch(&view, &safe, &mismatched_evidence_rows),
        Err(BackupConsumerError::FindingBinding)
    ));

    let wrong_kind_key = ResourceKey {
        kind: Kind::parse("AWS::EC2::Instance")?,
        ..key
    };
    let wrong_kind_finding = report_finding_for_resource(
        b"backup.orphaned_cluster_snapshot",
        b"aws/123456789012/us-east-1",
        &wrong_kind_key,
    )?;
    let wrong_kind_view = view_for(&wrong_kind_finding, &wrong_kind_key)?;
    let wrong_kind_finding = wrong_kind_view
        .findings()
        .next()
        .ok_or("wrong-kind view has no finding")?;
    let wrong_kind_safe = safe_report(&wrong_kind_view, true)?;
    let wrong_kind_rows = [(
        CheckId::OrphanedClusterSnapshot,
        wrong_kind_finding,
        evidence,
        None,
        THRESHOLD,
        LOOKBACK,
    )];
    assert!(matches!(
        assess_current_batch(&wrong_kind_view, &wrong_kind_safe, &wrong_kind_rows),
        Err(BackupConsumerError::FindingBinding)
    ));
    Ok(())
}

#[test]
fn priced_recommendation_rejects_mismatched_report_resource() -> Result<(), Box<dyn Error>> {
    let mismatched_key = key_with_id("other-recovery-point")?;
    let finding = report_finding_for_resource(
        b"backup.orphaned_cluster_snapshot",
        b"aws/123456789012/us-east-1",
        &mismatched_key,
    )?;
    let view = view_for(&finding, &mismatched_key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let result = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        priced_orphan(),
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    );
    assert!(matches!(
        result,
        Err(RecommendationError::EvidenceLinkMismatch)
    ));
    assert!(amount_out.is_empty());
    Ok(())
}

#[test]
fn subcent_unit_rate_is_rejected_when_aggregate_price_is_inexact() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let mut evidence = priced_orphan();
    evidence.stored_gib = Some(1);
    evidence.rate = None;
    let index = backup_price_index("0.005")?;
    let lookup = monthly_price_lookup();
    let rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        evidence,
        Some((&index, lookup)),
        THRESHOLD,
        LOOKBACK,
    )];
    let result = assess_current_batch(&view, &safe, &rows)?;
    let orphan = result
        .assessments
        .first()
        .and_then(|assessment| assessment.findings.get(1))
        .ok_or("public assessment has no orphan finding")?;
    assert_eq!(orphan.recovery_point_id.as_deref(), Some("22"));
    assert_eq!(
        orphan.outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
    );
    assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn tiered_price_cannot_promote_hygiene_to_a_billing_claim() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let mut evidence = priced_orphan();
    evidence.stored_gib = Some(1);
    evidence.rate = None;
    evidence.measured_monthly_charge_minor = None;
    evidence.measured_monthly_charge_ref = None;
    evidence.binding_quote_ref = None;
    let index = backup_price_index_with_tiers("0.01", Some(("0.0107374182", "1.00")))?;
    let lookup = monthly_price_lookup();
    let rows = [(
        CheckId::OrphanedClusterSnapshot,
        finding_view,
        evidence,
        Some((&index, lookup)),
        5,
        LOOKBACK,
    )];
    let result = assess_current_batch(&view, &safe, &rows)?;
    let orphan = result
        .assessments
        .first()
        .and_then(|assessment| assessment.findings.get(1))
        .ok_or("public assessment has no orphan finding")?;
    assert_eq!(orphan.recovery_point_id.as_deref(), Some("22"));
    assert_eq!(
        orphan.outcome,
        Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge)
    );
    assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn exact_and_inexact_single_rate_totals_use_distinct_assessments() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    for (rate, stored_gib, rejected) in [("0.005", 1, true), ("0.01", 1_953_125, false)] {
        let mut evidence = priced_orphan();
        evidence.stored_gib = Some(stored_gib);
        evidence.rate = None;
        let index = backup_price_index(rate)?;
        let rows = [(
            CheckId::OrphanedClusterSnapshot,
            finding_view,
            evidence,
            Some((&index, monthly_price_lookup())),
            THRESHOLD,
            LOOKBACK,
        )];
        let result = assess_current_batch(&view, &safe, &rows)?;
        let orphan = result
            .assessments
            .first()
            .and_then(|assessment| assessment.findings.get(1))
            .ok_or("public assessment has no orphan finding")?;
        assert_eq!(orphan.recovery_point_id.as_deref(), Some("22"));
        if rejected {
            assert_eq!(
                orphan.outcome,
                Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
            );
        } else {
            assert_ne!(
                orphan.outcome,
                Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
            );
        }
        assert_eq!(result.savings_csv, SAVINGS_CSV_HEADER);
    }
    Ok(())
}

#[test]
fn a_price_index_cannot_replace_a_measured_charge() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;

    for stored_gib in [9, 10, 11] {
        let mut evidence = priced_orphan();
        evidence.stored_gib = Some(stored_gib);
        evidence.rate = Some(ScopedMonthlyRate::new(
            1_000_000_000,
            inventory_assessment::waste::wbackup05::PriceUnit::GigabyteMonth,
            2,
            "USD",
            "aws/123456789012/us-east-1",
            (0, i64::MAX),
            "test-only:synthetic-price",
        )?);
        let mut amount_out = String::from("stale");
        let recommendation = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            evidence,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        )?;
        assert!(recommendation.is_none());
        assert!(amount_out.is_empty());
    }
    Ok(())
}

#[test]
fn orphan_cluster_refs_must_name_the_reported_snapshot() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding_from(
        b"backup://rp/22",
        b"backup.orphaned_cluster_snapshot",
        b"aws/123456789012/us-east-1",
    )?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut inventory_elsewhere = priced_orphan();
    inventory_elsewhere.cluster_inventory_ref = Some(
        "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/other/cluster-inventory",
    );
    let mut absence_elsewhere = priced_orphan();
    absence_elsewhere.cluster_absence_ref = Some(
        "backup-source://123456789012/us-east-1/AWS::RDS::DBClusterSnapshot/other/cluster-absence",
    );
    for evidence in [inventory_elsewhere, absence_elsewhere] {
        let mut amount_out = String::from("stale");
        let result = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            evidence,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        );
        assert!(matches!(
            result,
            Err(RecommendationError::EvidenceLinkMismatch)
        ));
        assert!(amount_out.is_empty());
    }
    Ok(())
}

#[test]
fn mismatched_evidence_links_are_rejected_without_partial_amounts() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let cases: [(&[u8], &[u8]); 2] = [
        (
            b"backup.vault_lock_cleanup_excluded",
            b"aws/123456789012/us-east-1",
        ),
        (b"backup.orphaned_cluster_snapshot", b"backup://other-scope"),
    ];
    for (rule, source) in cases {
        let finding = report_finding_from(b"backup://rp/22", rule, source)?;
        let view = view_for(&finding, &key)?;
        let finding_view = view.findings().next().ok_or("view has no finding")?;
        let mut amount_out = String::from("stale");
        let result = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            priced_orphan(),
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        );
        assert!(matches!(
            result,
            Err(RecommendationError::EvidenceLinkMismatch)
        ));
        assert!(amount_out.is_empty());
    }
    let wrong_resource = key_with_id("other")?;
    let wrong_finding = report_finding_for_resource(
        b"backup.orphaned_cluster_snapshot",
        b"aws/123456789012/us-east-1",
        &wrong_resource,
    )?;
    let wrong_view = view_for(&wrong_finding, &wrong_resource)?;
    let wrong_finding_view = wrong_view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    assert!(matches!(
        priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            priced_orphan(),
            THRESHOLD,
            LOOKBACK,
            wrong_finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        ),
        Err(RecommendationError::EvidenceLinkMismatch)
    ));
    assert!(amount_out.is_empty());
    Ok(())
}

#[test]
fn invalid_currency_leaves_no_partial_amount() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let result = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        priced_orphan(),
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "usd",
        BillingPeriod::Monthly,
        &mut amount_out,
    );
    assert!(matches!(result, Err(RecommendationError::SavingsInput(_))));
    assert!(amount_out.is_empty());
    Ok(())
}

#[test]
fn scoped_pricing_is_required_before_boundary_publication() -> Result<(), Box<dyn Error>> {
#[test]
fn priced_recommendation_requires_usd_and_monthly() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let result = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        priced_orphan(),
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Annual,
        &mut amount_out,
    );
    assert!(matches!(result, Err(RecommendationError::SavingsInput(_))));
    assert!(amount_out.is_empty());
    Ok(())
}

#[test]
fn scoped_pricing_is_required_before_boundary_publication() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let mut evidence = priced_orphan();
    evidence.rate = None;
    assert_eq!(
        assess(evidence, THRESHOLD, LOOKBACK).findings[1].outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
    );
    let result = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    );
    assert!(matches!(
        result,
        Err(RecommendationError::MissingPricingEvidence)
    ));
    assert!(amount_out.is_empty());

    for (invalid, requested_currency) in [
        (
            ScopedMonthlyRate {
                unit: inventory_assessment::waste::wbackup05::PriceUnit::GigabyteMonth,
                dependency_scope: "other-scope",
                ..SYNTHETIC_RATE
            },
            "USD",
        ),
        (
            ScopedMonthlyRate {
                unit: inventory_assessment::waste::wbackup05::PriceUnit::GigabyteMonth,
                currency: "EUR",
                ..SYNTHETIC_RATE
            },
            "USD",
        ),
        (
            ScopedMonthlyRate {
                unit: inventory_assessment::waste::wbackup05::PriceUnit::GigabyteMonth,
                fractional_digits: 11,
                ..SYNTHETIC_RATE
            },
            "USD",
        ),
        (
            ScopedMonthlyRate {
                unit: inventory_assessment::waste::wbackup05::PriceUnit::GigabyteMonth,
                fractional_digits: 0,
                ..SYNTHETIC_RATE
            },
            "USD",
        ),
    ] {
        let evidence = BackupEvidence {
            rate: Some(invalid),
            ..priced_orphan()
        };
        assert_eq!(
            assess(evidence, THRESHOLD, LOOKBACK).findings[1].outcome,
            Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence)
        );
        amount_out.push_str("stale");
        let result = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            evidence,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            requested_currency,
            BillingPeriod::Monthly,
            &mut amount_out,
        );
        assert!(matches!(result, Ok(None)));
        assert!(amount_out.is_empty());
    }
    Ok(())
}

#[test]
fn fully_priced_batch_publishes_gib_converted_savings() -> Result<(), Box<dyn Error>> {
    let key = key_with_id("22")?;
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let mut evidence = priced_orphan();
    evidence.observation_interval = Some(ObservationInterval {
        started_at_ms: 1_767_225_600_000,
        observed_at_ms: 1_772_323_200_000,
    });
    evidence.stored_gib = Some(78_125);
    evidence.rate = None;
    let lookup = monthly_price_lookup();
    let flat = backup_price_index("0.25")?;
    let matching_tiered = backup_price_index_with_tiers("0.25", Some(("100", "0.25")))?;
    let higher_tier = backup_price_index_with_tiers("0.25", Some(("100", "1.00")))?;
    let lower_tier = backup_price_index_with_tiers("0.25", Some(("100", "0.125")))?;
    let priced = Classification::Priced {
        monthly_savings: 2_097_152,
    };
    let priced_csv = format!("{SAVINGS_CSV_HEADER}123456789012,20971.52,USD,monthly,known\r\n");
    let unavailable = Classification::NotAssessed(EvidenceUnavailable::MissingPrice);
    let invalid = Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence);
    let cases = [
        (&flat, Some(2_097_152), priced, priced_csv.as_str()),
        (
            &matching_tiered,
            Some(2_097_152),
            priced,
            priced_csv.as_str(),
        ),
        (
            &higher_tier,
            Some(2_097_152),
            unavailable,
            SAVINGS_CSV_HEADER,
        ),
        (
            &lower_tier,
            Some(2_097_152),
            unavailable,
            SAVINGS_CSV_HEADER,
        ),
        (&higher_tier, Some(8_381_108), invalid, SAVINGS_CSV_HEADER),
        (&matching_tiered, Some(-1), invalid, SAVINGS_CSV_HEADER),
        (
            &matching_tiered,
            None,
            Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge),
            SAVINGS_CSV_HEADER,
        ),
    ];
    for (index, measured, expected_outcome, expected_csv) in cases {
        evidence.measured_monthly_charge_minor = measured;
        let rows = [(
            CheckId::OrphanedClusterSnapshot,
            finding_view,
            evidence,
            Some((index, lookup)),
            THRESHOLD,
            LOOKBACK,
        )];
        let result = assess_current_batch(&view, &safe, &rows)?;
        let orphan = result
            .assessments
            .first()
            .and_then(|assessment| assessment.findings.get(1))
            .ok_or("public assessment has no orphan finding")?;
        assert_eq!(orphan.recovery_point_id.as_deref(), Some("22"));
        assert_eq!(orphan.outcome, expected_outcome);
        assert_eq!(result.savings_csv, expected_csv);
    }
    Ok(())
}
