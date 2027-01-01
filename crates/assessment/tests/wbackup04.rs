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

use std::error::Error;

use inventory_assessment::evidence::fact::{AmountBasis, EvidenceReference};
use inventory_assessment::report::csv::savings::{
    KNOWN_SAVINGS_COVERAGE, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE,
};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::waste::wbackup04::consumer::{
    BackupObservation, BackupPublication, POLICIES, PublishError, publish,
};
use inventory_assessment::waste::wbackup04::{
    CheckId, Classification, ExclusionReason, NotAssessedReason, Protection, WARM_TIER_AGE_DAYS,
    WarmTierEvidence,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

const WARM_SOURCE: &[u8] = b"aws.backup.describe_recovery_point";
const HOLD_SOURCE: &[u8] = b"aws.backup.describe_recovery_point+aws.backup.get_legal_hold";
const SCOPE: &[u8] = b"aws/123456789012";
const OBSERVED: u64 = 1_735_689_600_000;
const GIB: i128 = 1_i128 << 30;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

macro_rules! ensure_eq {
    ($actual:expr, $expected:expr $(,)?) => {{
        let (actual, expected) = (&$actual, &$expected);
        if actual != expected {
            return Err(format!("expected {expected:?}, got {actual:?}").into());
        }
    }};
}

macro_rules! ensure_ne {
    ($actual:expr, $unexpected:expr $(,)?) => {{
        let (actual, unexpected) = (&$actual, &$unexpected);
        if actual == unexpected {
            return Err(format!("unexpected equal values: {actual:?}").into());
        }
    }};
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("condition failed: {}", stringify!($condition)).into());
        }
    }};
}

fn publish_policy() -> RedactionPolicy<'static> {
    const ACCOUNTS: [AccountId; 0] = [];
    const RESOURCES: [ResourceId; 0] = [];
    const CONTACTS: [&str; 0] = [];
    RedactionPolicy::new(&ACCOUNTS, &RESOURCES, &CONTACTS).with_cost_consent()
}

fn resource_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Backup::RecoveryPoint")?,
        id: ResourceId::parse(id)?,
    })
}

fn observation<'a>(
    resource: &'a ResourceKey,
    check: CheckId,
    evidence: WarmTierEvidence,
    protection: Protection,
) -> BackupObservation<'a> {
    BackupObservation {
        resource,
        check,
        scope: Some(SCOPE),
        source: if check == CheckId::UnneededWarmTier {
            WARM_SOURCE
        } else {
            HOLD_SOURCE
        },
        evidence_reference: EvidenceReference::from_bytes(
            [if check == CheckId::UnneededWarmTier {
                41
            } else {
                42
            }; 32],
        ),
        period: 7,
        observed_at_ms: OBSERVED,
        evidence,
        protection,
        lookback_days: WARM_TIER_AGE_DAYS,
    }
}

fn warm(resource: &ResourceKey) -> BackupObservation<'_> {
    observation(
        resource,
        CheckId::UnneededWarmTier,
        WarmTierEvidence::Standard {
            tier_bytes: 90 * GIB,
        },
        Protection::Released,
    )
}

fn legal_hold(resource: &ResourceKey) -> BackupObservation<'_> {
    observation(
        resource,
        CheckId::LegalHoldExcludedCleanup,
        WarmTierEvidence::ColdConfigured,
        Protection::CleanupEligibleLegalHold,
    )
}

fn expected_csv(amount: Option<&str>) -> String {
    match amount {
        Some(present_amount) => format!(
            "{SAVINGS_CSV_HEADER}123456789012,{present_amount},USD,monthly,{KNOWN_SAVINGS_COVERAGE}\r\n"
        ),
        None => {
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        }
    }
}

