use super::*;

use inventory_assessment::evidence::fact::Eligibility;
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewError,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_core::inventory::{AccountId, ResourceId};

#[test]
fn deployed_ws305_batch_builds_the_public_report() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "report-batch",
    )?;
    let mut transition_log = FindingLog::new();
    let mut replication_log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let (transition_class, transition_amount) = publish_and_project(
        &mut transition_log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(100), Some(45)),
        &resource,
        "ws305.report.transition",
        1,
    )?;
    let (replication_class, replication_amount) = publish_and_project(
        &mut replication_log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(60)),
        &resource,
        "ws305.report.replication",
        1,
    )?;
    assert_eq!(
        transition_class,
        Classification::Priced { monthly_cents: 995 }
    );
    assert_eq!(
        replication_class,
        Classification::Priced { monthly_cents: 123 }
    );
    assert_eq!(transition_amount, "9950000");
    assert_eq!(replication_amount, "1230000");

    let mut transition_text = String::new();
    let transition_recommendation = current_savings_recommendation(
        &builder,
        &BucketFindingIdentity {
            rule_id: TRANSITION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &resource,
            period: 1,
        },
        "ws305.report.transition",
        &mut transition_text,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let mut replication_text = String::new();
    let replication_recommendation = current_savings_recommendation(
        &builder,
        &BucketFindingIdentity {
            rule_id: REPLICATION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &resource,
            period: 1,
        },
        "ws305.report.replication",
        &mut replication_text,
        "USD",
        BillingPeriod::Monthly,
    )?;

    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let csv = encode_savings_csv(
        &view,
        &safe,
        &[replication_recommendation, transition_recommendation],
    )?;
    assert_eq!(
        csv,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,1.23,USD,monthly,known\r\n123456789012,9.95,USD,monthly,known\r\n"
        )
    );
    assert!(
        safe.json()
            .contains("ws305.small_object_transition_overhead")
    );
    assert!(safe.json().contains("ws305.unused_replication_destination"));
    Ok(())
}

