use super::*;

use inventory_assessment::report::csv::savings::{SAVINGS_CSV_HEADER, encode_savings_csv};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::ws305::intake::{
    BucketFindingIdentity, BucketProjectionError, RULE_VERSION, current_savings_recommendation,
};
use inventory_core::inventory::{AccountId, ResourceId};

/// The shared report: its savings CSV with one row per listed claim, and its
/// JSON.
fn report(
    ledger: &Ledger,
    claims: &[&Observation<'_>],
) -> Result<(String, String), Box<dyn Error>> {
    let builder = ledger.sections.view(&ledger.log)?;
    let mut amounts = vec![String::new(); claims.len()];
    let mut recommendations = Vec::new();
    for (claim, amount) in claims.iter().zip(amounts.iter_mut()) {
        recommendations.push(current_savings_recommendation(
            &builder,
            &BucketFindingIdentity {
                rule_id: match claim.check {
                    CheckId::SmallObjectTransitionOverhead => TRANSITION_RULE_ID,
                    CheckId::UnusedReplicationDestination => REPLICATION_RULE_ID,
                },
                rule_version: RULE_VERSION,
                resource: claim.bucket,
                period: claim.period,
            },
            claim.section,
            amount,
        )?);
    }
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    let csv = encode_savings_csv(&view, &safe, &recommendations)?;
    Ok((csv, safe.json().to_owned()))
}

fn projection_error(
    ledger: &Ledger,
    claim: &Observation<'_>,
) -> Result<BucketProjectionError, Box<dyn Error>> {
    let error = report(ledger, &[claim])
        .err()
        .ok_or("a savings row was published")?;
    Ok(*error.downcast::<BucketProjectionError>()?)
}

#[test]
fn only_the_replica_reaches_the_savings_csv() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("report")?;
    let small = observe(SMALL_OBJECTS, small_objects(KIB_32), &bucket, 1);
    let replica = observe(REPLICA, unused_replica(50), &bucket, 1);
    let mut ledger = Ledger::default();
    ledger.publish(&small, &index)?;
    ledger.publish(&replica, &index)?;

    let (csv, json) = report(&ledger, &[&replica])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,1.15,USD,monthly,known\r\n")
    );
    // Rule ids are published as their byte arrays, not as text.
    assert!(json.contains(&serde_json::to_string(TRANSITION_RULE_ID)?));
    assert!(json.contains(&serde_json::to_string(REPLICATION_RULE_ID)?));
    assert_eq!(
        projection_error(&ledger, &small)?,
        BucketProjectionError::NoPricedAmount
    );
    Ok(())
}

#[test]
fn a_retired_or_cleared_finding_leaves_no_savings_row() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = bucket("retired-report")?;
    let priced = observe(REPLICA, unused_replica(50), &bucket, 1);
    let mut ledger = Ledger::default();
    ledger.publish(&priced, &index)?;
    assert_ne!(report(&ledger, &[&priced])?.0, SAVINGS_CSV_HEADER);

    let mut read = observe(REPLICA, unused_replica(50), &bucket, 2);
    read.evidence.object_billing.reads_90d = Some(1);
    ledger.publish(&read, &index)?;
    assert_eq!(
        projection_error(&ledger, &priced)?,
        BucketProjectionError::IdentityNotBound
    );
    assert_eq!(report(&ledger, &[])?.0, SAVINGS_CSV_HEADER);

    assert!(ledger.publish_without_receipts(&priced).is_err());
    assert_eq!(
        projection_error(&ledger, &priced)?,
        BucketProjectionError::SectionNotCurrent
    );
    assert_eq!(report(&ledger, &[])?.0, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn a_section_never_shows_a_finding_from_another_ledger() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    let bucket = |account| resource_key(account, "us-east-1", "AWS::S3::Bucket", "same-name");
    let [first, second] = [bucket("123456789012")?, bucket("210987654321")?];
    let mine = observe(REPLICA, unused_replica(50), &first, 1);
    let theirs = observe(REPLICA, unused_replica(50), &second, 1);
    let mut ledger = Ledger::default();
    ledger.publish(&mine, &index)?;
    let mut other = Ledger::default();
    other.publish(&theirs, &index)?;

    for log in [FindingLog::default(), other.log] {
        let mixed = Ledger {
            log,
            sections: std::mem::take(&mut ledger.sections),
        };
        assert_eq!(
            mixed.section(mine.section)?,
            (SectionStatus::Partial, Vec::new())
        );
        assert_eq!(
            projection_error(&mixed, &mine)?,
            BucketProjectionError::IdentityNotBound
        );
        ledger.sections = mixed.sections;
    }
    Ok(())
}

#[test]
fn the_same_bucket_name_in_two_accounts_stays_separate() -> Result<(), Box<dyn Error>> {
    let index = price_index(&[])?;
    for account in ["123456789012", "210987654321"] {
        let bucket = resource_key(account, "us-east-1", "AWS::S3::Bucket", "same-name")?;
        let replica = observe(REPLICA, unused_replica(50), &bucket, 1);
        let mut ledger = Ledger::default();
        ledger.publish(&replica, &index)?;
        assert_eq!(
            report(&ledger, &[&replica])?.0,
            format!("{SAVINGS_CSV_HEADER}{account},1.15,USD,monthly,known\r\n")
        );
    }
    Ok(())
}
