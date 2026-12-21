use super::*;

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
fn rejected_scope_after_success_publishes_no_public_savings_row() -> Result<(), Box<dyn Error>> {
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
    assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);
    Ok(())
}