fn assert_only(
    publication: &BackupPublication<'_>,
    observation: &BackupObservation<'_>,
    classification: Classification,
    amount: Option<&str>,
    basis: AmountBasis,
) -> TestResult {
    ensure_eq!(publication.items.len(), 1);
    let item = publication.items.first().ok_or("missing Backup item")?;
    ensure_eq!(item.subject, observation.resource);
    ensure_eq!(item.check, observation.check);
    ensure_eq!(
        item.rule_id.as_slice(),
        observation.check.as_str().as_bytes()
    );
    ensure_eq!(item.evidence_reference, observation.evidence_reference);
    ensure_eq!(item.evidence_source.as_slice(), observation.source);
    ensure_eq!(item.signal, observation.evidence);
    ensure_eq!(item.classification, classification);
    ensure_eq!(item.amount_basis, basis);
    ensure_eq!(item.amount.as_deref(), amount);
    ensure_eq!(item.policy.check, observation.check);
    let remediation_expected = observation.check == CheckId::UnneededWarmTier
        && matches!(classification, Classification::Priced { .. });
    ensure_eq!(item.remediation.is_some(), remediation_expected);
    ensure_eq!(publication.savings_csv, expected_csv(amount));
    Ok(())
}

#[test]
fn valid_then_rejected_then_recovered_through_savings_boundary() -> TestResult {
    let warm_key = resource_key("warm-recovery-point")?;
    let hold_key = resource_key("held-recovery-point")?;
    let valid = [warm(&warm_key), legal_hold(&hold_key)];
    for observation in valid {
        let (classification, amount, basis) = match observation.check {
            CheckId::UnneededWarmTier => (
                Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
                None,
                AmountBasis::Absent,
            ),
            CheckId::LegalHoldExcludedCleanup => (
                Classification::Excluded(ExclusionReason::LegalHold),
                None,
                AmountBasis::Absent,
            ),
        };
        let publication = publish(std::slice::from_ref(&observation), &publish_policy())?;
        assert_only(&publication, &observation, classification, amount, basis)?;

        let mut rejected = observation;
        rejected.scope = None;
        ensure!(matches!(
            publish(std::slice::from_ref(&rejected), &publish_policy()),
            Err(PublishError::MissingDependencyScope)
        ));

        let recovered = publish(std::slice::from_ref(&observation), &publish_policy())?;
        ensure_eq!(recovered, publication);
    }
    Ok(())
}

#[test]
fn successful_prefix_is_rejected_atomically_then_recovery_publishes_full_batch() -> TestResult {
    let warm_key = resource_key("atomic-recovery-warm")?;
    let hold_key = resource_key("atomic-recovery-held")?;
    let warm_observation = warm(&warm_key);
    let valid_hold = legal_hold(&hold_key);
    let mut rejected_hold = valid_hold;
    rejected_hold.scope = None;

    ensure!(matches!(
        publish(&[warm_observation, rejected_hold], &publish_policy()),
        Err(PublishError::MissingDependencyScope)
    ));

    let recovered = publish(&[warm_observation, valid_hold], &publish_policy())?;
    ensure_eq!(recovered.items.len(), 2);
    let warm_item = recovered.items.first().ok_or("missing warm-tier result")?;
    ensure_eq!(warm_item.subject, &warm_key);
    ensure_eq!(warm_item.check, CheckId::UnneededWarmTier);
    ensure_eq!(
        warm_item.evidence_reference,
        EvidenceReference::from_bytes([41; 32])
    );
    ensure_eq!(
        warm_item.classification,
        Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable)
    );
    ensure_eq!(warm_item.amount_basis, AmountBasis::Absent);
    ensure_eq!(warm_item.amount, None);
    ensure_eq!(warm_item.remediation, None);
    let hold_item = recovered.items.get(1).ok_or("missing legal-hold result")?;
    ensure_eq!(hold_item.subject, &hold_key);
    ensure_eq!(hold_item.check, CheckId::LegalHoldExcludedCleanup);
    ensure_eq!(
        hold_item.evidence_reference,
        EvidenceReference::from_bytes([42; 32])
    );
    ensure_eq!(
        hold_item.classification,
        Classification::Excluded(ExclusionReason::LegalHold)
    );
    ensure_eq!(hold_item.amount_basis, AmountBasis::Absent);
    ensure_eq!(hold_item.amount, None);
    ensure_eq!(hold_item.remediation, None);
    ensure_eq!(
        recovered.savings_csv,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
        )
    );
    Ok(())
}

