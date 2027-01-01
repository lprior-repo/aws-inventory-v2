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

use inventory_assessment::finance::cur_line::{
    CurField, CurParseError, RawCurLine, parse_cur_line,
};
use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, FieldState, RequiredField, adapt_cur2_row,
};
use inventory_assessment::finance::resource_identity::{
    CurResourceIdentity, MAX_RESOURCE_ID_BYTES, UnmatchedReason, normalize_cur_line,
    normalize_cur_resource_identity,
};
use proptest::prelude::*;

fn raw_line<'a>(service: &'a str, resource_id: Option<&'a str>) -> RawCurLine<'a> {
    RawCurLine {
        payer_account: "123456789012",
        usage_account: Some("123456789012"),
        region: "us-east-1",
        service,
        usage: "BoxUsage:m6i.large",
        period: "2026-01",
        currency: "USD",
        amount: Some("1.25"),
        resource_id,
    }
}

fn matched_fields(identity: &CurResourceIdentity) -> Option<(&str, &str)> {
    match identity {
        CurResourceIdentity::Matched(key) => {
            Some((key.service().as_str(), key.resource_id().as_str()))
        }
        CurResourceIdentity::Unmatched(_) => None,
    }
}

fn matched_key_fields(identity: &CurResourceIdentity) -> Option<(&str, &str, &str, &str)> {
    match identity {
        CurResourceIdentity::Matched(key) => Some((
            key.account().as_str(),
            key.region().as_str(),
            key.service().as_str(),
            key.resource_id().as_str(),
        )),
        CurResourceIdentity::Unmatched(_) => None,
    }
}

fn cur2_identity(row: &Cur2ExportRow<'_>) -> Result<CurResourceIdentity, Cur2AdapterError> {
    adapt_cur2_row(row).map(|line| normalize_cur_line(line.normalized()))
}

#[test]
fn known_cur_ec2_identifier_normalizes_stably_and_survives_the_cur_line_caller() {
    let raw = raw_line("Amazon Elastic Compute Cloud", Some("i-0123ABcd"));
    let parsed = parse_cur_line(&raw);
    assert_eq!(
        parsed.as_ref().map(|line| line.amount().scaled_units()),
        Ok(12_500_000_000)
    );
    let expected =
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("i-0123ABcd"));
    assert_eq!(
        parsed.as_ref().map(normalize_cur_line).as_ref(),
        Ok(&expected)
    );
    let direct = normalize_cur_resource_identity(
        "123456789012",
        "us-east-1",
        "Amazon Elastic Compute Cloud",
        Some("i-0123ABcd"),
    );
    assert_eq!(matched_fields(&direct), Some(("ec2", "i-0123ABcd")));
    assert_eq!(direct, expected);
    assert_eq!(
        direct,
        normalize_cur_resource_identity(
            "123456789012",
            "us-east-1",
            "Amazon Elastic Compute Cloud",
            Some("i-0123ABcd"),
        )
    );
}

fn consolidated_cur_line() -> RawCurLine<'static> {
    RawCurLine {
        payer_account: "123456789012",
        usage_account: Some("210987654321"),
        region: "us-east-1",
        service: "Amazon Elastic Compute Cloud - Compute",
        usage: "BoxUsage:m6i.large",
        period: "2026-01",
        currency: "USD",
        amount: Some("23.45"),
        resource_id: Some("i-0123ABcd"),
    }
}

#[test]
fn consolidated_cur_parse_preserves_payer_and_amount_and_normalizes_usage_account() {
    let parsed = parse_cur_line(&consolidated_cur_line());
    assert_eq!(
        parsed.as_ref().map(|line| line.payer_account()),
        Ok("123456789012"),
    );
    assert_eq!(
        parsed.as_ref().map(|line| line.usage_account()),
        Ok(Some("210987654321")),
    );
    assert_eq!(
        parsed.as_ref().map(|line| line.amount().scaled_units()),
        Ok(234_500_000_000),
    );
    let normalized = parsed.as_ref().map(normalize_cur_line);
    assert_eq!(
        normalized,
        Ok(normalize_cur_resource_identity(
            "210987654321",
            "us-east-1",
            "Amazon Elastic Compute Cloud - Compute",
            Some("i-0123ABcd"),
        )),
    );
    assert!(matches!(
        normalized,
        Ok(CurResourceIdentity::Matched(key)) if key.account().as_str() == "210987654321"
    ));
}

fn priced_cur2_row() -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number: 23,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m7i.large"),
        usage_start: Some("2026-01-05T12:30:00Z"),
        usage_end: Some("2026-01-05T13:30:00Z"),
        usage_amount: Some("2.5"),
        amount: Some("23.45"),
        currency: Some("USD"),
        resource_id: Some("i-0123ABcd"),
        bedrock_model: None,
    }
}

