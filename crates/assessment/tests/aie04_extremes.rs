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

use inventory_assessment::evidence::e04::{
    AgeEvidence, AgePolicy, FindingReason, FindingStatus, ReasonCategory, ResourceEligibility,
    ResourceInput, ScopeEvidence, SuppressionAllowance, TagEvidence, compile_intake,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ScopeOutcome,
    ServiceId, Tag, TagCoverage, TagObservation,
};

const UTC_DAY_MS: i64 = 86_400_000;

fn resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid test account"),
        region: Region::parse("us-east-1").expect("valid test region"),
        kind: Kind::parse("aws::ec2::instance").expect("valid test resource type"),
        id: ResourceId::parse("i-1234567890abcdef0").expect("valid test resource id"),
    }
}

fn scope() -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").expect("valid test account"),
        Region::parse("us-east-1").expect("valid test region"),
        ServiceId::parse("ec2").expect("valid test service"),
        OperationId::parse("DescribeInstances").expect("valid test operation"),
        None,
    )
    .expect("valid test scope")
}

fn input<'a>(
    key: &'a ResourceKey,
    source: &'a ScopeKey,
    created_at_ms: Option<i64>,
    evaluated_at_ms: i64,
    tags: TagEvidence<'a>,
) -> ResourceInput<'a> {
    ResourceInput {
        key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms,
            evaluated_at_ms,
        },
        source_scope: source,
        tags,
        absence: None,
        maximum_field_age_ms: inventory_assessment::evidence::e01::DEFAULT_MAX_FIELD_AGE_MS,
    }
}

#[test]
fn default_minimum_age_uses_elapsed_time_across_utc_midnight_and_missing_input_stays_held() {
    let key = resource();
    let source = scope();
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let policy = AgePolicy::default();
    let created_at_ms = UTC_DAY_MS - 1;
    let midnight_ms = UTC_DAY_MS;

    assert_eq!(policy.minimum_age_ms(), UTC_DAY_MS as u64);
    let before_threshold = compile_intake(
        policy,
        &[input(
            &key,
            &source,
            Some(created_at_ms),
            midnight_ms,
            TagEvidence::NotApplicable,
        )],
        &[],
        &[],
        &scopes,
    )
    .expect("valid intake immediately after UTC midnight");
    assert_eq!(
        before_threshold
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Held,
            FindingReason::Age(inventory_assessment::evidence::e04::HoldReason::WithinGracePeriod)
        ))
    );
    assert_eq!(
        before_threshold.reason_count_by_category(ReasonCategory::Age, "within_grace_period"),
        Some(1)
    );

    let exact_threshold_ms = created_at_ms + UTC_DAY_MS;
    let accepted = compile_intake(
        policy,
        &[input(
            &key,
            &source,
            Some(created_at_ms),
            exact_threshold_ms,
            TagEvidence::NotApplicable,
        )],
        &[],
        &[],
        &scopes,
    )
    .expect("valid intake at the exact minimum age");
    assert_eq!(
        accepted
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );

    let missing_timestamp = compile_intake(
        policy,
        &[input(
            &key,
            &source,
            None,
            exact_threshold_ms,
            TagEvidence::NotApplicable,
        )],
        &[],
        &[],
        &scopes,
    )
    .expect("missing creation time remains an explicit hold");
    assert_eq!(
        missing_timestamp
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Held,
            FindingReason::Age(inventory_assessment::evidence::e04::HoldReason::MissingTimestamp)
        ))
    );
    assert_eq!(missing_timestamp.reason_count("missing_timestamp"), Some(1));
}

#[test]
fn replaying_the_same_suppressed_input_with_mixed_age_policies_recomputes_reason_counts() {
    let key = resource();
    let source = scope();
    let observation = TagObservation::new(
        key.clone(),
        TagCoverage::Complete,
        vec![Tag::new("inventory:suppress", "approved").expect("valid test tag")],
    )
    .expect("valid test tag observation");
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let evaluated_at_ms = UTC_DAY_MS;
    let resource = input(
        &key,
        &source,
        Some(evaluated_at_ms - 500),
        evaluated_at_ms,
        TagEvidence::Observed(&observation),
    );
    let allowances = [SuppressionAllowance {
        tag_key: "inventory:suppress",
        tag_value: "approved",
        reason: "maintenance window",
        expires_at_ms: Some(evaluated_at_ms + 1),
    }];

    let strict = compile_intake(AgePolicy::default(), &[resource], &[], &allowances, &scopes)
        .expect("strict-policy intake");
    assert_eq!(
        strict
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Held,
            FindingReason::Age(inventory_assessment::evidence::e04::HoldReason::WithinGracePeriod)
        ))
    );
    assert_eq!(
        strict.reason_count_by_category(ReasonCategory::Age, "within_grace_period"),
        Some(1)
    );
    assert_eq!(
        strict.reason_count_by_category(ReasonCategory::Suppression, "maintenance window"),
        None
    );

    let relaxed = compile_intake(
        AgePolicy::new(0).expect("valid zero-age policy"),
        &[resource],
        &[],
        &allowances,
        &scopes,
    )
    .expect("zero-age intake");
    assert_eq!(
        relaxed
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Suppressed,
            FindingReason::Suppression("maintenance window")
        ))
    );
    assert_eq!(
        relaxed.reason_count_by_category(ReasonCategory::Age, "within_grace_period"),
        None
    );
    assert_eq!(
        relaxed.reason_count_by_category(ReasonCategory::Suppression, "maintenance window"),
        Some(1)
    );

    let expiry_boundary_input = ResourceInput {
        age: AgeEvidence {
            created_at_ms: Some(evaluated_at_ms - 500),
            evaluated_at_ms: evaluated_at_ms + 1,
        },
        ..resource
    };
    let expiry_boundary = compile_intake(
        AgePolicy::new(0).expect("valid zero-age policy"),
        &[expiry_boundary_input],
        &[],
        &allowances,
        &scopes,
    )
    .expect("expiry is applied exactly at the UTC boundary");
    assert_eq!(
        expiry_boundary
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::SelectedEligible,
            FindingReason::SuppressionExpired
        ))
    );
    assert_eq!(
        expiry_boundary
            .reason_count_by_category(ReasonCategory::SuppressionExpiry, "suppression_expired"),
        Some(1)
    );
    assert_eq!(
        expiry_boundary.reason_count_by_category(ReasonCategory::Suppression, "maintenance window"),
        None
    );

    let strict_replay =
        compile_intake(AgePolicy::default(), &[resource], &[], &allowances, &scopes)
            .expect("replayed strict-policy intake");
    assert_eq!(strict_replay, strict);
}