#[test]
fn same_local_bucket_id_remains_scoped_through_publication() -> Result<(), Box<dyn Error>> {
    let first_resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "same-local-id",
    )?;
    let second_resource = resource_key(
        "210987654321",
        "us-east-1",
        "AWS::S3::Bucket",
        "same-local-id",
    )?;
    let mut first_log = FindingLog::new();
    let mut second_log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let evidence = transition(Some(100), Some(45));
    let (first_class, first_amount) = publish_and_project(
        &mut first_log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first_resource,
        "ws305.scoped.first",
        1,
    )?;
    let (second_class, second_amount) = publish_and_project(
        &mut second_log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &second_resource,
        "ws305.scoped.second",
        1,
    )?;
    assert_eq!(first_class, Classification::Priced { monthly_cents: 995 });
    assert_eq!(second_class, first_class);
    assert_eq!(first_amount, "9950000");
    assert_eq!(second_amount, first_amount);
    let (first_replay, first_replay_amount) = publish_and_project(
        &mut first_log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first_resource,
        "ws305.scoped.first",
        1,
    )?;
    let (second_replay, second_replay_amount) = publish_and_project(
        &mut second_log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &second_resource,
        "ws305.scoped.second",
        1,
    )?;
    assert_eq!(first_replay, first_class);
    assert_eq!(second_replay, second_class);
    assert_eq!(first_replay_amount, first_amount);
    assert_eq!(second_replay_amount, second_amount);
    assert_eq!(first_log.entries().len(), 1);
    assert_eq!(second_log.entries().len(), 1);

    let mut conflict_log = FindingLog::new();
    let mut conflict_builder = ViewBuilder::new();
    publish_and_project(
        &mut conflict_log,
        &mut conflict_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first_resource,
        "ws305.conflict.first",
        1,
    )?;
    let conflict = publish_and_project(
        &mut conflict_log,
        &mut conflict_builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(101), Some(45)),
        &first_resource,
        "ws305.conflict.first",
        1,
    )
    .expect_err("changed evidence for an existing scoped subject must conflict");
    assert!(matches!(
        conflict.downcast_ref::<BucketIntakeError>(),
        Some(BucketIntakeError::Fact(
            inventory_assessment::evidence::fact::FactError::ConflictingObservation { .. }
        ))
    ));

    let mut reverse_conflict_log = FindingLog::new();
    let mut reverse_conflict_builder = ViewBuilder::new();
    publish_and_project(
        &mut reverse_conflict_log,
        &mut reverse_conflict_builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(101), Some(45)),
        &first_resource,
        "ws305.conflict.first",
        1,
    )?;
    let reverse_conflict = publish_and_project(
        &mut reverse_conflict_log,
        &mut reverse_conflict_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first_resource,
        "ws305.conflict.first",
        1,
    )
    .expect_err("conflicting evidence must be order independent");
    assert!(matches!(
        reverse_conflict.downcast_ref::<BucketIntakeError>(),
        Some(BucketIntakeError::Fact(
            inventory_assessment::evidence::fact::FactError::ConflictingObservation { .. }
        ))
    ));

    let mut reverse_first_log = FindingLog::new();
    let mut reverse_second_log = FindingLog::new();
    let mut reverse_builder = ViewBuilder::new();
    let (reverse_second, _) = publish_and_project(
        &mut reverse_second_log,
        &mut reverse_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &second_resource,
        "ws305.scoped.reverse.second",
        1,
    )?;
    let (reverse_first, _) = publish_and_project(
        &mut reverse_first_log,
        &mut reverse_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first_resource,
        "ws305.scoped.reverse.first",
        1,
    )?;
    assert_eq!(reverse_second, second_class);
    assert_eq!(reverse_first, first_class);
    assert_eq!(reverse_first_log.entries().len(), 1);
    assert_eq!(reverse_second_log.entries().len(), 1);

    let first = builder
        .section("ws305.scoped.first")
        .and_then(|section| section.findings().first())
        .ok_or("first scoped finding missing")?;
    let second = builder
        .section("ws305.scoped.second")
        .and_then(|section| section.findings().first())
        .ok_or("second scoped finding missing")?;
    assert_eq!(first.resource(), &first_resource);
    assert_eq!(second.resource(), &second_resource);
    assert_eq!(
        first.finding().subject_key(),
        first_resource.id.as_str().as_bytes()
    );
    assert_eq!(
        second.finding().subject_key(),
        second_resource.id.as_str().as_bytes()
    );
    assert_ne!(first.stable_id().as_bytes(), second.stable_id().as_bytes());

    let source = first.finding().evidence_source();
    let coverage = [ResourceCoverageEvidence::new(
        &second_resource,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&second_resource, source)];
    let findings = [first.finding()];
    let mismatched = SectionInput {
        id: "ws305.scoped.mismatch",
        status: SectionStatus::Complete,
        findings: &findings,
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
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: 1_772_323_200_000,
    };
    let mut mismatched_builder = ViewBuilder::new();
    assert_eq!(
        mismatched_builder.add_section_with_finding_resources(
            mismatched,
            &[FindingResourceBinding::new(
                first.finding(),
                &second_resource
            )],
        ),
        Err(ViewError::FindingWithoutEvidence)
    );
    assert!(mismatched_builder.finish().sections().is_empty());

    let second_findings = [second.finding()];
    let mismatched_reverse = SectionInput {
        findings: &second_findings,
        ..mismatched
    };
    let mut reverse_builder = ViewBuilder::new();
    assert_eq!(
        reverse_builder.add_section_with_finding_resources(
            mismatched_reverse,
            &[FindingResourceBinding::new(
                second.finding(),
                &first_resource
            )],
        ),
        Err(ViewError::FindingWithoutEvidence)
    );
    assert!(reverse_builder.finish().sections().is_empty());

    let mut first_amount = String::new();
    let first_recommendation = current_savings_recommendation(
        &builder,
        &BucketFindingIdentity {
            rule_id: TRANSITION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &first_resource,
            period: 1,
        },
        "ws305.scoped.first",
        &mut first_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let mut second_amount = String::new();
    let second_recommendation = current_savings_recommendation(
        &builder,
        &BucketFindingIdentity {
            rule_id: TRANSITION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &second_resource,
            period: 1,
        },
        "ws305.scoped.second",
        &mut second_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let csv = encode_savings_csv(&view, &safe, &[first_recommendation, second_recommendation])?;
    assert_eq!(
        csv,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,9.95,USD,monthly,known\r\n210987654321,9.95,USD,monthly,known\r\n"
        )
    );
    Ok(())
}

