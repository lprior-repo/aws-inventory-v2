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
    AgeDecision, AgeEvidence, AgePolicy, ExcludedResource, FindingReason, FindingStatus,
    ResourceEligibility, ResourceInput, ScopeEvidence, ScopeStatus, SuppressionAllowance,
    TagEvidence, check_age, compile_intake,
};
use inventory_core::{
    inventory::{
        AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
        ScopeOutcome, ServiceId, Tag, TagCoverage, TagObservation, TagSource,
    },
    record::{FieldId, Key, Record, Time, Value},
};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn resource(id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid test account"),
        region: Region::parse("us-east-1").expect("valid test region"),
        kind: Kind::parse("aws::ec2::instance").expect("valid test resource type"),
        id: ResourceId::parse(id).expect("valid test resource id"),
    }
}

fn scope(operation: &str) -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").expect("valid test account"),
        Region::parse("us-east-1").expect("valid test region"),
        ServiceId::parse("ec2").expect("valid test service"),
        OperationId::parse(operation).expect("valid test operation"),
        None,
    )
    .expect("valid test scope")
}

fn tags(key: &ResourceKey, coverage: TagCoverage, values: Vec<Tag>) -> TagObservation {
    TagObservation::new(key.clone(), coverage, values).expect("valid test tags")
}

fn other_account_resource(id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("210987654321").expect("valid test account"),
        region: Region::parse("us-east-1").expect("valid test region"),
        kind: Kind::parse("aws::ec2::instance").expect("valid test resource type"),
        id: ResourceId::parse(id).expect("valid test resource id"),
    }
}

fn input<'a>(
    key: &'a ResourceKey,
    source: &'a ScopeKey,
    created_at_ms: Option<i64>,
    eligibility: ResourceEligibility,
    tag_evidence: Option<&'a TagObservation>,
) -> ResourceInput<'a> {
    ResourceInput {
        key,
        eligibility,
        age: AgeEvidence {
            created_at_ms,
            evaluated_at_ms: 100_000_000,
        },
        source_scope: source,
        tags: tag_evidence.map_or(TagEvidence::NotApplicable, TagEvidence::Observed),
        absence: None,
        maximum_field_age_ms: inventory_assessment::evidence::e01::DEFAULT_MAX_FIELD_AGE_MS,
    }
}

#[test]
fn typed_creation_timestamp_is_converted_to_epoch_milliseconds() {
    let field = FieldId::new(1).expect("valid field");
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(field),
        Value::Time(Time::new(123, 456_789_000).expect("valid time")),
    )])))
    .expect("valid record");
    assert_eq!(
        inventory_assessment::evidence::e04::read_creation_time(&record, field),
        Ok(Some(EpochMillis::new(123_457).expect("valid epoch")))
    );
}

#[test]
fn intake_never_selects_a_fraction_of_a_millisecond_early() {
    use inventory_assessment::evidence::e04::{IntakeError, read_creation_time};
    let field = FieldId::new(1).expect("valid field");
    let read = |seconds, nanos| {
        let record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(field),
            Value::Time(Time::new(seconds, nanos).expect("valid timestamp")),
        )])))
        .expect("valid record");
        read_creation_time(&record, field)
    };
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let policy = AgePolicy::new(1_000).expect("valid policy");
    for (seconds, nanos, expected) in [
        (0, 999_999_999, FindingStatus::SelectedEligible),
        (1, 0, FindingStatus::SelectedEligible),
        (1, 1, FindingStatus::Held),
    ] {
        let created = read(seconds, nanos)
            .expect("valid creation")
            .expect("present");
        let mut row = input(
            &key,
            &source,
            Some(created.value()),
            ResourceEligibility::Eligible,
            None,
        );
        row.age.evaluated_at_ms = 2_000;
        let rows = [row];
        let plan = compile_intake(policy, &rows, &[], &[], &scopes).expect("valid intake");
        assert_eq!(
            plan.finding_for(&key).map(|item| item.status),
            Some(expected)
        );
    }
    assert_eq!(read(-1, 999_999_999), Err(IntakeError::InvalidTagEvidence));
    assert_eq!(
        read(i64::MAX / 1_000, 807_000_001),
        Err(IntakeError::InvalidTagEvidence)
    );
}