#[test]
fn three_gib_warm_tier_is_explicitly_unpriced_at_publication_boundary() -> TestResult {
    let key = resource_key("three-gib-unpriced")?;
    let mut observation = warm(&key);
    observation.evidence = WarmTierEvidence::Standard {
        tier_bytes: 3 * GIB,
    };
    observation.lookback_days = WARM_TIER_AGE_DAYS;

    let publication = publish(std::slice::from_ref(&observation), &publish_policy())?;
    assert_only(
        &publication,
        &observation,
        Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
        None,
        AmountBasis::Absent,
    )?;
    let item = publication.items.first().ok_or("missing Backup item")?;
    ensure_eq!(item.policy.aws_source, "aws.backup.describe_recovery_point");
    ensure!(
        item.policy
            .rate_units
            .contains("no mapped AWS Backup offer")
    );
    ensure_eq!(item.remediation, None);
    ensure_eq!(item.amount_basis, AmountBasis::Absent);
    ensure_eq!(publication.savings_csv, expected_csv(None));
    Ok(())
}

#[test]
fn public_warm_observation_threshold_is_exact_on_both_sides() -> TestResult {
    let key = resource_key("warm-observation-threshold")?;
    let mut observation = warm(&key);

    observation.lookback_days = WARM_TIER_AGE_DAYS - 1;
    let below = publish(std::slice::from_ref(&observation), &publish_policy())?;
    assert_only(
        &below,
        &observation,
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
        None,
        AmountBasis::Absent,
    )?;

    observation.lookback_days = WARM_TIER_AGE_DAYS;
    let at_threshold = publish(std::slice::from_ref(&observation), &publish_policy())?;
    assert_only(
        &at_threshold,
        &observation,
        Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
        None,
        AmountBasis::Absent,
    )?;

    observation.lookback_days = WARM_TIER_AGE_DAYS + 1;
    let above = publish(std::slice::from_ref(&observation), &publish_policy())?;
    assert_only(
        &above,
        &observation,
        Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
        None,
        AmountBasis::Absent,
    )?;
    Ok(())
}