#[test]
fn protected_or_retained_after_success_publishes_no_public_savings_row()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "protected-report-rejection",
    )?;
    let cases = [
        (
            CheckId::SmallObjectTransitionOverhead,
            transition(Some(100), Some(45)),
            "ws305.protected-report.transition",
            TRANSITION_RULE_ID,
        ),
        (
            CheckId::UnusedReplicationDestination,
            replication(Some(50), Some(60)),
            "ws305.protected-report.replication",
            REPLICATION_RULE_ID,
        ),
    ];
    for (check, valid, section_id, rule_id) in cases {
        for retained in [false, true] {
            let mut log = FindingLog::new();
            let mut builder = ViewBuilder::new();
            let (priced, amount) = publish_and_project(
                &mut log,
                &mut builder,
                check,
                valid,
                &resource,
                section_id,
                1,
            )?;
            assert!(matches!(priced, Classification::Priced { .. }));
            assert!(!amount.is_empty());
            let mut accepted_amount = String::new();
            let stale_recommendation = current_savings_recommendation(
                &builder,
                &BucketFindingIdentity {
                    rule_id,
                    rule_version: RULE_VERSION,
                    resource: &resource,
                    period: 1,
                },
                section_id,
                &mut accepted_amount,
                "USD",
                BillingPeriod::Monthly,
            )?;

            let mut adverse = valid;
            if retained {
                adverse.retention_active = true;
            } else {
                adverse.cleanup_protected = true;
            }
            let (record, quote) =
                try_fixture_provenance(check, adverse, &resource, 2, 1_772_323_200_000)?;
            assert!(matches!(
                classify_and_record_bucket(
                    &mut log,
                    &mut builder,
                    check,
                    adverse,
                    Some(record.provenance(&quote)?),
                    Some(quote),
                    &resource,
                    2,
                    1_772_323_200_000,
                    section_id,
                ),
                Err(BucketIntakeError::UnpricedObservation)
            ));
            let current = builder
                .section(section_id)
                .ok_or("rejected section missing")?;
            assert_eq!(current.status(), SectionStatus::Unavailable);
            let mut amount_buffer = String::new();
            let recommendation = current_savings_recommendation(
                &builder,
                &BucketFindingIdentity {
                    rule_id,
                    rule_version: RULE_VERSION,
                    resource: &resource,
                    period: 1,
                },
                section_id,
                &mut amount_buffer,
                "USD",
                BillingPeriod::Monthly,
            );
            assert!(recommendation.is_err());
            assert!(amount_buffer.is_empty());

            let view = builder.finish();
            let accounts: [AccountId; 0] = [];
            let resources: [ResourceId; 0] = [];
            let contacts: [&str; 0] = [];
            let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
            let safe = share_view(&view, &policy)?;
            assert_eq!(
                encode_savings_csv(&view, &safe, &[stale_recommendation])?,
                SAVINGS_CSV_HEADER
            );
        }
    }
    Ok(())
}

#[test]
fn missing_replication_scope_after_success_publishes_no_public_savings_row()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "scope-report-rejection",
    )?;
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let (priced, amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(60)),
        &resource,
        "ws305.scope-report-rejection",
        1,
    )?;
    assert_eq!(priced, Classification::Priced { monthly_cents: 123 });
    assert_eq!(amount, "1230000");
    let mut stale_amount = String::new();
    let stale_recommendation = current_savings_recommendation(
        &builder,
        &BucketFindingIdentity {
            rule_id: REPLICATION_RULE_ID,
            rule_version: RULE_VERSION,
            resource: &resource,
            period: 1,
        },
        "ws305.scope-report-rejection",
        &mut stale_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(stale_amount, "1230000");

    let mut missing_scope = replication(Some(50), Some(60));
    missing_scope.replication_scope = None;
    let (valid_record, valid_quote) = try_fixture_provenance(
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(60)),
        &resource,
        2,
        1_772_323_200_000,
    )?;
    assert!(matches!(
        classify_and_record_bucket(
            &mut log,
            &mut builder,
            CheckId::UnusedReplicationDestination,
            missing_scope,
            Some(valid_record.provenance(&valid_quote)?),
            Some(valid_quote),
            &resource,
            2,
            1_772_323_200_000,
            "ws305.scope-report-rejection",
        ),
        Err(BucketIntakeError::ProvenanceBindingMismatch)
    ));
    let mut amount_buffer = String::new();
    assert!(
        current_savings_recommendation(
            &builder,
            &BucketFindingIdentity {
                rule_id: REPLICATION_RULE_ID,
                rule_version: RULE_VERSION,
                resource: &resource,
                period: 1,
            },
            "ws305.scope-report-rejection",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    assert!(amount_buffer.is_empty());
    let unavailable = builder
        .section("ws305.scope-report-rejection")
        .ok_or("rejected scope section missing")?;
    assert_eq!(
        unavailable.status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(unavailable.findings().is_empty());

    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[stale_recommendation])?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}