#[test]
fn priced_cur2_identity_replays_without_losing_usage_payer_or_amount() {
    let row = priced_cur2_row();
    let first = adapt_cur2_row(&row).expect("valid priced CUR2 row");
    assert_eq!(first.normalized().payer_account(), "123456789012");
    assert_eq!(first.normalized().usage_account(), Some("210987654321"));
    assert_eq!(first.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(first.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(first.amount().scaled_units(), 234_500_000_000);
    let first_identity = normalize_cur_line(first.normalized());
    assert_eq!(matched_fields(&first_identity), Some(("ec2", "i-0123ABcd")),);
    assert!(matches!(
        &first_identity,
        CurResourceIdentity::Matched(key)
            if key.account().as_str() == "210987654321"
                && key.region().as_str() == "us-east-1"
                && key.service().as_str() == "ec2"
                && key.resource_id().as_str() == "i-0123ABcd"
    ));

    let replay = adapt_cur2_row(&row).expect("replayed priced CUR2 row");
    assert_eq!(replay.normalized().payer_account(), "123456789012");
    assert_eq!(replay.normalized().usage_account(), Some("210987654321"));
    assert_eq!(replay.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(replay.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(replay.amount().scaled_units(), 234_500_000_000);
    assert_eq!(normalize_cur_line(replay.normalized()), first_identity);

    for (product, expected) in [
        ("AmazonEC2", "ec2"),
        ("ebs", "ec2"),
        ("Amazon Elastic Block Store", "ec2"),
    ] {
        let volume = Cur2ExportRow {
            service: Some(product),
            resource_id: Some("vol-ABcd"),
            amount: Some("-0.25"),
            ..row
        };
        let adapted = adapt_cur2_row(&volume).expect("priced volume");
        assert_eq!(
            matched_fields(&normalize_cur_line(adapted.normalized())),
            Some((expected, "vol-ABcd"))
        );
        assert_eq!(adapted.amount().scaled_units(), -2_500_000_000);
    }
    let adjacent = adapt_cur2_row(&Cur2ExportRow {
        service: Some("AmazonEC2x"),
        ..row
    })
    .expect("unmapped product");
    assert_eq!(
        normalize_cur_line(adjacent.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    let invalid = Cur2ExportRow {
        amount: None,
        ..row
    };
    assert_eq!(
        adapt_cur2_row(&invalid),
        Err(Cur2AdapterError::InvalidRequiredField {
            row_number: 23,
            field: RequiredField::Amount,
            state: FieldState::Missing,
        })
    );
    let replay_after_invalid = adapt_cur2_row(&row);
    assert_eq!(replay_after_invalid, Ok(first));
    assert_eq!(
        replay_after_invalid
            .as_ref()
            .map(|line| normalize_cur_line(line.normalized()))
            .as_ref(),
        Ok(&first_identity)
    );
    for blank in ["", " \u{2003}\u{00a0}"] {
        let blank_line = adapt_cur2_row(&Cur2ExportRow {
            resource_id: Some(blank),
            ..row
        })
        .expect("blank resource on priced CUR2 row");
        assert_eq!(blank_line.normalized().payer_account(), "123456789012");
        assert_eq!(
            blank_line.normalized().usage_account(),
            Some("210987654321")
        );
        assert_eq!(blank_line.normalized().usage(), "BoxUsage:m7i.large");
        assert_eq!(blank_line.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(blank_line.amount(), first.amount());
        assert_eq!(
            normalize_cur_line(blank_line.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId),
        );
        let replay_after_blank = adapt_cur2_row(&row);
        assert_eq!(replay_after_blank, Ok(first));
        let replay_identity = replay_after_blank
            .as_ref()
            .map(|line| normalize_cur_line(line.normalized()));
        assert_eq!(replay_identity.as_ref(), Ok(&first_identity));
        assert_eq!(
            replay_identity.as_ref().map(matched_key_fields),
            Ok(Some(("210987654321", "us-east-1", "ec2", "i-0123ABcd",)))
        );
    }
}

#[test]
fn priced_cur2_west_region_replay_preserves_case_distinct_keys() {
    let west = Cur2ExportRow {
        region: Some("us-west-2"),
        ..priced_cur2_row()
    };
    let lower_row = Cur2ExportRow {
        resource_id: Some("i-0123abcd"),
        ..west
    };
    let mixed = cur2_identity(&west);
    let lower = cur2_identity(&lower_row);
    assert_eq!(
        mixed.as_ref().map(matched_key_fields),
        Ok(Some(("210987654321", "us-west-2", "ec2", "i-0123ABcd")))
    );
    assert_eq!(
        lower.as_ref().map(matched_key_fields),
        Ok(Some(("210987654321", "us-west-2", "ec2", "i-0123abcd")))
    );
    assert_ne!(mixed, lower);
    assert_eq!(cur2_identity(&west), mixed);
}

const ALB_ARN: &str = "arn:aws:elasticloadbalancing:us-west-2:210987654321:loadbalancer/app/inventory-seed-alb/50dc6c495c0c9188";
const TRUSTSTORE_ARN: &str =
    "arn:aws:elasticloadbalancing:us-west-2:210987654321:truststore/Example/50dc6c495c0c9188";
const ELB_LISTENER_ARN: &str = "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901";
const ELB_LISTENER_RULE_ARN: &str = "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901/1234567890123456";
const NLB_RULE_HEX_ARN: &str = "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/net/inventory-seed-nlb/1234567890abcdef/1234567890abcdef/aabbccdd11223344";
const NLB_RULE_DEFAULT_ARN: &str = "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/net/inventory-seed-nlb/1234567890abcdef/1234567890abcdef/default";
const OPENSEARCH_ARN: &str = "arn:aws:es:us-east-1:210987654321:domain/Orders";
const RDS_ARN: &str = "arn:aws:rds:us-east-1:123456789012:db:ProdDB";

const S3_USAGE_ARN: &str = "arn:aws:s3:::CostData/2026/Jan/CurReport.csv";
const PRICED_RDS_ARN: &str = "arn:aws:rds:us-east-1:210987654321:db:ProdDB";

#[test]
fn priced_cur2_provider_usage_controls_preserve_attribution_rejection_and_replay() {
    let controls = [
        (
            "AmazonEC2",
            "us-east-1",
            "BoxUsage:m7i.large",
            "i-0123ABcd",
            "ec2",
        ),
        (
            "AmazonS3",
            "us-east-1",
            "TimedStorage-ByteHrs",
            S3_USAGE_ARN,
            "s3",
        ),
        (
            "AmazonRDS",
            "us-east-1",
            "InstanceUsage:db.m6i.large",
            PRICED_RDS_ARN,
            "rds",
        ),
        (
            "AWSELB",
            "us-west-2",
            "LCUUsage",
            ALB_ARN,
            "elastic-load-balancing-v2",
        ),
    ];

    for (service, region, usage, resource_id, expected_service) in controls {
        let row = Cur2ExportRow {
            service: Some(service),
            region: Some(region),
            usage: Some(usage),
            resource_id: Some(resource_id),
            ..priced_cur2_row()
        };
        let line = adapt_cur2_row(&row).expect("provider-priced CUR2 control row");
        assert_eq!(line.normalized().payer_account(), "123456789012");
        assert_eq!(line.normalized().usage_account(), Some("210987654321"));
        assert_eq!(line.normalized().usage(), usage);
        assert_eq!(line.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(line.amount().scaled_units(), 234_500_000_000);
        assert_eq!(
            matched_key_fields(&normalize_cur_line(line.normalized())),
            Some(("210987654321", region, expected_service, resource_id)),
        );

        let replay = adapt_cur2_row(&row).expect("replayed provider-priced control row");
        assert_eq!(replay, line);
        assert_eq!(
            normalize_cur_line(replay.normalized()),
            normalize_cur_line(line.normalized())
        );

        let missing_amount = Cur2ExportRow {
            amount: None,
            ..row
        };
        assert_eq!(
            adapt_cur2_row(&missing_amount),
            Err(Cur2AdapterError::InvalidRequiredField {
                row_number: 23,
                field: RequiredField::Amount,
                state: FieldState::Missing,
            }),
        );
        assert_eq!(adapt_cur2_row(&row), Ok(line));

        if expected_service != "ec2" {
            let contradictory_service = Cur2ExportRow {
                service: Some("AmazonEC2"),
                ..row
            };
            let rejected = adapt_cur2_row(&contradictory_service)
                .expect("priced row remains available when its identity is unmatched");
            assert_eq!(rejected.normalized().payer_account(), "123456789012");
            assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
            assert_eq!(rejected.normalized().usage(), usage);
            assert_eq!(rejected.usage_amount(), line.usage_amount());
            assert_eq!(rejected.amount(), line.amount());
            assert_eq!(
                normalize_cur_line(rejected.normalized()),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            );
            assert_eq!(adapt_cur2_row(&row), Ok(line));
        }
    }
}

#[test]
fn priced_cur2_scoped_arn_omissions_reject_and_recover_without_losing_charges() {
    let cases = [
        (
            "AmazonRDS",
            "us-east-1",
            "AuroraGlobalDBReplicatedWriteIO",
            "arn:aws:rds::210987654321:global-cluster:orders",
            "arn:aws:rds::210987654321:global-cluster: ",
            "rds",
        ),
        (
            "AmazonEC2",
            "us-west-2",
            "EBS:SnapshotUsage",
            "arn:aws:ec2:us-west-2::snapshot/snap-0123456789abcdef0",
            "arn:aws:ec2:us-west-2::snapshot/",
            "ec2",
        ),
        (
            "AmazonEC2",
            "us-west-2",
            "BoxUsage:m7i.large",
            "arn:aws:ec2:us-west-2::image/ami-0123456789abcdef0",
            "arn:aws:ec2:us-west-2::image/",
            "ec2",
        ),
        (
            "AmazonS3",
            "us-east-1",
            "TimedStorage-ByteHrs",
            "arn:aws:s3:::CostData/2026/Jan/CurReport.csv",
            "arn:aws:s3:::/Key",
            "s3",
        ),
        (
            "AmazonS3",
            "us-east-1",
            "TimedStorage-ByteHrs",
            "arn:aws:s3:::CostData/2026/Jan/CurReport.csv",
            "arn:aws:s3:::storage-lens/inventory-seed-lens",
            "s3",
        ),
    ];

    for &(service, region, usage, accepted_resource_id, invalid_resource_id, expected_service) in
        &cases
    {
        let accepted_row = Cur2ExportRow {
            service: Some(service),
            region: Some(region),
            usage: Some(usage),
            resource_id: Some(accepted_resource_id),
            ..priced_cur2_row()
        };
        let accepted = adapt_cur2_row(&accepted_row).expect("priced scoped ARN control row");
        let accepted_identity = normalize_cur_line(accepted.normalized());
        assert_eq!(
            matched_key_fields(&accepted_identity),
            Some((
                "210987654321",
                region,
                expected_service,
                accepted_resource_id
            )),
        );
        assert_eq!(accepted.normalized().payer_account(), "123456789012");
        assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
        assert_eq!(accepted.normalized().usage(), usage);
        assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

        let invalid_row = Cur2ExportRow {
            resource_id: Some(invalid_resource_id),
            ..accepted_row
        };
        let invalid = adapt_cur2_row(&invalid_row).expect("invalid ARN remains a priced row");
        assert_eq!(
            normalize_cur_line(invalid.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "service: {service}; resource ID: {invalid_resource_id}"
        );
        assert_eq!(invalid.normalized().payer_account(), "123456789012");
        assert_eq!(invalid.normalized().usage_account(), Some("210987654321"));
        assert_eq!(invalid.normalized().usage(), usage);
        assert_eq!(invalid.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(invalid.amount().scaled_units(), 234_500_000_000);

        let recovery = adapt_cur2_row(&accepted_row).expect("scoped ARN recovery");
        assert_eq!(recovery, accepted);
        assert_eq!(normalize_cur_line(recovery.normalized()), accepted_identity);
    }
}

#[test]
fn priced_cur2_rds_tenant_snapshot_and_s3_express_grammar_replay_exactly() {
    let cases: &[(&str, &str, &str, &str, &str, &[&str])] = &[
        (
            "AmazonRDS",
            "us-east-1",
            "SnapshotUsage",
            "rds",
            "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example",
            &[
                "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders",
                "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example:extra",
                "arn:aws:rds:us-west-2:123456789012:snapshot-tenant-database:Orders:tdb-Example",
                "arn:aws:rds:us-east-1:210987654321:snapshot-tenant-database:Orders:tdb-Example",
            ],
        ),
        (
            "AmazonS3",
            "us-east-1",
            "Requests-Tier1",
            "s3",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3",
            &[
                "arn:aws:s3express:us-east-1:123456789012:accesspoint/example",
                "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3/extra",
                "arn:aws:s3express:us-west-2:123456789012:accesspoint/example--use1-az4--xa-s3",
                "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3",
                "arn:aws:s3express:us-east-1:123456789012:bucket/example--use1-az4--xa-s3",
                "arn:aws:s3express::123456789012:accesspoint/example--use1-az4--xa-s3",
                "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3:extra",
            ],
        ),
    ];

    for &(service, region, usage, expected_service, resource_id, invalid_ids) in cases {
        let row = Cur2ExportRow {
            service: Some(service),
            usage_account: Some("123456789012"),
            region: Some(region),
            usage: Some(usage),
            resource_id: Some(resource_id),
            ..priced_cur2_row()
        };
        let direct_identity =
            normalize_cur_resource_identity("123456789012", region, service, Some(resource_id));
        let expected_fields = Some(("123456789012", region, expected_service, resource_id));
        let parsed = parse_cur_line(&raw_line(service, Some(resource_id)))
            .expect("accepted resource parses through the CUR line boundary");
        assert_eq!(parsed.amount().scaled_units(), 12_500_000_000);
        assert_eq!(
            matched_key_fields(&normalize_cur_line(&parsed)),
            expected_fields,
        );
        assert_eq!(matched_key_fields(&direct_identity), expected_fields);
        assert_eq!(
            cur2_identity(&row).as_ref().map(matched_key_fields),
            Ok(expected_fields),
        );

        if service == "AmazonRDS" {
            for control in ('\0'..='\u{1f}').chain('\u{7f}'..='\u{9f}') {
                let resource = format!(
                    "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb{control}Example"
                );
                assert_eq!(
                    normalize_cur_resource_identity(
                        "123456789012",
                        region,
                        service,
                        Some(&resource)
                    ),
                    CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId),
                    "{control:?}",
                );
            }
            assert_eq!(
                normalize_cur_resource_identity(
                    "123456789012",
                    region,
                    service,
                    Some("arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:\t"),
                ),
                CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId),
            );
        }
        let accepted = adapt_cur2_row(&row).expect("priced RDS or S3 Express row");
        assert_eq!(accepted.normalized().payer_account(), "123456789012");
        assert_eq!(accepted.normalized().usage_account(), Some("123456789012"));
        assert_eq!(accepted.normalized().usage(), usage);
        assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);
        assert_eq!(
            matched_key_fields(&normalize_cur_line(accepted.normalized())),
            expected_fields,
        );

        for &invalid_id in invalid_ids {
            let invalid_direct =
                normalize_cur_resource_identity("123456789012", region, service, Some(invalid_id));
            assert_eq!(
                invalid_direct,
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                "invalid resource ID: {invalid_id}",
            );

            let invalid_row = Cur2ExportRow {
                resource_id: Some(invalid_id),
                ..row
            };
            let rejected = adapt_cur2_row(&invalid_row)
                .expect("invalid resource identity remains a priced row");
            assert_eq!(rejected.resource_id(), Some(invalid_id));
            assert_eq!(rejected.normalized().payer_account(), "123456789012");
            assert_eq!(rejected.normalized().usage_account(), Some("123456789012"));
            assert_eq!(rejected.normalized().usage(), usage);
            assert_eq!(rejected.usage_amount().scaled_units(), 25_000_000_000);
            assert_eq!(rejected.amount().scaled_units(), 234_500_000_000);
            assert_eq!(
                normalize_cur_line(rejected.normalized()),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                "invalid resource ID: {invalid_id}",
            );

            let parsed_invalid = parse_cur_line(&raw_line(service, Some(invalid_id)))
                .expect("invalid identity remains a parsed, priced CUR line");
            assert_eq!(parsed_invalid.amount().scaled_units(), 12_500_000_000);
            assert_eq!(
                normalize_cur_line(&parsed_invalid),
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                "invalid resource ID: {invalid_id}",
            );
            assert_eq!(
                parse_cur_line(&raw_line(service, Some(resource_id))),
                Ok(parsed),
            );

            let replay = adapt_cur2_row(&row).expect("accepted identity replays after rejection");
            assert_eq!(replay, accepted);
            assert_eq!(
                normalize_cur_line(replay.normalized()),
                direct_identity,
                "resource ID: {resource_id}",
            );
            assert_eq!(replay.usage_amount().scaled_units(), 25_000_000_000);
            assert_eq!(replay.amount().scaled_units(), 234_500_000_000);
        }
    }
}

#[test]
fn priced_cur2_s3express_access_point_grammar_rejects_malformed_names_then_recovers() {
    const REGION: &str = "us-east-1";
    const ACCOUNT: &str = "123456789012";
    const SERVICE: &str = "AmazonS3";
    const USAGE: &str = "Requests-Tier1";
    const ACCESS_POINT_ARN: &str =
        "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3";

    let accepted_row = Cur2ExportRow {
        service: Some(SERVICE),
        usage_account: Some(ACCOUNT),
        region: Some(REGION),
        usage: Some(USAGE),
        resource_id: Some(ACCESS_POINT_ARN),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("valid S3 Express access point row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    let expected_fields = Some((ACCOUNT, REGION, "s3", ACCESS_POINT_ARN));
    assert_eq!(matched_key_fields(&accepted_identity), expected_fields);
    assert_eq!(
        normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(ACCESS_POINT_ARN)),
        accepted_identity,
    );
    let parsed = parse_cur_line(&raw_line(SERVICE, Some(ACCESS_POINT_ARN)))
        .expect("valid access point parses through the CUR line boundary");
    assert_eq!(
        matched_key_fields(&normalize_cur_line(&parsed)),
        expected_fields
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some(ACCOUNT));
    assert_eq!(accepted.normalized().usage(), USAGE);
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    for (arn_region, accepted_name) in [
        (REGION, "example--use1-az4--xa-s3"),
        (REGION, "example--use1-az10--xa-s3"),
        ("us-west-2", "example--usw2-lax1-az1--xa-s3"),
        (REGION, "ab-1cd--use1-az4--xa-s3"),
        (REGION, "ab--cd--use1-az4--xa-s3"),
        (REGION, "example---inner--use1-az4--xa-s3"),
    ] {
        let arn = format!("arn:aws:s3express:{arn_region}:{ACCOUNT}:accesspoint/{accepted_name}");
        let identity = normalize_cur_resource_identity(ACCOUNT, arn_region, SERVICE, Some(&arn));
        let fields = Some((ACCOUNT, arn_region, "s3", arn.as_str()));
        assert_eq!(
            matched_key_fields(&identity),
            fields,
            "accepted name: {accepted_name}"
        );
        let raw = raw_line(SERVICE, Some(&arn));
        let parsed_parsed = parse_cur_line(&RawCurLine {
            region: arn_region,
            ..raw
        })
        .expect("valid zone form parses through the CUR line boundary");
        assert_eq!(
            matched_key_fields(&normalize_cur_line(&parsed_parsed)),
            fields
        );
    }

    for (base_len, accepted_name) in [(2, false), (3, true), (50, true), (51, false)] {
        let base = "a".repeat(base_len);
        let name = format!("{base}--use1-az4--xa-s3");
        let arn = format!("arn:aws:s3express:{REGION}:{ACCOUNT}:accesspoint/{name}");
        let identity = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(&arn));
        if accepted_name {
            assert_eq!(
                matched_key_fields(&identity),
                Some((ACCOUNT, REGION, "s3", arn.as_str())),
                "base length: {base_len}",
            );
        } else {
            assert_eq!(
                identity,
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                "base length: {base_len}",
            );
        }
    }

    for invalid_name in [
        "example",
        "example--use1-az4--x-s3",
        "example--use1-az4--s3",
        "example---use1-az4--xa-s3",
        "example--use1-az4---xa-s3",
        "example--use1-az4--xa-s3-",
        "-example--use1-az4--xa-s3",
        "example--bad-az4--xa-s3",
        "example--use1-az--xa-s3",
        "example--use1-az0--xa-s3",
        "example--use1-az00--xa-s3",
        "example--Use1-az4--xa-s3",
        "example--use1--az4--xa-s3",
        "example--usw2-lax1-az1--xa-s3",
        "exa_mple--use1-az4--xa-s3",
    ] {
        let invalid_arn =
            format!("arn:aws:s3express:{REGION}:{ACCOUNT}:accesspoint/{invalid_name}");
        let unmatched = CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService);
        assert_eq!(
            normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(&invalid_arn)),
            unmatched,
            "invalid access point: {invalid_name}",
        );

        let invalid_row = Cur2ExportRow {
            resource_id: Some(&invalid_arn),
            ..accepted_row
        };
        let rejected =
            adapt_cur2_row(&invalid_row).expect("malformed access point remains a priced CUR2 row");
        assert_eq!(rejected.resource_id(), Some(invalid_arn.as_str()));
        assert_eq!(rejected.normalized().payer_account(), "123456789012");
        assert_eq!(rejected.normalized().usage_account(), Some(ACCOUNT));
        assert_eq!(rejected.normalized().usage(), USAGE);
        assert_eq!(rejected.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(rejected.amount().scaled_units(), 234_500_000_000);
        assert_eq!(
            normalize_cur_line(rejected.normalized()),
            unmatched,
            "invalid access point: {invalid_name}",
        );

        let parsed_invalid = parse_cur_line(&raw_line(SERVICE, Some(&invalid_arn)))
            .expect("malformed identity remains a parsed, priced CUR line");
        assert_eq!(parsed_invalid.amount().scaled_units(), 12_500_000_000);
        assert_eq!(normalize_cur_line(&parsed_invalid), unmatched);

        let recovery = adapt_cur2_row(&accepted_row)
            .expect("valid access point recovers after malformed identity");
        assert_eq!(recovery, accepted);
        assert_eq!(normalize_cur_line(recovery.normalized()), accepted_identity);
        assert_eq!(
            matched_key_fields(&normalize_cur_line(recovery.normalized())),
            expected_fields
        );
        assert_eq!(recovery.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(recovery.amount().scaled_units(), 234_500_000_000);
    }
}

#[test]
fn cur2_service_aliases_resolve_to_inventory_scopes() {
    let cases: &[(&[&str], &str, &str, &str)] = &[
        (&["EC2"], "us-west-2", "i-1", "ec2"),
        (
            &[
                "AmazonES",
                "Amazon OpenSearch Service",
                "Amazon Elasticsearch Service",
                "opensearch",
                "es",
            ],
            "us-west-2",
            "domain/inventory-seed-domain",
            "opensearch",
        ),
        (
            &["AmazonCloudFront", "Amazon CloudFront", "cloudfront"],
            "global",
            "EDFDVBD6EXAMPLE",
            "cloudfront",
        ),
        (
            &["AmazonRoute53", "Amazon Route 53", "route-53"],
            "global",
            "/hostedzone/Z1D633PJN98FT9",
            "route-53",
        ),
        (
            &["elastic-load-balancing"],
            "us-west-2",
            "inventory-seed-classic",
            "elastic-load-balancing",
        ),
        (
            &[
                "AWSELB",
                "Elastic Load Balancing",
                "Amazon Elastic Load Balancing",
                "elastic-load-balancing-v2",
            ],
            "us-west-2",
            ALB_ARN,
            "elastic-load-balancing-v2",
        ),
        (
            &[
                "AWSELB",
                "Elastic Load Balancing",
                "Amazon Elastic Load Balancing",
                "elastic-load-balancing-v2",
            ],
            "us-west-2",
            TRUSTSTORE_ARN,
            "elastic-load-balancing-v2",
        ),
        (
            &[
                "AWSELB",
                "Elastic Load Balancing",
                "Amazon Elastic Load Balancing",
                "elastic-load-balancing-v2",
            ],
            "us-west-2",
            ELB_LISTENER_ARN,
            "elastic-load-balancing-v2",
        ),
        (
            &[
                "AWSELB",
                "Elastic Load Balancing",
                "Amazon Elastic Load Balancing",
                "elastic-load-balancing-v2",
            ],
            "us-west-2",
            ELB_LISTENER_RULE_ARN,
            "elastic-load-balancing-v2",
        ),
    ];
    for &(labels, region, resource_id, expected_service) in cases {
        for &label in labels {
            let row = Cur2ExportRow {
                service: Some(label),
                region: Some(region),
                resource_id: Some(resource_id),
                ..priced_cur2_row()
            };
            assert_eq!(
                cur2_identity(&row).as_ref().map(matched_key_fields),
                Ok(Some((
                    "210987654321",
                    region,
                    expected_service,
                    resource_id
                ))),
                "CUR2 service label: {label}"
            );
        }
    }
}

#[test]
fn priced_cur2_listener_and_rule_arns_preserve_key_fields_and_amounts() {
    let base = priced_cur2_row();
    for resource_id in [ELB_LISTENER_ARN, ELB_LISTENER_RULE_ARN] {
        for service in [
            "AWSELB",
            "Elastic Load Balancing",
            "Amazon Elastic Load Balancing",
            "elastic-load-balancing-v2",
        ] {
            let row = Cur2ExportRow {
                service: Some(service),
                region: Some("us-west-2"),
                resource_id: Some(resource_id),
                ..base
            };
            let line = adapt_cur2_row(&row).expect("priced ELBv2 listener or rule row");
            assert_eq!(line.normalized().payer_account(), "123456789012");
            assert_eq!(line.normalized().usage_account(), Some("210987654321"));
            assert_eq!(line.normalized().usage(), "BoxUsage:m7i.large");
            assert_eq!(line.usage_amount().scaled_units(), 25_000_000_000);
            assert_eq!(line.amount().scaled_units(), 234_500_000_000);
            assert_eq!(
                matched_key_fields(&normalize_cur_line(line.normalized())),
                Some((
                    "210987654321",
                    "us-west-2",
                    "elastic-load-balancing-v2",
                    resource_id,
                )),
            );
        }
    }
}

#[test]
fn priced_cur2_alb_indexed_rule_and_near_neighbor_preserve_pricing_and_replay() {
    const INDEXED_RULE_ARN: &str = "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901/1";
    const NEAR_NEIGHBOR_ARN: &str = "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901/1x";
    let row = Cur2ExportRow {
        service: Some("AWSELB"),
        region: Some("us-west-2"),
        usage: Some("LCUUsage"),
        resource_id: Some(INDEXED_RULE_ARN),
        ..priced_cur2_row()
    };
    let expected_fields = Some((
        "210987654321",
        "us-west-2",
        "elastic-load-balancing-v2",
        INDEXED_RULE_ARN,
    ));
    let public_identity = normalize_cur_resource_identity(
        "210987654321",
        "us-west-2",
        "AWSELB",
        Some(INDEXED_RULE_ARN),
    );
    assert_eq!(matched_key_fields(&public_identity), expected_fields);

    let valid = adapt_cur2_row(&row).expect("priced CUR2 indexed ALB rule row");
    let valid_identity = normalize_cur_line(valid.normalized());
    assert_eq!(matched_key_fields(&valid_identity), expected_fields);
    assert_eq!(valid.normalized().payer_account(), "123456789012");
    assert_eq!(valid.normalized().usage_account(), Some("210987654321"));
    assert_eq!(valid.normalized().usage(), "LCUUsage");
    assert_eq!(valid.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(valid.amount().scaled_units(), 234_500_000_000);

    let invalid_row = Cur2ExportRow {
        resource_id: Some(NEAR_NEIGHBOR_ARN),
        ..row
    };
    let invalid_public_identity = normalize_cur_resource_identity(
        "210987654321",
        "us-west-2",
        "AWSELB",
        Some(NEAR_NEIGHBOR_ARN),
    );
    assert_eq!(
        invalid_public_identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    let invalid = adapt_cur2_row(&invalid_row).expect("near-neighbor remains a priced CUR2 row");
    assert_eq!(invalid.resource_id(), Some(NEAR_NEIGHBOR_ARN));
    assert_eq!(invalid.normalized().payer_account(), "123456789012");
    assert_eq!(invalid.normalized().usage_account(), Some("210987654321"));
    assert_eq!(invalid.normalized().usage(), "LCUUsage");
    assert_eq!(invalid.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(invalid.amount().scaled_units(), 234_500_000_000);
    assert_eq!(
        normalize_cur_line(invalid.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );

    let replay = adapt_cur2_row(&row).expect("valid indexed rule replays after rejection");
    assert_eq!(replay, valid);
    assert_eq!(normalize_cur_line(replay.normalized()), valid_identity);
    assert_eq!(
        matched_key_fields(&normalize_cur_line(replay.normalized())),
        expected_fields
    );
    assert_eq!(replay.normalized().payer_account(), "123456789012");
    assert_eq!(replay.normalized().usage_account(), Some("210987654321"));
    assert_eq!(replay.normalized().usage(), "LCUUsage");
    assert_eq!(replay.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(replay.amount().scaled_units(), 234_500_000_000);
}

#[test]
fn priced_cur2_nlb_rule_default_and_hex_suffixes_replay_exactly()
-> Result<(), Box<dyn std::error::Error>> {
    let base = priced_cur2_row();
    let neighbors = [
        ("net", "defaultx"),
        ("net", "Default"),
        ("net", "aabbccdd1122334g"),
        ("net", "1"),
        ("app", "default"),
    ]
    .map(|(kind, suffix)| {
        format!("arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/{kind}/inventory-seed-nlb/1234567890abcdef/1234567890abcdef/{suffix}")
    });
    for resource_id in [NLB_RULE_DEFAULT_ARN, NLB_RULE_HEX_ARN] {
        for service in [
            "AWSELB",
            "Elastic Load Balancing",
            "Amazon Elastic Load Balancing",
            "elastic-load-balancing-v2",
        ] {
            let row = Cur2ExportRow {
                service: Some(service),
                region: Some("us-west-2"),
                resource_id: Some(resource_id),
                ..base
            };
            let line = adapt_cur2_row(&row)?;
            let identity = normalize_cur_line(line.normalized());
            assert_eq!(line.normalized().payer_account(), "123456789012");
            assert_eq!(line.normalized().usage_account(), Some("210987654321"));
            assert_eq!(line.normalized().usage(), "BoxUsage:m7i.large");
            assert_eq!(line.usage_amount().scaled_units(), 25_000_000_000);
            assert_eq!(line.amount().scaled_units(), 234_500_000_000);
            assert_eq!(
                matched_key_fields(&identity),
                Some((
                    "210987654321",
                    "us-west-2",
                    "elastic-load-balancing-v2",
                    resource_id,
                )),
            );
            let replay = adapt_cur2_row(&row)?;
            assert_eq!(replay, line);
            assert_eq!(normalize_cur_line(replay.normalized()), identity);
            for malformed in &neighbors {
                let invalid = Cur2ExportRow {
                    resource_id: Some(malformed),
                    ..row
                };
                let rejected = adapt_cur2_row(&invalid)?;
                assert_eq!(rejected.normalized().payer_account(), "123456789012");
                assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
                assert_eq!(rejected.usage_amount(), line.usage_amount());
                assert_eq!(rejected.amount(), line.amount());
                assert_eq!(
                    normalize_cur_line(rejected.normalized()),
                    CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
                    "{service}: {malformed}"
                );
                let recovery = adapt_cur2_row(&row)?;
                assert_eq!(recovery, line);
                assert_eq!(normalize_cur_line(recovery.normalized()), identity);
            }
        }
    }
    Ok(())
}

#[test]
fn amazon_es_alias_replays_after_same_row_amazonesx_rejection() {
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonES"),
        region: Some("us-east-1"),
        resource_id: Some(OPENSEARCH_ARN),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced AmazonES alias row");
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(accepted.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-east-1", "opensearch", OPENSEARCH_ARN,)),
    );

    let contradictory_row = Cur2ExportRow {
        resource_id: Some(RDS_ARN),
        ..accepted_row
    };
    let contradictory =
        adapt_cur2_row(&contradictory_row).expect("priced contradictory-service row");
    assert_eq!(contradictory.normalized().payer_account(), "123456789012");
    assert_eq!(
        contradictory.normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(contradictory.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(contradictory.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(contradictory.amount().scaled_units(), 234_500_000_000);
    assert_eq!(
        normalize_cur_line(contradictory.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );

    let recovery = adapt_cur2_row(&accepted_row).expect("AmazonES alias recovery");
    assert_eq!(recovery.normalized().payer_account(), "123456789012");
    assert_eq!(recovery.normalized().usage_account(), Some("210987654321"));
    assert_eq!(recovery.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(recovery.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(recovery.amount().scaled_units(), 234_500_000_000);
    assert_eq!(normalize_cur_line(recovery.normalized()), accepted_identity);
    assert_eq!(
        matched_key_fields(&normalize_cur_line(recovery.normalized())),
        Some(("210987654321", "us-east-1", "opensearch", OPENSEARCH_ARN,)),
    );

    let rejected_row = Cur2ExportRow {
        service: Some("AmazonESx"),
        ..accepted_row
    };
    let rejected = adapt_cur2_row(&rejected_row).expect("priced unknown-service row");
    assert_eq!(rejected.normalized().payer_account(), "123456789012");
    assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
    assert_eq!(rejected.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(rejected.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(rejected.amount().scaled_units(), 234_500_000_000);
    assert_eq!(
        normalize_cur_line(rejected.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );

    let replay_row = Cur2ExportRow {
        service: Some("AmazonES"),
        ..rejected_row
    };
    let replay = adapt_cur2_row(&replay_row).expect("priced AmazonES alias replay");
    assert_eq!(replay.normalized().payer_account(), "123456789012");
    assert_eq!(replay.normalized().usage_account(), Some("210987654321"));
    assert_eq!(replay.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(replay.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(replay.amount().scaled_units(), 234_500_000_000);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
    assert_eq!(
        matched_key_fields(&normalize_cur_line(replay.normalized())),
        Some(("210987654321", "us-east-1", "opensearch", OPENSEARCH_ARN,)),
    );
}

#[path = "aib03/scope.rs"]
mod scope;

#[test]
fn cur2_service_near_neighbors_and_ambiguous_elb_ids_stay_unmatched() {
    for (label, region, resource_id) in [
        ("EC2x", "us-west-2", "i-1"),
        ("Ec2", "us-west-2", "i-1"),
        ("Amazon CloudFrontx", "global", "EDFDVBD6EXAMPLE"),
        ("AmazonRoute53x", "global", "/hostedzone/Z1D633PJN98FT9"),
        ("AWSELBx", "us-west-2", ALB_ARN),
        ("AWSELB", "us-west-2", "inventory-seed-classic"),
        (
            "Elastic Load Balancing",
            "us-west-2",
            "inventory-seed-classic",
        ),
        (
            "Amazon Elastic Load Balancing",
            "us-west-2",
            "inventory-seed-classic",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:loadbalancer/app/inventory-seed-alb/",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:loadbalancer/apx/inventory-seed-alb/50dc6c495c0c9188",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancingx:us-west-2:210987654321:loadbalancer/app/inventory-seed-alb/50dc6c495c0c9188",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener/app/inventory-seed-alb/50dc6c495c0c9188",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener/apx/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener/app/inventory-seed-alb/50dc6c495c0c9188/not-a-listener-id",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901/extra",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/app/inventory-seed-alb/50dc6c495c0c9188/not-a-listener-id/1234567890123456",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901/1234",
        ),
        (
            "AWSELB",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/app/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901/1234567890123456/extra",
        ),
        (
            "elastic-load-balancing-v2",
            "us-west-2",
            "arn:aws:elasticloadbalancing:us-west-2:210987654321:listener-rule/apx/inventory-seed-alb/50dc6c495c0c9188/2aa3c4d5e6f78901/1234567890123456",
        ),
    ] {
        let row = Cur2ExportRow {
            service: Some(label),
            region: Some(region),
            resource_id: Some(resource_id),
            ..priced_cur2_row()
        };
        assert_eq!(
            cur2_identity(&row),
            Ok(CurResourceIdentity::Unmatched(
                UnmatchedReason::UnknownService
            )),
            "CUR2 service label: {label}; resource ID: {resource_id}"
        );
    }
}

#[test]
fn resource_byte_limit_counts_utf8_not_characters() {
    let id = "é".repeat(2048);
    let accepted =
        normalize_cur_resource_identity("210987654321", "us-east-1", "AmazonEC2", Some(&id));
    assert_eq!(matched_fields(&accepted), Some(("ec2", id.as_str())));
    assert_eq!(
        normalize_cur_resource_identity(
            "210987654321",
            "us-east-1",
            "AmazonEC2",
            Some(&format!("{id}x"))
        ),
        CurResourceIdentity::Unmatched(UnmatchedReason::ResourceIdTooLong)
    );
}

#[test]
fn realistic_s3_and_rds_resource_arns_remain_service_scoped_without_rewriting() {
    let s3_arn = "arn:aws:s3:::CostData/2026/Jan/CurReport.csv";
    let rds_arn = RDS_ARN;
    let s3 = normalize_cur_resource_identity(
        "123456789012",
        "us-east-1",
        "Amazon Simple Storage Service",
        Some(s3_arn),
    );
    let rds = normalize_cur_resource_identity(
        "123456789012",
        "us-east-1",
        "Amazon Relational Database Service",
        Some(rds_arn),
    );
    assert_eq!(matched_fields(&s3), Some(("s3", s3_arn)));
    assert_eq!(matched_fields(&rds), Some(("rds", rds_arn)));
    assert_ne!(
        normalize_cur_resource_identity(
            "123456789012",
            "us-east-1",
            "Amazon Simple Storage Service",
            Some("shared-id"),
        ),
        normalize_cur_resource_identity(
            "123456789012",
            "us-east-1",
            "Amazon Relational Database Service",
            Some("shared-id"),
        ),
    );
}

#[test]
fn same_resource_identifier_in_distinct_accounts_and_regions_remains_distinct() {
    let first =
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("i-0123ABcd"));
    let other_account =
        normalize_cur_resource_identity("210987654321", "us-east-1", "ec2", Some("i-0123ABcd"));
    let other_region =
        normalize_cur_resource_identity("123456789012", "us-west-2", "ec2", Some("i-0123ABcd"));
    assert_ne!(first, other_account);
    assert_ne!(first, other_region);
    assert_eq!(
        normalize_cur_resource_identity("", "us-east-1", "ec2", Some("i-0123ABcd")),
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingAccount)
    );
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "bad_region", "ec2", Some("i-0123ABcd"),),
        CurResourceIdentity::Unmatched(UnmatchedReason::InvalidRegion)
    );
}

#[test]
fn blank_identifier_is_unmatched_immediately_after_a_valid_identity() {
    let accepted =
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("i-0123ABcd"));
    assert_eq!(matched_fields(&accepted), Some(("ec2", "i-0123ABcd")));
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("")),
        CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId)
    );
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some(" \t\n")),
        CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId)
    );
    assert_eq!(
        normalize_cur_resource_identity(
            "123456789012",
            "us-east-1",
            "ec2",
            Some("\u{2003}\u{00a0}"),
        ),
        CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId)
    );
    assert_eq!(
        normalize_cur_resource_identity(
            "123456789012",
            "us-east-1",
            "ec2",
            Some(&" ".repeat(MAX_RESOURCE_ID_BYTES + 1)),
        ),
        CurResourceIdentity::Unmatched(UnmatchedReason::ResourceIdTooLong)
    );
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", None),
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
}

#[test]
fn case_variants_are_not_folded_or_merged() {
    let upper =
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("i-0123ABcd"));
    let lower =
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("i-0123abcd"));
    assert_eq!(matched_fields(&upper), Some(("ec2", "i-0123ABcd")));
    assert_eq!(matched_fields(&lower), Some(("ec2", "i-0123abcd")));
    assert_ne!(upper, lower);
}

#[test]
fn service_aliases_are_explicit_and_unknown_labels_never_get_guessed() {
    let ec2 = normalize_cur_resource_identity(
        "123456789012",
        "us-east-1",
        "Amazon Elastic Compute Cloud - Compute",
        Some("i-123"),
    );
    for service in ["AmazonEC2", "EBS", "volume"] {
        let identity =
            normalize_cur_resource_identity("123456789012", "us-east-1", service, Some("vol-123"));
        assert_eq!(matched_fields(&identity), Some(("ec2", "vol-123")));
    }
    let dynamodb = normalize_cur_resource_identity(
        "123456789012",
        "us-east-1",
        "Amazon DynamoDB",
        Some("table/Orders"),
    );
    let lambda = normalize_cur_resource_identity(
        "123456789012",
        "us-east-1",
        "AWS Lambda",
        Some("function:InvoiceWorker"),
    );
    assert_eq!(matched_fields(&ec2), Some(("ec2", "i-123")));
    assert_eq!(
        matched_fields(&dynamodb),
        Some(("dynamodb", "table/Orders"))
    );
    assert_eq!(
        matched_fields(&lambda),
        Some(("lambda", "function:InvoiceWorker"))
    );
    for service in [
        "AmazonEC2x",
        "AmazonEC2 - Compute",
        "Amazon Elastic Compute Cloud - Other",
        "Amazon Elastic Compute Cloud - Storage",
        "EBS-service",
        "volume-service",
    ] {
        assert_eq!(
            normalize_cur_resource_identity(
                "123456789012",
                "us-east-1",
                service,
                Some("resource-1"),
            ),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        );
    }
    assert_eq!(
        normalize_cur_resource_identity(
            "123456789012",
            "us-east-1",
            "New or unrecognized CUR service",
            Some("resource-1"),
        ),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
}

#[test]
fn exact_identity_byte_limit_is_accepted_and_adjacent_over_limit_is_unmatched() {
    let maximum = "x".repeat(MAX_RESOURCE_ID_BYTES);
    let over = format!("{maximum}x");
    let accepted =
        normalize_cur_resource_identity("123456789012", "us-east-1", "s3", Some(&maximum));
    assert_eq!(matched_fields(&accepted), Some(("s3", maximum.as_str())));
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "us-east-1", "s3", Some(&over)),
        CurResourceIdentity::Unmatched(UnmatchedReason::ResourceIdTooLong)
    );
}

#[test]
fn invalid_control_character_is_not_published_as_a_resource_key() {
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("i-123\n4"),),
        CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId)
    );
}

#[test]
fn invalid_blank_cur_row_is_rejected_after_valid_parse_without_a_partial_line() {
    let valid = parse_cur_line(&raw_line("ec2", Some("i-0123ABcd")));
    let valid_key =
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("i-0123ABcd"));
    assert_eq!(valid.as_ref().map(normalize_cur_line), Ok(valid_key));
    let blank = parse_cur_line(&raw_line("ec2", Some("")));
    assert_eq!(blank, Err(CurParseError::EmptyField(CurField::ResourceId)));
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some("")),
        CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId)
    );
    let whitespace = "\u{2003}\u{00a0}";
    assert_eq!(
        parse_cur_line(&raw_line("ec2", Some(whitespace))),
        Err(CurParseError::InvalidIdentity(CurField::ResourceId))
    );
    assert_eq!(
        normalize_cur_resource_identity("123456789012", "us-east-1", "ec2", Some(whitespace)),
        CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId)
    );
}