#[test]
fn absent_creation_field_remains_missing_evidence() {
    let field = FieldId::new(1).expect("valid field");
    let record = Record::encode(&Value::Map(BTreeMap::new())).expect("valid empty record");
    assert_eq!(
        inventory_assessment::evidence::e04::read_creation_time(&record, field),
        Ok(None)
    );
    assert_eq!(
        check_age(
            AgePolicy::new(0).expect("zero grace policy"),
            AgeEvidence {
                created_at_ms: None,
                evaluated_at_ms: 0
            }
        ),
        AgeDecision::Held {
            reason: inventory_assessment::evidence::e04::HoldReason::MissingTimestamp
        }
    );
}

#[test]
fn recent_resources_are_held_and_exact_minimum_age_is_accepted() {
    let policy = AgePolicy::new(1_000).expect("valid policy");
    assert_eq!(
        check_age(
            policy,
            AgeEvidence {
                created_at_ms: Some(1_000),
                evaluated_at_ms: 1_999
            }
        ),
        AgeDecision::Held {
            reason: inventory_assessment::evidence::e04::HoldReason::WithinGracePeriod
        }
    );
    assert_eq!(
        check_age(
            policy,
            AgeEvidence {
                created_at_ms: Some(1_000),
                evaluated_at_ms: 2_000
            }
        ),
        AgeDecision::Eligible {
            created_at_ms: 1_000,
            evaluated_at_ms: 2_000
        }
    );
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let recent = [ResourceInput {
        key: &key,
        eligibility: ResourceEligibility::Eligible,
        age: AgeEvidence {
            created_at_ms: Some(99_999_001),
            evaluated_at_ms: 100_000_000,
        },
        source_scope: &source,
        tags: TagEvidence::NotApplicable,
        absence: None,
        maximum_field_age_ms: inventory_assessment::evidence::e01::DEFAULT_MAX_FIELD_AGE_MS,
    }];
    let exact = [ResourceInput {
        age: AgeEvidence {
            created_at_ms: Some(99_999_000),
            evaluated_at_ms: 100_000_000,
        },
        ..recent[0]
    }];
    let held = compile_intake(policy, &recent, &[], &[], &scopes).expect("valid recent resource");
    let accepted =
        compile_intake(policy, &exact, &[], &[], &scopes).expect("valid threshold resource");
    assert_eq!(
        held.finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Held,
            FindingReason::Age(inventory_assessment::evidence::e04::HoldReason::WithinGracePeriod)
        ))
    );
    assert_eq!(
        held.finding_for(&key).map(|finding| finding.eligibility),
        Some(ResourceEligibility::Eligible)
    );
    assert_eq!(
        accepted
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );
    assert_eq!(
        accepted
            .finding_for(&key)
            .map(|finding| finding.eligibility),
        Some(ResourceEligibility::Eligible)
    );
}

#[test]
fn maximum_supported_age_policy_is_inclusive() {
    let maximum = inventory_assessment::evidence::e04::MAX_AGE_WINDOW_MS;
    let policy = AgePolicy::new(maximum).expect("maximum policy is valid");
    assert_eq!(
        check_age(
            policy,
            AgeEvidence {
                created_at_ms: Some(0),
                evaluated_at_ms: i64::try_from(maximum).expect("maximum age window fits in i64")
            }
        ),
        AgeDecision::Eligible {
            created_at_ms: 0,
            evaluated_at_ms: i64::try_from(maximum).expect("maximum age window fits in i64")
        }
    );
    assert_eq!(
        AgePolicy::new(maximum + 1),
        Err(inventory_assessment::evidence::e04::IntakeError::InvalidAgePolicy)
    );
}

#[test]
fn recent_creation_remains_held_across_repeated_intake() {
    let policy = AgePolicy::new(1_000).expect("valid policy");
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let recent = [input(
        &key,
        &source,
        Some(99_999_001),
        ResourceEligibility::Default,
        None,
    )];
    let first = compile_intake(policy, &recent, &[], &[], &scopes).expect("valid recent input");
    let repeated = compile_intake(policy, &recent, &[], &[], &scopes).expect("repeated input");
    assert_eq!(first, repeated);
    assert_eq!(first.findings().len(), 1);
    assert_eq!(
        first.finding_for(&key).map(|finding| (
            finding.eligibility,
            finding.status,
            finding.reason
        )),
        Some((
            ResourceEligibility::Default,
            FindingStatus::Held,
            FindingReason::Age(inventory_assessment::evidence::e04::HoldReason::WithinGracePeriod)
        ))
    );
}