#[test]
fn missing_evidence_and_active_counterexamples_do_not_reuse_success() -> TestResult {
    let key = resource_key("adverse-recovery-point")?;
    let valid = warm(&key);
    let accepted = publish(std::slice::from_ref(&valid), &publish_policy())?;
    ensure_eq!(accepted.items.len(), 1);

    let rejected = publish(std::slice::from_ref(&valid), &publish_policy())?;
    assert_only(
        &rejected,
        &valid,
        Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
        None,
        AmountBasis::Absent,
    )?;

    let mut hygiene_only = valid;
    hygiene_only.evidence = WarmTierEvidence::ColdConfigured;
    let resolved_rejected = publish(std::slice::from_ref(&hygiene_only), &publish_policy())?;
    assert_only(
        &resolved_rejected,
        &hygiene_only,
        Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        None,
        AmountBasis::Absent,
    )?;

    for evidence in [WarmTierEvidence::Missing, WarmTierEvidence::Partial] {
        let mut incomplete = valid;
        incomplete.evidence = evidence;
        let resolved_rejected = publish(std::slice::from_ref(&incomplete), &publish_policy())?;
        assert_only(
            &resolved_rejected,
            &incomplete,
            Classification::NotAssessed(NotAssessedReason::MissingTierEvidence),
            None,
            AmountBasis::Absent,
        )?;
    }

    let mut missing_window = valid;
    missing_window.lookback_days = 0;
    let resolved_rejected = publish(std::slice::from_ref(&missing_window), &publish_policy())?;
    assert_only(
        &resolved_rejected,
        &missing_window,
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
        None,
        AmountBasis::Absent,
    )?;

    let mut missing_source = valid;
    missing_source.source = b"";
    ensure!(matches!(
        publish(std::slice::from_ref(&missing_source), &publish_policy()),
        Err(PublishError::EvidenceSourceMismatch)
    ));

    let mut wrong_source = valid;
    wrong_source.source = HOLD_SOURCE;
    ensure!(matches!(
        publish(std::slice::from_ref(&wrong_source), &publish_policy()),
        Err(PublishError::EvidenceSourceMismatch)
    ));

    let hold_key = resource_key("temporary-hold")?;
    let mut missing_hold_source = legal_hold(&hold_key);
    missing_hold_source.source = WARM_SOURCE;
    ensure!(matches!(
        publish(
            std::slice::from_ref(&missing_hold_source),
            &publish_policy()
        ),
        Err(PublishError::EvidenceSourceMismatch)
    ));

    let mut missing_scope = valid;
    missing_scope.scope = None;
    ensure!(matches!(
        publish(std::slice::from_ref(&missing_scope), &publish_policy()),
        Err(PublishError::MissingDependencyScope)
    ));

    let mut counterexample = valid;
    counterexample.evidence = WarmTierEvidence::NoColdTransition;
    counterexample.lookback_days = WARM_TIER_AGE_DAYS - 1;
    let resolved_rejected = publish(std::slice::from_ref(&counterexample), &publish_policy())?;
    ensure!(resolved_rejected.items.is_empty());
    ensure_eq!(resolved_rejected.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = publish(std::slice::from_ref(&valid), &publish_policy())?;
    ensure_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn protections_block_warm_pricing_and_cleanup_for_both_ids() -> TestResult {
    let warm_key = resource_key("protected-warm-point")?;
    let hold_key = resource_key("protected-hold-point")?;
    for (protection, expected) in [
        (Protection::VaultLock, ExclusionReason::VaultLock),
        (
            Protection::RetentionActive,
            ExclusionReason::RetentionActive,
        ),
        (Protection::LegalHold, ExclusionReason::LegalHold),
    ] {
        let mut observation = warm(&warm_key);
        observation.protection = protection;
        let publication = publish(std::slice::from_ref(&observation), &publish_policy())?;
        assert_only(
            &publication,
            &observation,
            Classification::Excluded(expected),
            None,
            AmountBasis::Absent,
        )?;
        ensure_eq!(
            publication
                .items
                .first()
                .ok_or("missing Backup item")?
                .remediation,
            None
        );
    }

    let eligible_cleanup = legal_hold(&hold_key);
    let publication = publish(std::slice::from_ref(&eligible_cleanup), &publish_policy())?;
    assert_only(
        &publication,
        &eligible_cleanup,
        Classification::Excluded(ExclusionReason::LegalHold),
        None,
        AmountBasis::Absent,
    )?;
    ensure_eq!(
        publication
            .items
            .first()
            .ok_or("missing Backup item")?
            .remediation,
        None
    );

    let mut hold_without_eligibility = eligible_cleanup;
    hold_without_eligibility.protection = Protection::LegalHold;
    let next_publication = publish(
        std::slice::from_ref(&hold_without_eligibility),
        &publish_policy(),
    )?;
    assert_only(
        &next_publication,
        &hold_without_eligibility,
        Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility),
        None,
        AmountBasis::Absent,
    )?;
    for mut observation in [warm(&warm_key), legal_hold(&hold_key)] {
        observation.protection = Protection::Unknown;
        let resolved_publication = publish(std::slice::from_ref(&observation), &publish_policy())?;
        assert_only(
            &resolved_publication,
            &observation,
            Classification::NotAssessed(NotAssessedReason::UnknownProtection),
            None,
            AmountBasis::Absent,
        )?;
    }
    Ok(())
}

#[test]
fn missing_tier_subject_is_not_priced_even_when_quantity_is_reported_separately() -> TestResult {
    let _positive_size_not_warm_quantity = 90 * GIB;
    let key = resource_key("missing-tier-subject")?;
    let observation = observation(
        &key,
        CheckId::UnneededWarmTier,
        WarmTierEvidence::MissingTierSubject,
        Protection::Released,
    );
    let publication = publish(std::slice::from_ref(&observation), &publish_policy())?;
    assert_only(
        &publication,
        &observation,
        Classification::NotAssessed(NotAssessedReason::MissingTierEvidence),
        None,
        AmountBasis::Absent,
    )?;
    Ok(())
}

#[test]
fn unavailable_backup_pricing_never_publishes_a_scalar_savings_claim() -> TestResult {
    let key = resource_key("unpriced-recovery-point")?;
    for tier_bytes in [GIB, 100 * GIB, i128::MAX] {
        let observation = observation(
            &key,
            CheckId::UnneededWarmTier,
            WarmTierEvidence::Standard { tier_bytes },
            Protection::Released,
        );
        let publication = publish(&[observation, observation], &publish_policy())?;
        assert_only(
            &publication,
            &observation,
            Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
            None,
            AmountBasis::Absent,
        )?;
    }
    Ok(())
}

#[test]
fn legal_hold_without_cleanup_eligibility_is_not_a_cleanup_exclusion() -> TestResult {
    let key = resource_key("held-with-active-retention")?;
    let mut observation = legal_hold(&key);
    observation.protection = Protection::LegalHoldWithActiveRetention;
    let publication = publish(std::slice::from_ref(&observation), &publish_policy())?;
    ensure!(publication.items.is_empty());
    ensure_eq!(publication.savings_csv, SAVINGS_CSV_HEADER);

    observation.protection = Protection::LegalHold;
    let resolved_publication = publish(std::slice::from_ref(&observation), &publish_policy())?;
    assert_only(
        &resolved_publication,
        &observation,
        Classification::NotAssessed(NotAssessedReason::MissingCleanupEligibility),
        None,
        AmountBasis::Absent,
    )?;
    ensure_eq!(
        resolved_publication
            .items
            .first()
            .ok_or("missing Backup item")?
            .remediation,
        None
    );
    Ok(())
}

#[test]
fn duplicate_evidence_is_isolated_per_subject_and_policy_id() -> TestResult {
    let key = resource_key("shared-recovery-point")?;
    let warm = warm(&key);
    let hold = legal_hold(&key);
    let publication = publish(&[warm, warm, hold, hold], &publish_policy())?;
    ensure_eq!(publication.items.len(), 2);
    let warm_item = publication.items.first().ok_or("missing warm-tier item")?;
    let hold_item = publication.items.get(1).ok_or("missing legal-hold item")?;
    ensure_eq!(warm_item.check, CheckId::UnneededWarmTier);
    ensure_eq!(hold_item.check, CheckId::LegalHoldExcludedCleanup);
    ensure_ne!(warm_item.stable_id, hold_item.stable_id);
    ensure!(publication.items.iter().all(|item| item.subject == &key));
    ensure_eq!(
        publication.savings_csv,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
        )
    );
    Ok(())
}

