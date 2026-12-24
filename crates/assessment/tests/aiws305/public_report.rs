use super::*;

use inventory_assessment::evidence::view::SectionStatus;
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};

#[test]
fn deployed_ws305_batch_builds_the_public_report() -> Result<(), Box<dyn Error>> {
    let resource = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::S3::Bucket",
        "report-batch",
    )?;
    let mut log = FindingLog::new();
    let mut builder = BucketSections::new();
    let (transition_class, transition_amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::SmallObjectTransitionOverhead,
        transition(Some(100), Some(45)),
        &resource,
        "ws305.report.transition",
        1,
    )?;
    let (replication_class, replication_amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(120)),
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
    assert_eq!(transition_amount, "9.95");
    assert_eq!(replication_amount, "1.23");

    let view_builder = builder.view(&log)?;
    let mut transition_text = String::new();
    let transition_recommendation = current_savings_recommendation(
        &view_builder,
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
        &view_builder,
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

    let view = view_builder.finish();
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
    // Rule ids are published as their byte arrays, not as text.
    assert!(
        safe.json()
            .contains(&serde_json::to_string(TRANSITION_RULE_ID)?)
    );
    assert!(
        safe.json()
            .contains(&serde_json::to_string(REPLICATION_RULE_ID)?)
    );
    Ok(())
}

/// One account's current savings row, selected from its own log and section.
fn single_account_csv(
    log: &FindingLog,
    builder: &BucketSections,
    resource: &ResourceKey,
    section_id: &str,
) -> Result<String, Box<dyn Error>> {
    let view_builder = builder.view(log)?;
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &view_builder,
        &BucketFindingIdentity {
            rule_id: TRANSITION_RULE_ID,
            rule_version: RULE_VERSION,
            resource,
            period: 1,
        },
        section_id,
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let view = view_builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    Ok(encode_savings_csv(&view, &safe, &[recommendation])?)
}

#[test]
fn same_local_bucket_id_remains_scoped_through_publication() -> Result<(), Box<dyn Error>> {
    // Each account and region has its own finding log, so one local bucket
    // name in two accounts never shares a ledger entry.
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
    let evidence = transition(Some(100), Some(45));
    let mut first_log = FindingLog::new();
    let mut first_builder = BucketSections::new();
    let (first_class, first_amount) = publish_and_project(
        &mut first_log,
        &mut first_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first_resource,
        "ws305.scoped.first",
        1,
    )?;
    let mut second_log = FindingLog::new();
    let mut second_builder = BucketSections::new();
    let (second_class, second_amount) = publish_and_project(
        &mut second_log,
        &mut second_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &second_resource,
        "ws305.scoped.second",
        1,
    )?;
    assert_eq!(first_class, Classification::Priced { monthly_cents: 995 });
    assert_eq!(second_class, first_class);
    assert_eq!(first_amount, "9.95");
    assert_eq!(second_amount, first_amount);

    let (first_replay, first_replay_amount) = publish_and_project(
        &mut first_log,
        &mut first_builder,
        CheckId::SmallObjectTransitionOverhead,
        evidence,
        &first_resource,
        "ws305.scoped.first",
        1,
    )?;
    assert_eq!(first_replay, first_class);
    assert_eq!(first_replay_amount, first_amount);
    assert_eq!(first_log.entries().len(), 1);

    let mut conflict_log = FindingLog::new();
    let mut conflict_builder = BucketSections::new();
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

    assert_eq!(
        single_account_csv(
            &first_log,
            &first_builder,
            &first_resource,
            "ws305.scoped.first"
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,9.95,USD,monthly,known\r\n")
    );
    assert_eq!(
        single_account_csv(
            &second_log,
            &second_builder,
            &second_resource,
            "ws305.scoped.second"
        )?,
        format!("{SAVINGS_CSV_HEADER}210987654321,9.95,USD,monthly,known\r\n")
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
            replication(Some(50), Some(120)),
            "ws305.protected-report.replication",
            REPLICATION_RULE_ID,
        ),
    ];
    for (check, valid, section_id, rule_id) in cases {
        for retained in [false, true] {
            let mut log = FindingLog::new();
            let mut builder = BucketSections::new();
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
            let accepted_csv = {
                let view_builder = builder.view(&log)?;
                let mut accepted_amount = String::new();
                let stale_recommendation = current_savings_recommendation(
                    &view_builder,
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
                let view = view_builder.finish();
                let accounts: [AccountId; 0] = [];
                let resources: [ResourceId; 0] = [];
                let contacts: [&str; 0] = [];
                let policy =
                    RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
                let safe = share_view(&view, &policy)?;
                let recommendations = [stale_recommendation];
                encode_savings_csv(&view, &safe, &recommendations)?
            };
            assert_ne!(accepted_csv, SAVINGS_CSV_HEADER);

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
            let view_builder = builder.view(&log)?;
            let current = view_builder
                .section(section_id)
                .ok_or("rejected section missing")?;
            assert_eq!(current.status(), SectionStatus::Unavailable);
            let mut amount_buffer = String::new();
            let recommendation = current_savings_recommendation(
                &view_builder,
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

            let view = view_builder.finish();
            let accounts: [AccountId; 0] = [];
            let resources: [ResourceId; 0] = [];
            let contacts: [&str; 0] = [];
            let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
            let safe = share_view(&view, &policy)?;
            assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);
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
    let mut builder = BucketSections::new();
    let (priced, amount) = publish_and_project(
        &mut log,
        &mut builder,
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(120)),
        &resource,
        "ws305.scope-report-rejection",
        1,
    )?;
    assert_eq!(priced, Classification::Priced { monthly_cents: 123 });
    assert_eq!(amount, "1.23");
    let mut stale_amount = String::new();
    {
        let view_builder = builder.view(&log)?;
        current_savings_recommendation(
            &view_builder,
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
    }
    assert_eq!(stale_amount, "1.23");

    let mut missing_scope = replication(Some(50), Some(60));
    missing_scope.replication_scope = None;
    let (valid_record, valid_quote) = try_fixture_provenance(
        CheckId::UnusedReplicationDestination,
        replication(Some(50), Some(120)),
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
    let view_builder = builder.view(&log)?;
    let mut amount_buffer = String::new();
    assert!(
        current_savings_recommendation(
            &view_builder,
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
    let unavailable = view_builder
        .section("ws305.scope-report-rejection")
        .ok_or("rejected scope section missing")?;
    assert_eq!(
        unavailable.status(),
        inventory_assessment::evidence::status::SectionStatus::Unavailable
    );
    assert!(unavailable.findings().is_empty());

    let view = view_builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);
    Ok(())
}