#[test]
fn reason_labels_are_counted_separately_by_category() {
    use inventory_assessment::evidence::e04::ReasonCategory;

    let excluded_key = resource("i-1234567890abcdef0");
    let held_key = resource("i-abcdef01234567890");
    let source = scope("DescribeInstances");
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let resources = [
        input(
            &excluded_key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        ),
        input(&held_key, &source, None, ResourceEligibility::Default, None),
    ];
    let exclusions = [ExcludedResource {
        key: &excluded_key,
        reason: "missing_timestamp",
    }];
    let plan = compile_intake(
        AgePolicy::new(0).expect("valid policy"),
        &resources,
        &exclusions,
        &[],
        &scopes,
    )
    .expect("valid intake");
    assert_eq!(
        plan.reason_count_by_category(ReasonCategory::Exclusion, "missing_timestamp"),
        Some(1)
    );
    assert_eq!(
        plan.reason_count_by_category(ReasonCategory::Age, "missing_timestamp"),
        Some(1)
    );
    assert_eq!(plan.reason_count("missing_timestamp"), Some(2));
}

#[test]
fn multibyte_suppression_tag_limits_match_inventory_character_limits() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let tag_key = "é".repeat(65);
    let tag_value = "✓".repeat(130);
    let observed = tags(
        &key,
        TagCoverage::Complete,
        vec![Tag::new(tag_key.clone(), tag_value.clone()).expect("valid multibyte tag")],
    );
    let allowlist = [SuppressionAllowance {
        tag_key: &tag_key,
        tag_value: &tag_value,
        reason: "multibyte approved suppression",
        expires_at_ms: None,
    }];
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let plan = compile_intake(
        AgePolicy::new(0).expect("valid policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&observed),
        )],
        &[],
        &allowlist,
        &scopes,
    )
    .expect("character-count-valid suppression key and value");
    assert_eq!(
        plan.finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Suppressed,
            FindingReason::Suppression("multibyte approved suppression")
        ))
    );
}

#[test]
fn a_missing_timestamp_after_an_accepted_resource_is_held_without_stale_success() {
    let policy = AgePolicy::new(1_000).expect("valid policy");
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let accepted = compile_intake(
        policy,
        &[input(
            &key,
            &source,
            Some(99_999_000),
            ResourceEligibility::Eligible,
            None,
        )],
        &[],
        &[],
        &scopes,
    )
    .expect("accepted intake");
    assert_eq!(
        accepted.finding_for(&key).map(|finding| finding.status),
        Some(FindingStatus::SelectedEligible)
    );
    assert_eq!(accepted.findings().len(), 1);
    let adverse = compile_intake(
        policy,
        &[input(
            &key,
            &source,
            None,
            ResourceEligibility::Eligible,
            None,
        )],
        &[],
        &[],
        &scopes,
    )
    .expect("missing timestamp is represented as held");
    assert_eq!(
        adverse
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Held,
            FindingReason::Age(inventory_assessment::evidence::e04::HoldReason::MissingTimestamp)
        ))
    );
    assert_eq!(adverse.reason_count("missing_timestamp"), Some(1));
    assert_eq!(
        check_age(
            policy,
            AgeEvidence {
                created_at_ms: Some(1_000),
                evaluated_at_ms: 2_000
            }
        ),
        AgeDecision::Eligible {
            created_at_ms: 1_000,
            evaluated_at_ms: 2_000
        }
    );
    assert_eq!(
        check_age(
            policy,
            AgeEvidence {
                created_at_ms: None,
                evaluated_at_ms: 2_000
            }
        ),
        AgeDecision::Held {
            reason: inventory_assessment::evidence::e04::HoldReason::MissingTimestamp
        }
    );
    assert_eq!(
        check_age(
            policy,
            AgeEvidence {
                created_at_ms: Some(-1),
                evaluated_at_ms: 2_000
            }
        ),
        AgeDecision::Held {
            reason: inventory_assessment::evidence::e04::HoldReason::InvalidTimestamp
        }
    );
    assert_eq!(
        check_age(
            policy,
            AgeEvidence {
                created_at_ms: Some(2_001),
                evaluated_at_ms: 2_000
            }
        ),
        AgeDecision::Held {
            reason: inventory_assessment::evidence::e04::HoldReason::ClockBeforeCreation
        }
    );
}