#[test]
fn cross_account_identity_collision_preserves_binding_through_recovery() -> TestResult {
    let first_key = resource_key("cross-account-shared")?;
    let mut second_key = resource_key("cross-account-shared")?;
    second_key.account = AccountId::parse("210987654321")?;
    let first = warm(&first_key);
    let mut second = warm(&second_key);
    second.scope = Some(b"aws/210987654321");

    let accepted = publish(&[first, second], &publish_policy())?;
    ensure_eq!(accepted.items.len(), 2);
    let first_item = accepted.items.first().ok_or("missing first account item")?;
    let second_item = accepted.items.get(1).ok_or("missing second account item")?;
    ensure_eq!(first_item.stable_id, second_item.stable_id);
    ensure_eq!(first_item.subject, &first_key);
    ensure_eq!(second_item.subject, &second_key);
    ensure_eq!(
        first_item.classification,
        Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable)
    );
    ensure_eq!(
        second_item.classification,
        Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable)
    );
    ensure_eq!(first_item.amount, None);
    ensure_eq!(second_item.amount, None);
    ensure_eq!(
        accepted.savings_csv,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n210987654321,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
        )
    );

    let mut rejected = second;
    rejected.scope = None;
    ensure!(matches!(
        publish(&[first, rejected], &publish_policy()),
        Err(PublishError::MissingDependencyScope)
    ));
    let recovered = publish(&[first, second], &publish_policy())?;
    ensure_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn foreign_finding_identity_is_rejected_not_silently_projected() -> TestResult {
    let key = resource_key("duplicate-recovery-point")?;
    let accepted = warm(&key);
    let mut foreign = accepted;
    foreign.evidence_reference = EvidenceReference::from_bytes([99; 32]);
    ensure!(matches!(
        publish(&[accepted, foreign], &publish_policy()),
        Err(PublishError::ConflictingDuplicate)
    ));
    Ok(())
}

