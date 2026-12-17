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
        usage_account: "123456789012",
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
        usage_account: "210987654321",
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
        Ok("210987654321"),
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
    }
}

#[test]
fn priced_cur2_identity_replays_without_losing_usage_payer_or_amount() {
    let row = priced_cur2_row();
    let first = adapt_cur2_row(&row).expect("valid priced CUR2 row");
    assert_eq!(first.normalized().payer_account(), "123456789012");
    assert_eq!(first.normalized().usage_account(), "210987654321");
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
    assert_eq!(replay.normalized().usage_account(), "210987654321");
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
            .map(|line| normalize_cur_line(line.normalized())),
        Ok(first_identity)
    );
    let blank = Cur2ExportRow {
        resource_id: Some(""),
        ..row
    };
    let blank_line = adapt_cur2_row(&blank).expect("blank resource on priced CUR2 row");
    assert_eq!(blank_line.normalized().payer_account(), "123456789012");
    assert_eq!(blank_line.normalized().usage_account(), "210987654321");
    assert_eq!(blank_line.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(blank_line.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(blank_line.amount().scaled_units(), 234_500_000_000);
    assert_eq!(
        normalize_cur_line(blank_line.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId),
    );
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

#[test]
fn cur2_service_aliases_resolve_to_inventory_scopes() {
    let cases: &[(&[&str], &str, &str, &str)] = &[
        (&["EC2"], "us-west-2", "i-1", "ec2"),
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
                Ok(Some(("210987654321", region, expected_service, resource_id))),
                "CUR2 service label: {label}"
            );
        }
    }
}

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
    ] {
        let row = Cur2ExportRow {
            service: Some(label),
            region: Some(region),
            resource_id: Some(resource_id),
            ..priced_cur2_row()
        };
        assert_eq!(
            cur2_identity(&row),
            Ok(CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)),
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
    let rds_arn = "arn:aws:rds:us-east-1:123456789012:db:ProdDB";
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
    let whitespace = parse_cur_line(&raw_line("ec2", Some("\u{2003}\u{00a0}")));
    assert_eq!(
        whitespace.as_ref().map(normalize_cur_line),
        Ok(CurResourceIdentity::Unmatched(
            UnmatchedReason::BlankResourceId
        ))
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
        identifier in "[A-Za-z0-9:/._-]{1,96}",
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