#[test]
fn allowlisted_suppression_requires_complete_tags_and_reports_reasons() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let tag = Tag::new("inventory:suppress", "approved").expect("valid tag");
    let complete = tags(&key, TagCoverage::Complete, vec![tag.clone()]);
    let partial = tags(&key, TagCoverage::Partial, vec![tag.clone()]);
    let dedicated = TagObservation::dedicated(key.clone(), TagCoverage::Complete, vec![tag])
        .expect("dedicated test tags");
    let allowlist = [SuppressionAllowance {
        tag_key: "inventory:suppress",
        tag_value: "approved",
        reason: "scheduled maintenance",
        expires_at_ms: None,
    }];
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let accepted = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&complete),
        )],
        &[],
        &allowlist,
        &scopes,
    )
    .expect("valid input");
    assert_eq!(
        accepted
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Suppressed,
            FindingReason::Suppression("scheduled maintenance")
        ))
    );
    assert_eq!(
        accepted
            .finding_for(&key)
            .map(|finding| finding.eligibility),
        Some(ResourceEligibility::Eligible)
    );
    assert_eq!(
        accepted
            .finding_for(&key)
            .and_then(|finding| finding.tag_source),
        Some(TagSource::Inline)
    );
    let dedicated_plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&dedicated),
        )],
        &[],
        &allowlist,
        &scopes,
    )
    .expect("dedicated tag evidence");
    assert_eq!(
        dedicated_plan
            .finding_for(&key)
            .and_then(|finding| finding.tag_source),
        Some(TagSource::Dedicated)
    );
    assert_eq!(accepted.reason_count("scheduled maintenance"), Some(1));
    let uncertain = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&partial),
        )],
        &[],
        &allowlist,
        &scopes,
    )
    .expect("partial evidence is retained");
    assert_eq!(
        uncertain.finding_for(&key).map(|finding| finding.status),
        Some(FindingStatus::Unknown)
    );
    assert_eq!(uncertain.reason_count("tag_evidence_incomplete"), Some(1));
}

#[test]
fn matching_suppressions_are_order_independent_and_active_allowance_wins_over_expired() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let observed = tags(
        &key,
        TagCoverage::Complete,
        vec![
            Tag::new("inventory:suppress-a", "approved").expect("tag"),
            Tag::new("inventory:suppress-b", "approved").expect("tag"),
            Tag::new("inventory:suppress-c", "approved").expect("tag"),
        ],
    );
    let expired = SuppressionAllowance {
        tag_key: "inventory:suppress-a",
        tag_value: "approved",
        reason: "expired maintenance",
        expires_at_ms: Some(100_000_000),
    };
    let active = SuppressionAllowance {
        tag_key: "inventory:suppress-b",
        tag_value: "approved",
        reason: "active maintenance",
        expires_at_ms: None,
    };
    let other_active = SuppressionAllowance {
        tag_key: "inventory:suppress-c",
        tag_value: "approved",
        reason: "other active maintenance",
        expires_at_ms: None,
    };
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let first_order = [expired, active, other_active];
    let reverse_order = [other_active, active, expired];
    let first = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&observed),
        )],
        &[],
        &first_order,
        &scopes,
    )
    .expect("first ordering");
    let second = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&observed),
        )],
        &[],
        &reverse_order,
        &scopes,
    )
    .expect("reverse ordering");
    let expected = Some((
        FindingStatus::Suppressed,
        FindingReason::Suppression("active maintenance"),
    ));
    assert_eq!(
        first
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        expected
    );
    assert_eq!(
        second
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        expected
    );
    assert_eq!(first.reason_counts(), second.reason_counts());

    let wrong_value = tags(
        &key,
        TagCoverage::Complete,
        vec![Tag::new("inventory:suppress-b", "not-approved").expect("tag")],
    );
    let wrong_value_plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&wrong_value),
        )],
        &[],
        &[active],
        &scopes,
    )
    .expect("same key with a different value does not match");
    assert_eq!(
        wrong_value_plan
            .finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );
}