#[test]
fn wrong_kind_and_released_hold_are_active_counterexamples() -> TestResult {
    let mut key = resource_key("wrong-kind")?;
    key.kind = Kind::parse("AWS::Backup::BackupPlan")?;
    let wrong_kind = warm(&key);
    let publication = publish(std::slice::from_ref(&wrong_kind), &publish_policy())?;
    ensure!(publication.items.is_empty());
    ensure_eq!(publication.savings_csv, SAVINGS_CSV_HEADER);

    let resolved_key = resource_key("released-hold")?;
    let valid = legal_hold(&resolved_key);
    let successful = publish(std::slice::from_ref(&valid), &publish_policy())?;
    assert_only(
        &successful,
        &valid,
        Classification::Excluded(ExclusionReason::LegalHold),
        None,
        AmountBasis::Absent,
    )?;

    let mut released = valid;
    released.protection = Protection::Released;
    let resolved_publication = publish(std::slice::from_ref(&released), &publish_policy())?;
    ensure!(resolved_publication.items.is_empty());
    ensure_eq!(resolved_publication.savings_csv, SAVINGS_CSV_HEADER);

    let recovered = publish(std::slice::from_ref(&valid), &publish_policy())?;
    ensure_eq!(recovered, successful);
    Ok(())
}

#[test]
fn foreign_account_scope_is_rejected_for_both_backup_checks() -> TestResult {
    let key = resource_key("scope-mismatch")?;
    for check in [CheckId::UnneededWarmTier, CheckId::LegalHoldExcludedCleanup] {
        let mut evidence = if check == CheckId::UnneededWarmTier {
            warm(&key)
        } else {
            legal_hold(&key)
        };
        evidence.scope = Some(b"aws/210987654321");
        ensure!(matches!(
            publish(std::slice::from_ref(&evidence), &publish_policy()),
            Err(PublishError::DependencyScopeMismatch)
        ));
    }
    Ok(())
}

#[test]
fn policy_table_specifies_sources_units_thresholds_and_remediation() -> TestResult {
    ensure_eq!(POLICIES.len(), 2);
    let warm = POLICIES.first().ok_or("missing warm policy")?;
    let warm_id = CheckId::UnneededWarmTier.as_str();
    let hold_id = CheckId::LegalHoldExcludedCleanup.as_str();
    ensure_ne!(warm_id, hold_id);
    let hold = POLICIES.get(1).ok_or("missing legal-hold policy")?;
    ensure_eq!(warm.check, CheckId::UnneededWarmTier);
    ensure_eq!(hold.check, CheckId::LegalHoldExcludedCleanup);
    ensure_eq!(warm.aws_source.as_bytes(), WARM_SOURCE);
    for policy in POLICIES {
        ensure_eq!(policy.eligible_kind, "AWS::Backup::RecoveryPoint");
        ensure!(policy.aws_source.contains("describe_recovery_point"));
        ensure!(!policy.evidenced_signal.is_empty());
        ensure!(!policy.quantity_units.is_empty());
        ensure!(!policy.exclusions.is_empty());
        ensure!(!policy.remediation.is_empty());
    }
    ensure_eq!(warm.quantity_units, "bytes");
    ensure!(warm.rate_units.contains("bytes per GiB-month"));
    ensure!(warm.rate_units.contains("not priced"));
    ensure!(warm.rate_units.contains("no mapped AWS Backup offer"));
    ensure!(
        warm.rate_units
            .contains("scoped USD rate or effective date")
    );
    ensure_eq!(warm.threshold_minor_units, Some(100));
    ensure_eq!(warm.lookback_days, Some(90));
    ensure!(warm.evidenced_signal.contains("BackupSizeInBytes"));
    ensure!(warm.evidenced_signal.contains("cold-transition"));
    ensure!(warm.exclusions.contains("legal hold"));
    ensure!(warm.remediation.contains("transition"));
    ensure_eq!(warm.aws_source, "aws.backup.describe_recovery_point");
    ensure!(warm.evidenced_signal.contains("90 days observed"));
    ensure_eq!(hold.aws_source.as_bytes(), HOLD_SOURCE);
    ensure_eq!(
        HOLD_SOURCE,
        b"aws.backup.describe_recovery_point+aws.backup.get_legal_hold"
    );
    ensure!(hold.evidenced_signal.contains("active LegalHoldStatus"));
    ensure_eq!(hold.threshold_minor_units, None);
    ensure_eq!(hold.lookback_days, None);
    ensure!(hold.aws_source.contains("get_legal_hold"));
    ensure!(hold.evidenced_signal.contains("otherwise cleanup-eligible"));
    ensure!(hold.evidenced_signal.contains("LegalHoldStatus"));
    ensure_eq!(
        hold.rate_units,
        "not applicable; no billing quantity is inferred"
    );
    ensure!(hold.remediation.contains("none"));
    Ok(())
}