proptest! {
    #[test]
    fn accepted_identifier_is_repeatable_case_preserving_and_service_scoped(
        service in prop_oneof![
            Just("ec2"),
            Just("Amazon Elastic Compute Cloud"),
            Just("s3"),
            Just("Amazon Simple Storage Service"),
        ],
        identifier in "opaque-[A-Za-z0-9:/._-]{1,96}",
    ) {
        let first = normalize_cur_resource_identity(
            "123456789012", "us-east-1", service, Some(&identifier),
        );
        let second = normalize_cur_resource_identity(
            "123456789012", "us-east-1", service, Some(&identifier),
        );
        prop_assert_eq!(&first, &second);
        match &first {
            CurResourceIdentity::Matched(key) => {
                prop_assert_eq!(key.account().as_str(), "123456789012");
                prop_assert_eq!(key.region().as_str(), "us-east-1");
                prop_assert_eq!(key.resource_id().as_str(), identifier.as_str());
            }
            CurResourceIdentity::Unmatched(reason) => {
                prop_assert!(false, "accepted fixture became unmatched: {reason:?}");
            }
        }
        let expected_service = if service.contains("Compute Cloud") || service == "ec2" {
            "ec2"
        } else {
            "s3"
        };
        prop_assert_eq!(matched_fields(&first), Some((expected_service, identifier.as_str())));
        let rejected = normalize_cur_resource_identity(
            "123456789012", "us-east-1", service, Some(""),
        );
        prop_assert_eq!(
            rejected,
            CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId),
        );

        let exact_limit = "x".repeat(MAX_RESOURCE_ID_BYTES);
        let exact = normalize_cur_resource_identity(
            "123456789012", "us-east-1", service, Some(&exact_limit),
        );
        prop_assert_eq!(
            matched_fields(&exact),
            Some((expected_service, exact_limit.as_str())),
        );
        prop_assert_eq!(
            exact,
            normalize_cur_resource_identity(
                "123456789012", "us-east-1", service, Some(&exact_limit),
            ),
        );
        let over_limit = format!("{exact_limit}x");
        prop_assert_eq!(
            normalize_cur_resource_identity(
                "123456789012", "us-east-1", service, Some(&over_limit),
            ),
            CurResourceIdentity::Unmatched(UnmatchedReason::ResourceIdTooLong),
        );
    }
}