#[test]
fn active_reason_and_expiry_remain_distinct_on_both_sides_of_the_deadline() {
    use inventory_assessment::evidence::e04::ReasonCategory;
    let active = resource("active");
    let expiring = resource("expiring");
    let source = scope("DescribeInstances");
    let observations = [&active, &expiring].map(|key| {
        tags(
            key,
            TagCoverage::Complete,
            vec![Tag::new("hold", key.id.as_str()).expect("tag")],
        )
    });
    let [first, second] = &observations;
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let reason = "suppression_expired";
    let allowances = [
        SuppressionAllowance {
            tag_key: "hold",
            tag_value: "active",
            reason,
            expires_at_ms: None,
        },
        SuppressionAllowance {
            tag_key: "hold",
            tag_value: "expiring",
            reason,
            expires_at_ms: Some(100_000_000),
        },
    ];
    for (now, expired) in [
        (99_999_999, false),
        (100_000_000, true),
        (100_000_001, true),
    ] {
        let records = [(&active, first), (&expiring, second)].map(|(key, observed)| {
            let mut record = input(
                key,
                &source,
                Some(1),
                ResourceEligibility::Eligible,
                Some(observed),
            );
            record.age.evaluated_at_ms = now;
            record
        });
        let plan = compile_intake(
            AgePolicy::new(0).expect("policy"),
            &records,
            &[],
            &allowances,
            &scopes,
        )
        .expect("intake");
        assert_eq!(
            plan.finding_for(&active).map(|f| f.status),
            Some(FindingStatus::Suppressed)
        );
        let expected = if expired {
            (
                FindingStatus::SelectedEligible,
                FindingReason::SuppressionExpired,
            )
        } else {
            (
                FindingStatus::Suppressed,
                FindingReason::Suppression(reason),
            )
        };
        assert_eq!(
            plan.finding_for(&expiring).map(|f| (f.status, f.reason)),
            Some(expected)
        );
        assert_eq!(
            plan.reason_count_by_category(ReasonCategory::Suppression, reason),
            Some(if expired { 1 } else { 2 })
        );
        assert_eq!(
            plan.reason_count_by_category(ReasonCategory::SuppressionExpiry, reason),
            expired.then_some(1)
        );
        let mut no_tags = input(
            &expiring,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        );
        no_tags.age.evaluated_at_ms = now;
        let [_, expiring_allowance] = &allowances;
        let missing = compile_intake(
            AgePolicy::new(0).expect("policy"),
            std::slice::from_ref(&no_tags),
            &[],
            std::slice::from_ref(expiring_allowance),
            &scopes,
        )
        .expect("intake without observed tags");
        let next_expected = if expired {
            (FindingStatus::SelectedEligible, FindingReason::None)
        } else {
            (FindingStatus::Unknown, FindingReason::UnobservedTags)
        };
        assert_eq!(
            missing.finding_for(&expiring).map(|f| (f.status, f.reason)),
            Some(next_expected)
        );
    }
}

#[test]
fn expired_suppression_is_removed_and_its_reason_is_counted() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let observed = tags(
        &key,
        TagCoverage::Complete,
        vec![Tag::new("inventory:suppress", "approved").expect("tag")],
    );
    let allowlist = [SuppressionAllowance {
        tag_key: "inventory:suppress",
        tag_value: "approved",
        reason: "maintenance",
        expires_at_ms: Some(100_000_000),
    }];
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Default,
            Some(&observed),
        )],
        &[],
        &allowlist,
        &scopes,
    )
    .expect("valid intake");
    assert_eq!(
        plan.finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::SelectedDefault,
            FindingReason::SuppressionExpired
        ))
    );
    assert_eq!(plan.reason_count("suppression_expired"), Some(1));
}

#[test]
fn explicit_exclusions_are_omitted_and_their_explanations_are_preserved() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let exclusions = [ExcludedResource {
        key: &key,
        reason: "owner-approved retirement",
    }];
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let plan = compile_intake(
        AgePolicy::default(),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        )],
        &exclusions,
        &[],
        &scopes,
    )
    .expect("valid exclusion");
    assert!(plan.findings().is_empty());
    assert_eq!(plan.exclusions().len(), 1);
    assert_eq!(plan.exclusions()[0].key, &key);
    assert_eq!(
        plan.exclusions()[0].eligibility,
        ResourceEligibility::Eligible
    );
    assert_eq!(plan.exclusions()[0].source_scope, &source);
    assert_eq!(plan.exclusions()[0].scope_status, ScopeStatus::Complete);
    assert_eq!(plan.exclusions()[0].tag_source, None);
    assert_eq!(plan.exclusions()[0].reason, "owner-approved retirement");
    assert_eq!(plan.reason_count("owner-approved retirement"), Some(1));
}