#[test]
fn publish_honours_caller_redaction_policy_for_account_and_resource() -> TestResult {
    let key = resource_key("redacted-recovery-point")?;
    let observation = warm(&key);
    let accounts = [key.account.clone()];
    let resources = [key.id.clone()];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let publication = publish(std::slice::from_ref(&observation), &policy)?;
    ensure_eq!(
        publication.savings_csv,
        format!("{SAVINGS_CSV_HEADER},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    ensure!(!publication.savings_csv.contains("123456789012"));
    ensure_eq!(publication.items.len(), 1);

    let visible_accounts: [AccountId; 0] = [];
    let visible_resources: [ResourceId; 0] = [];
    let visible_contacts: [&str; 0] = [];
    let no_consent = RedactionPolicy::new(&visible_accounts, &visible_resources, &visible_contacts);
    let unredacted = publish(std::slice::from_ref(&observation), &no_consent)?;
    ensure_eq!(
        unredacted.savings_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let consented = publish(std::slice::from_ref(&observation), &publish_policy())?;
    ensure_eq!(consented.savings_csv, expected_csv(None));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        max_shrink_iters: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xB0AC_0401),
        ..ProptestConfig::default()
    })]

    #[test]
    fn both_backup_policy_ids_reject_prefix_and_recover_atomically(
        identity in 0_u8..=31,
        hold_first in any::<bool>(),
    ) {
        let warm_id = format!("property-recovery-{identity:02}-warm");
        let hold_id = format!("property-recovery-{identity:02}-hold");
        let warm_key = resource_key(&warm_id)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let hold_key = resource_key(&hold_id)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let warm_observation = warm(&warm_key);
        let hold_observation = legal_hold(&hold_key);
        let (first, second) = if hold_first {
            (hold_observation, warm_observation)
        } else {
            (warm_observation, hold_observation)
        };
        let mut rejected_second = second;
        rejected_second.scope = None;

        prop_assert!(matches!(
            publish(&[first, rejected_second], &publish_policy()),
            Err(PublishError::MissingDependencyScope)
        ));

        let recovered = publish(&[first, second], &publish_policy())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(recovered.items.len(), 2);
        let expected = if hold_first {
            [
                (
                    CheckId::LegalHoldExcludedCleanup,
                    &hold_key,
                    EvidenceReference::from_bytes([42; 32]),
                    Classification::Excluded(ExclusionReason::LegalHold),
                ),
                (
                    CheckId::UnneededWarmTier,
                    &warm_key,
                    EvidenceReference::from_bytes([41; 32]),
                    Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
                ),
            ]
        } else {
            [
                (
                    CheckId::UnneededWarmTier,
                    &warm_key,
                    EvidenceReference::from_bytes([41; 32]),
                    Classification::NotAssessed(NotAssessedReason::PriceOfferUnavailable),
                ),
                (
                    CheckId::LegalHoldExcludedCleanup,
                    &hold_key,
                    EvidenceReference::from_bytes([42; 32]),
                    Classification::Excluded(ExclusionReason::LegalHold),
                ),
            ]
        };
        for (item, (check, key, evidence, classification))
            in recovered.items.iter().zip(expected)
        {
            prop_assert_eq!(item.check, check);
            prop_assert_eq!(item.subject, key);
            prop_assert_eq!(item.evidence_reference, evidence);
            prop_assert_eq!(item.classification, classification);
            prop_assert_eq!(item.amount_basis, AmountBasis::Absent);
            prop_assert_eq!(item.amount.as_deref(), None);
            prop_assert_eq!(item.remediation, None);
        }
        let expected_csv = format!(
            "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
        );
        prop_assert_eq!(recovered.savings_csv, expected_csv);
    }
}
