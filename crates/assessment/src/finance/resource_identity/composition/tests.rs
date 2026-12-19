use crate::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow, adapt_cur2_row};
use crate::finance::resource_identity::{
    CurResourceIdentity, UnmatchedReason, normalize_cur_line, normalize_cur_resource_identity,
};

#[test]
fn priced_rds_arn_rejects_a_blank_name_and_replays_the_same_key() -> Result<(), Cur2AdapterError> {
    const ACCOUNT: &str = "210987654321";
    const REGION: &str = "us-east-1";
    const ID: &str = "arn:aws:rds:us-east-1:210987654321:db:ProdDB";
    let row = Cur2ExportRow {
        row_number: 23,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some(ACCOUNT),
        region: Some(REGION),
        service: Some("AmazonRDS"),
        usage: Some("InstanceUsage:db.m6i.large"),
        usage_start: Some("2026-01-05T12:30:00Z"),
        usage_end: Some("2026-01-05T13:30:00Z"),
        usage_amount: Some("2.5"),
        amount: Some("23.45"),
        currency: Some("USD"),
        resource_id: Some(ID),
        bedrock_model: None,
    };
    let priced = adapt_cur2_row(&row)?;
    let matched = normalize_cur_line(priced.normalized());
    assert_key(&matched, ACCOUNT, REGION, "rds", ID);
    assert_eq!(priced.amount().scaled_units(), 234_500_000_000);
    assert_eq!(priced.usage_amount().scaled_units(), 25_000_000_000);

    for bad_id in [
        "arn:aws:rds:us-east-1:210987654321:db:",
        "arn:aws:rds:us-east-1:210987654321:db:\u{2003}",
        "arn:aws:rds:us-east-1:210987654321:db::suffix",
    ] {
        let bad_row = Cur2ExportRow {
            resource_id: Some(bad_id),
            ..row
        };
        let bad = adapt_cur2_row(&bad_row)?;
        assert_eq!(bad.resource_id(), Some(bad_id));
        assert_eq!(bad.normalized().payer_account(), "123456789012");
        assert_eq!(bad.normalized().usage_account(), Some(ACCOUNT));
        assert_eq!(bad.normalized().usage(), "InstanceUsage:db.m6i.large");
        assert_eq!(bad.amount(), priced.amount());
        assert_eq!(bad.usage_amount(), priced.usage_amount());
        assert_eq!(
            normalize_cur_line(bad.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "{bad_id}",
        );
        let replay = adapt_cur2_row(&row)?;
        assert_eq!(replay, priced);
        assert_eq!(normalize_cur_line(replay.normalized()), matched);
    }
    Ok(())
}

#[test]
fn named_arn_forms_reject_blank_names_without_reinterpreting_opaque_ids() {
    const ACCOUNT: &str = "210987654321";
    const REGION: &str = "us-east-1";
    for (service, id) in [
        (
            "AmazonRDS",
            "arn:aws:rds:us-east-1:210987654321:global-cluster: ",
        ),
        ("AmazonRDS", "arn:aws:rds:us-east-1:210987654321:unlisted:"),
        ("AmazonEC2", "arn:aws:ec2:us-east-1:210987654321:snapshot/"),
        (
            "AmazonS3",
            "arn:aws:s3:us-east-1:210987654321:accesspoint//object/Key",
        ),
        ("AmazonS3", "arn:aws:s3:us-east-1:210987654321: /Key"),
        (
            "AmazonDynamoDB",
            "arn:aws:dynamodb:us-east-1:210987654321:global-table/",
        ),
        (
            "AWSLambda",
            "arn:aws:lambda:us-east-1:210987654321:function::qualifier",
        ),
        (
            "AmazonCloudWatch",
            "arn:aws:cloudwatch:us-east-1:210987654321:dashboard/",
        ),
        ("AmazonES", "arn:aws:es:us-east-1:210987654321:domain/"),
    ] {
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, service, Some(id)),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "{id}",
        );
    }

    for (service, canonical, id) in [
        ("AmazonRDS", "rds", "db:"),
        (
            "AmazonRDS",
            "rds",
            "arn:vendor:custom:elsewhere:someone:db:",
        ),
        (
            "AWSLambda",
            "lambda",
            "arn:aws:lambda:us-east-1:210987654321:function:DataFn:qualifier",
        ),
        (
            "AmazonS3",
            "s3",
            "arn:aws:s3:us-east-1:210987654321:accesspoint/Example/object/Key",
        ),
    ] {
        let identity = normalize_cur_resource_identity(ACCOUNT, REGION, service, Some(id));
        assert_key(&identity, ACCOUNT, REGION, canonical, id);
    }
}

fn assert_key(
    identity: &CurResourceIdentity,
    account: &str,
    region: &str,
    service: &str,
    id: &str,
) {
    let fields = match identity {
        CurResourceIdentity::Matched(key) => Some((
            key.account().as_str(),
            key.region().as_str(),
            key.service().as_str(),
            key.resource_id().as_str(),
        )),
        CurResourceIdentity::Unmatched(_) => None,
    };
    assert_eq!(fields, Some((account, region, service, id)), "{identity:?}");
}