#[test]
fn defaults_are_distinct_and_partial_failed_missing_or_conflicting_scopes_are_unknown() {
    let good = resource("i-1234567890abcdef0");
    let default = resource("i-abcdef01234567890");
    let unknown = resource("i-abcdef01234567891");
    let failed_resource = resource("i-abcdef01234567892");
    let good_scope = scope("DescribeInstances");
    let partial_scope = scope("DescribeVolumes");
    let absent_scope = scope("DescribeImages");
    let failed_scope = scope("DescribeSnapshots");
    let conflicting_scope = scope("DescribeNetworkInterfaces");
    let resources = [
        input(
            &good,
            &good_scope,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        ),
        input(
            &default,
            &partial_scope,
            Some(1),
            ResourceEligibility::Default,
            None,
        ),
        input(
            &unknown,
            &absent_scope,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        ),
        input(
            &failed_resource,
            &failed_scope,
            Some(1),
            ResourceEligibility::Default,
            None,
        ),
    ];
    let scopes = [
        ScopeEvidence {
            scope: &good_scope,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &partial_scope,
            outcome: ScopeOutcome::Partial,
        },
        ScopeEvidence {
            scope: &failed_scope,
            outcome: ScopeOutcome::Failed,
        },
        ScopeEvidence {
            scope: &conflicting_scope,
            outcome: ScopeOutcome::Complete,
        },
        ScopeEvidence {
            scope: &conflicting_scope,
            outcome: ScopeOutcome::Failed,
        },
    ];
    let plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &resources,
        &[],
        &[],
        &scopes,
    )
    .expect("valid scopes");
    assert_eq!(
        plan.finding_for(&good).map(|finding| finding.status),
        Some(FindingStatus::SelectedEligible)
    );
    assert_eq!(
        plan.finding_for(&default)
            .map(|finding| (finding.status, finding.reason)),
        Some((
            FindingStatus::Unknown,
            FindingReason::Scope(ScopeOutcome::Partial)
        ))
    );
    assert_eq!(
        plan.finding_for(&default)
            .map(|finding| finding.eligibility),
        Some(ResourceEligibility::Default)
    );
    assert_eq!(
        plan.finding_for(&unknown)
            .map(|finding| (finding.status, finding.reason)),
        Some((FindingStatus::Unknown, FindingReason::MissingScope))
    );
    assert_eq!(
        plan.finding_for(&failed_resource).map(|finding| (
            finding.eligibility,
            finding.status,
            finding.reason
        )),
        Some((
            ResourceEligibility::Default,
            FindingStatus::Unknown,
            FindingReason::Scope(ScopeOutcome::Failed)
        ))
    );
    let conflict = [input(
        &unknown,
        &conflicting_scope,
        Some(1),
        ResourceEligibility::Eligible,
        None,
    )];
    let conflict_plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &conflict,
        &[],
        &[],
        &scopes,
    )
    .expect("conflict represented");
    assert_eq!(
        conflict_plan
            .finding_for(&unknown)
            .map(|finding| finding.reason),
        Some(FindingReason::ConflictingScope)
    );
}

#[test]
fn unknown_scopes_are_preserved_even_without_resources_and_exclusions_retain_unknown_provenance() {
    let empty_partial = scope("DescribeEmptyPartial");
    let failed = scope("DescribeEmptyFailure");
    let scopes = [
        ScopeEvidence {
            scope: &empty_partial,
            outcome: ScopeOutcome::Partial,
        },
        ScopeEvidence {
            scope: &failed,
            outcome: ScopeOutcome::Failed,
        },
    ];
    let plan = compile_intake(AgePolicy::default(), &[], &[], &[], &scopes)
        .expect("empty resource set keeps scope outcomes");
    assert!(plan.findings().is_empty());
    assert_eq!(plan.scopes().len(), 2);
    assert_eq!(plan.reason_count("scope_partial"), Some(1));
    assert_eq!(plan.reason_count("scope_failed"), Some(1));

    let key = other_account_resource("i-abcdef01234567890");
    let mismatched_scope = scope("DescribeOtherAccount");
    let complete = [ScopeEvidence {
        scope: &mismatched_scope,
        outcome: ScopeOutcome::Complete,
    }];
    let excluded = [ExcludedResource {
        key: &key,
        reason: "source-specific exclusion",
    }];
    let mismatch_plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &mismatched_scope,
            Some(1),
            ResourceEligibility::Default,
            None,
        )],
        &excluded,
        &[],
        &complete,
    )
    .expect("excluded resource retains source provenance");
    assert_eq!(mismatch_plan.findings().len(), 0);
    assert_eq!(mismatch_plan.exclusions().len(), 1);
    assert_eq!(
        mismatch_plan.exclusions()[0].scope_status,
        ScopeStatus::Mismatch
    );
    assert_eq!(
        mismatch_plan.exclusions()[0].eligibility,
        ResourceEligibility::Default
    );
    assert_eq!(mismatch_plan.reason_count("scope_mismatch"), Some(1));
}

#[test]
fn account_and_region_must_match_the_source_scope_before_age_eligibility() {
    let policy = AgePolicy::new(0).expect("policy");
    let key = other_account_resource("i-1234567890abcdef0");
    let foreign_scope = scope("DescribeInstances");
    let complete = [ScopeEvidence {
        scope: &foreign_scope,
        outcome: ScopeOutcome::Complete,
    }];
    let plan = compile_intake(
        policy,
        &[input(
            &key,
            &foreign_scope,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        )],
        &[],
        &[],
        &complete,
    )
    .expect("mismatched source evidence stays unknown");
    let finding = plan.finding_for(&key).expect("resource finding");
    assert_eq!(finding.status, FindingStatus::Unknown);
    assert_eq!(finding.eligibility, ResourceEligibility::Eligible);
    assert_eq!(finding.reason, FindingReason::ScopeMismatch);
    assert_eq!(plan.reason_count("scope_mismatch"), Some(1));

    let other_region_scope = ScopeKey::new(
        key.account.clone(),
        Region::parse("us-west-2").expect("valid test region"),
        ServiceId::parse("ec2").expect("valid test service"),
        OperationId::parse("DescribeInstances").expect("valid test operation"),
        None,
    )
    .expect("valid other-region test scope");
    let other_region_complete = [ScopeEvidence {
        scope: &other_region_scope,
        outcome: ScopeOutcome::Complete,
    }];
    let other_region_plan = compile_intake(
        policy,
        &[input(
            &key,
            &other_region_scope,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        )],
        &[],
        &[],
        &other_region_complete,
    )
    .expect("mismatched region evidence stays unknown");
    assert_eq!(
        other_region_plan
            .finding_for(&key)
            .map(|item_finding| (item_finding.status, item_finding.reason)),
        Some((FindingStatus::Unknown, FindingReason::ScopeMismatch))
    );
}

#[test]
fn explicitly_unobserved_tags_are_unknown_even_without_a_suppression_allowlist() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let unobserved = tags(&key, TagCoverage::Unobserved, Vec::new());
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&unobserved),
        )],
        &[],
        &[],
        &scopes,
    )
    .expect("unobserved tags are retained as unknown");
    assert_eq!(
        plan.finding_for(&key)
            .map(|finding| (finding.status, finding.reason)),
        Some((FindingStatus::Unknown, FindingReason::UnobservedTags))
    );
}

#[test]
fn unobserved_tag_evidence_cannot_bypass_an_active_suppression_policy() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let unobserved = tags(&key, TagCoverage::Unobserved, Vec::new());
    let suppression = [SuppressionAllowance {
        tag_key: "inventory:suppress",
        tag_value: "approved",
        reason: "required suppression decision",
        expires_at_ms: None,
    }];
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let plan = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            Some(&unobserved),
        )],
        &[],
        &suppression,
        &scopes,
    )
    .expect("unobserved suppression tags are unknown");
    let finding = plan.finding_for(&key).expect("resource finding");
    assert_eq!(finding.status, FindingStatus::Unknown);
    assert_eq!(finding.reason, FindingReason::UnobservedTags);
    assert_eq!(plan.reason_count("tag_evidence_unobserved"), Some(1));

    let not_applicable = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        )],
        &[],
        &suppression,
        &scopes,
    )
    .expect("missing tag observation cannot bypass a live suppression policy");
    assert_eq!(
        not_applicable
            .finding_for(&key)
            .map(|item_finding| (item_finding.status, item_finding.reason)),
        Some((FindingStatus::Unknown, FindingReason::UnobservedTags))
    );
    let no_policy = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[input(
            &key,
            &source,
            Some(1),
            ResourceEligibility::Eligible,
            None,
        )],
        &[],
        &[],
        &scopes,
    )
    .expect("missing tags do not affect selection without an active suppression policy");
    assert_eq!(
        no_policy
            .finding_for(&key)
            .map(|item_finding| (item_finding.status, item_finding.reason)),
        Some((FindingStatus::SelectedEligible, FindingReason::None))
    );

    let unobserved_input = ResourceInput {
        tags: TagEvidence::Unobserved,
        ..input(&key, &source, Some(1), ResourceEligibility::Eligible, None)
    };
    let missing_tags = compile_intake(
        AgePolicy::new(0).expect("policy"),
        &[unobserved_input],
        &[],
        &suppression,
        &scopes,
    )
    .expect("unobserved tag evidence is unknown under suppression policy");
    assert_eq!(
        missing_tags
            .finding_for(&key)
            .map(|item_finding| (item_finding.status, item_finding.reason)),
        Some((FindingStatus::Unknown, FindingReason::UnobservedTags))
    );
}

#[test]
fn invalid_exclusions_and_allowlist_reject_without_partial_plan() {
    let key = resource("i-1234567890abcdef0");
    let source = scope("DescribeInstances");
    let resources = [input(
        &key,
        &source,
        Some(1),
        ResourceEligibility::Eligible,
        None,
    )];
    let scopes = [ScopeEvidence {
        scope: &source,
        outcome: ScopeOutcome::Complete,
    }];
    let unknown = resource("i-abcdef01234567890");
    assert_eq!(
        compile_intake(
            AgePolicy::default(),
            &resources,
            &[ExcludedResource {
                key: &unknown,
                reason: "unknown"
            }],
            &[],
            &scopes
        ),
        Err(inventory_assessment::evidence::e04::IntakeError::UnknownExclusion)
    );
    assert_eq!(
        compile_intake(
            AgePolicy::default(),
            &resources,
            &[],
            &[SuppressionAllowance {
                tag_key: "inventory:suppress",
                tag_value: "x",
                reason: "",
                expires_at_ms: None
            }],
            &scopes
        ),
        Err(inventory_assessment::evidence::e04::IntakeError::InvalidSuppression)
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, rng_seed: proptest::test_runner::RngSeed::Fixed(40405), ..ProptestConfig::default() })]
    #[test]
    fn accepted_public_intake_repeats_then_rejects_missing_timestamp(policy_ms in 0u64..=31_536_000_000, created_ms in 0i64..=1_000_000_000_000, extra_ms in 0u64..=31_536_000_000) {
        let evaluated_at_ms = created_ms + i64::try_from(policy_ms + extra_ms).expect("bounded age");
        let policy = AgePolicy::new(policy_ms).expect("bounded policy");
        let key = resource("i-1234567890abcdef0");
        let source_scope = scope("DescribeInstances");
        let scopes = [ScopeEvidence { scope: &source_scope, outcome: ScopeOutcome::Complete }];
        let accepted_input = ResourceInput {
            key: &key,
            eligibility: ResourceEligibility::Eligible,
            age: AgeEvidence { created_at_ms: Some(created_ms), evaluated_at_ms },
            source_scope: &source_scope,
            tags: TagEvidence::NotApplicable,
            absence: None,
            maximum_field_age_ms: inventory_assessment::evidence::e01::DEFAULT_MAX_FIELD_AGE_MS,
        };
        let accepted = compile_intake(policy, &[accepted_input], &[], &[], &scopes).expect("age-qualified input");
        let repeated = compile_intake(policy, &[accepted_input], &[], &[], &scopes).expect("repeated age-qualified input");
        prop_assert_eq!(&accepted, &repeated);
        prop_assert_eq!(accepted.finding_for(&key).map(|finding| finding.status), Some(FindingStatus::SelectedEligible));
        let adverse_input = ResourceInput { age: AgeEvidence { created_at_ms: None, evaluated_at_ms }, ..accepted_input };
        let adverse = compile_intake(policy, &[adverse_input], &[], &[], &scopes).expect("missing timestamp is an explicit hold");
        prop_assert!(adverse.finding_for(&key).is_some_and(|finding| finding.status != FindingStatus::SelectedEligible && finding.status != FindingStatus::SelectedDefault));
        prop_assert_eq!(adverse.findings().len(), 1);
        prop_assert_eq!(adverse.finding_for(&key).map(|finding| (finding.status, finding.reason)), Some((FindingStatus::Held, FindingReason::Age(inventory_assessment::evidence::e04::HoldReason::MissingTimestamp))));
        prop_assert_eq!(adverse.reason_count("missing_timestamp"), Some(1));
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 1024, rng_seed: proptest::test_runner::RngSeed::Fixed(404), ..ProptestConfig::default() })]
    #[test]
    fn age_decision_matches_exact_threshold_for_bounded_valid_times(policy_ms in 0u64..=31_536_000_000, created in 0i64..=1_000_000_000_000, delta in 0u64..=31_536_000_001) {
        let evaluated = created + i64::try_from(delta).expect("bounded generated age");
        let decision = check_age(AgePolicy::new(policy_ms).expect("bounded policy"), AgeEvidence { created_at_ms: Some(created), evaluated_at_ms: evaluated });
        prop_assert_eq!(matches!(decision, AgeDecision::Eligible { .. }), delta >= policy_ms);
        prop_assert_eq!(check_age(AgePolicy::new(policy_ms).expect("bounded policy"), AgeEvidence { created_at_ms: None, evaluated_at_ms: evaluated }), AgeDecision::Held { reason: inventory_assessment::evidence::e04::HoldReason::MissingTimestamp });
    }
}
