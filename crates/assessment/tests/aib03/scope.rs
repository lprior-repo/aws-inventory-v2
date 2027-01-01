use super::{
    ALB_ARN, Cur2ExportRow, CurResourceIdentity, RDS_ARN, RawCurLine, UnmatchedReason,
    adapt_cur2_row, matched_key_fields, normalize_cur_line, normalize_cur_resource_identity,
    parse_cur_line, priced_cur2_row, raw_line,
};
use inventory_assessment::finance::charge_category::{ChargeCategory, classify_cur_line};
use inventory_assessment::prices::p01::{Currency, Money};
use proptest::prelude::*;

#[test]
fn priced_cur2_scope_conflicts_do_not_discard_or_reassign_costs() {
    let extra = format!("{ALB_ARN}:extra");
    let cases = [
        (
            "AmazonRDS",
            "arn:aws:rds:us-west-2:210987654321:db:ProdDB",
            Some("rds"),
        ),
        ("AmazonRDS", RDS_ARN, None),
        (
            "AmazonRDS",
            "arn:aws-cn:rds:cn-north-1:123456789012:db:ProdDB",
            None,
        ),
        ("AmazonRDS", "db:ProdDB", Some("rds")),
        ("AmazonES", "domain/Orders", Some("opensearch")),
        ("AWSELB", ALB_ARN, Some("elastic-load-balancing-v2")),
        ("AWSELB", extra.as_str(), None),
        (
            "AmazonCloudFront",
            "arn:aws:cloudfront::210987654321:distribution/EAbC",
            Some("cloudfront"),
        ),
        (
            "AmazonCloudFront",
            "arn:aws:cloudfront:us-west-2:210987654321:distribution/EAbC",
            None,
        ),
    ];
    for (service, resource_id, expected) in cases.iter().copied().cycle().take(cases.len() * 2) {
        let row = Cur2ExportRow {
            service: Some(service),
            region: Some("us-west-2"),
            resource_id: Some(resource_id),
            ..priced_cur2_row()
        };
        let line = adapt_cur2_row(&row).expect("the charge remains priced");
        let identity = normalize_cur_line(line.normalized());
        match expected {
            Some(label) => assert_eq!(
                matched_key_fields(&identity),
                Some(("210987654321", "us-west-2", label, resource_id)),
            ),
            None => assert_eq!(
                identity,
                CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
            ),
        }
        assert_eq!(line.normalized().payer_account(), "123456789012");
        assert_eq!(line.normalized().usage_account(), Some("210987654321"));
        assert_eq!(line.normalized().usage(), "BoxUsage:m7i.large");
        assert_eq!(line.usage_amount().scaled_units(), 25_000_000_000);
        assert_eq!(line.amount().scaled_units(), 234_500_000_000);
    }
}

#[test]
fn priced_cur2_rds_arns_are_service_scoped_and_unsupported_aws_arns_replay_cleanly() {
    let rds_arn = "arn:aws:rds:us-east-1:210987654321:db:ProdDB";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonRDS"),
        region: Some("us-east-1"),
        resource_id: Some(rds_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced RDS row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-east-1", "rds", rds_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(accepted.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    let same_arn_other_service = Cur2ExportRow {
        service: Some("AmazonES"),
        ..accepted_row
    };
    let other_service =
        adapt_cur2_row(&same_arn_other_service).expect("priced cross-service RDS ARN row");
    assert_eq!(
        normalize_cur_line(other_service.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    assert_eq!(other_service.normalized().payer_account(), "123456789012");
    assert_eq!(
        other_service.normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(other_service.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(other_service.usage_amount(), accepted.usage_amount());
    assert_eq!(other_service.amount(), accepted.amount());
    let replay = adapt_cur2_row(&accepted_row).expect("RDS replay after service rejection");
    assert_eq!(replay, accepted);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);

    for unsupported_arn in [
        "arn:aws:cloudformation:us-east-1:210987654321:stack/worker/first",
        "arn:aws:iam::210987654321:role/Reader",
    ] {
        let unsupported_row = Cur2ExportRow {
            resource_id: Some(unsupported_arn),
            ..accepted_row
        };
        let unsupported = adapt_cur2_row(&unsupported_row)
            .expect("unsupported AWS ARN remains a priced CUR2 row");
        assert_eq!(
            normalize_cur_line(unsupported.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "unsupported AWS ARN: {unsupported_arn}"
        );
        assert_eq!(unsupported.normalized().payer_account(), "123456789012");
        assert_eq!(
            unsupported.normalized().usage_account(),
            Some("210987654321")
        );
        assert_eq!(unsupported.normalized().usage(), "BoxUsage:m7i.large");
        assert_eq!(unsupported.usage_amount(), accepted.usage_amount());
        assert_eq!(unsupported.amount(), accepted.amount());
        let next_replay = adapt_cur2_row(&accepted_row).expect("RDS replay after ARN rejection");
        assert_eq!(next_replay, accepted);
        assert_eq!(
            normalize_cur_line(next_replay.normalized()),
            accepted_identity
        );
    }
}

#[test]
fn priced_cur2_rds_db_arn_requires_a_nonblank_name_without_losing_charges() {
    let accepted_arn = "arn:aws:rds:us-east-1:210987654321:db:ProdDB";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonRDS"),
        region: Some("us-east-1"),
        resource_id: Some(accepted_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced RDS DB row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-east-1", "rds", accepted_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(accepted.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    let empty_identifier = Cur2ExportRow {
        resource_id: Some(""),
        ..accepted_row
    };
    let empty = adapt_cur2_row(&empty_identifier).expect("empty RDS identifier remains priced");
    assert_eq!(
        normalize_cur_line(empty.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId),
    );
    assert_eq!(empty.normalized().payer_account(), "123456789012");
    assert_eq!(empty.normalized().usage_account(), Some("210987654321"));
    assert_eq!(empty.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(empty.usage_amount(), accepted.usage_amount());
    assert_eq!(empty.amount(), accepted.amount());

    let replay = adapt_cur2_row(&accepted_row).expect("named RDS DB replay after empty identifier");
    assert_eq!(replay, accepted);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);

    for invalid_arn in [
        "arn:aws:rds:us-east-1:210987654321:db",
        "arn:aws:rds:us-east-1:210987654321:db:",
        "arn:aws:rds:us-east-1:210987654321:db: ",
    ] {
        let invalid_row = Cur2ExportRow {
            resource_id: Some(invalid_arn),
            ..accepted_row
        };
        let invalid = adapt_cur2_row(&invalid_row).expect("malformed RDS row remains priced");
        assert_eq!(
            normalize_cur_line(invalid.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "resource ID: {invalid_arn}"
        );
        assert_eq!(invalid.normalized().payer_account(), "123456789012");
        assert_eq!(invalid.normalized().usage_account(), Some("210987654321"));
        assert_eq!(invalid.normalized().usage(), "BoxUsage:m7i.large");
        assert_eq!(invalid.usage_amount(), accepted.usage_amount());
        assert_eq!(invalid.amount(), accepted.amount());

        let recovery = adapt_cur2_row(&accepted_row).expect("valid RDS DB recovery");
        assert_eq!(recovery, accepted);
        assert_eq!(normalize_cur_line(recovery.normalized()), accepted_identity);
        assert_eq!(
            matched_key_fields(&normalize_cur_line(recovery.normalized())),
            Some(("210987654321", "us-east-1", "rds", accepted_arn)),
        );
    }
}

#[test]
fn priced_cur2_rds_arn_components_preserve_fees_and_replay() {
    let accepted_id = "arn:aws:rds:us-east-1:210987654321:db:ProdDB";
    let accepted_row = Cur2ExportRow {
        line_item_type: Some("Fee"),
        service: Some("AmazonRDS"),
        usage: Some("RIFee"),
        currency: Some("EUR"),
        usage_amount: Some("0.5"),
        amount: Some("-7.5"),
        resource_id: Some(accepted_id),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced RDS fee row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-east-1", "rds", accepted_id)),
    );
    assert_eq!(accepted.line_item_type(), "Fee");
    assert_eq!(classify_cur_line(&accepted).category(), ChargeCategory::Fee);
    assert_eq!(accepted.normalized().usage(), "RIFee");
    assert_eq!(
        accepted.amount(),
        Money::new(-75_000_000_000, Currency::EUR)
    );
    assert_eq!(accepted.usage_amount().scaled_units(), 5_000_000_000);

    for known_id in [
        accepted_id,
        "arn:aws:rds::210987654321:global-cluster:orders",
        "arn:aws:rds:us-east-1:210987654321:snapshot:rds:orders-2026-01-01",
        "arn:aws:rds:us-east-1:210987654321:cluster-snapshot:rds:orders-2026-01-01",
    ] {
        let known_row = Cur2ExportRow {
            resource_id: Some(known_id),
            ..accepted_row
        };
        let known = adapt_cur2_row(&known_row).expect("known RDS ARN shape remains priced");
        assert_eq!(
            matched_key_fields(&normalize_cur_line(known.normalized())),
            Some(("210987654321", "us-east-1", "rds", known_id)),
        );
        assert_eq!(known.line_item_type(), "Fee");
        assert_eq!(
            known.usage_amount().scaled_units(),
            accepted.usage_amount().scaled_units()
        );
        assert_eq!(known.amount(), accepted.amount());
    }

    for malformed_id in [
        "arn:aws:rds:us-east-1:210987654321::",
        "arn:aws::us-east-1:210987654321:db:ProdDB",
        "arn:aws:rds:us-east-1::db:ProdDB",
        "arn:aws:rds:us-east-1:210987654321:db",
        "arn:aws:rds:us-east-1:210987654321:db:",
        "arn:aws:rds:us-east-1:210987654321:db:\u{2003}",
        "arn:aws:rds:us-east-1:210987654321:db::suffix",
        "arn:aws:rds::210987654321:db:ProdDB",
        "arn:aws:rds:us-east-1::db:ProdDB",
        "arn:aws:rds:\u{2003}:210987654321:db:ProdDB",
        "arn:aws:rds:us-east-1:\u{2003}:db:ProdDB",
        "arn:aws:rds:us-east-1:210987654321:\u{2003}:ProdDB",
        "arn:\u{2003}:rds:us-east-1:210987654321:db:ProdDB",
        "arn:aws:\u{2003}:us-east-1:210987654321:db:ProdDB",
        "arn:aws:rds::210987654321:global-cluster:",
        "arn:aws:rds::210987654321:global-cluster:orders:extra",
        "arn:aws:rds:us-east-1:210987654321:cluster:",
        "arn:aws:rds::210987654321:cluster:orders:extra",
        "arn:aws:rds:us-east-1:210987654321:snapshot:rds:orders:2026-01-01",
    ] {
        let malformed_row = Cur2ExportRow {
            resource_id: Some(malformed_id),
            ..accepted_row
        };
        let malformed = adapt_cur2_row(&malformed_row).expect("malformed ARN remains priced");
        assert_eq!(malformed.resource_id(), Some(malformed_id));
        assert_eq!(malformed.line_item_type(), "Fee");
        assert_eq!(
            classify_cur_line(&malformed).category(),
            ChargeCategory::Fee
        );
        assert_eq!(malformed.normalized().payer_account(), "123456789012");
        assert_eq!(malformed.normalized().usage_account(), Some("210987654321"));
        assert_eq!(malformed.normalized().usage(), "RIFee");
        assert_eq!(malformed.currency(), accepted.currency());
        assert_eq!(malformed.usage_amount(), accepted.usage_amount());
        assert_eq!(malformed.amount(), accepted.amount());
        assert_eq!(
            normalize_cur_line(malformed.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "resource ID: {malformed_id}",
        );
        let replay = adapt_cur2_row(&accepted_row).expect("fee replay after malformed ARN");
        assert_eq!(replay, accepted);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
    }

    for blank_id in ["", " \u{2003}\u{00a0}"] {
        let blank_row = Cur2ExportRow {
            resource_id: Some(blank_id),
            ..accepted_row
        };
        let blank = adapt_cur2_row(&blank_row).expect("blank identifier remains priced");
        assert_eq!(blank.resource_id(), None);
        assert_eq!(blank.line_item_type(), "Fee");
        assert_eq!(classify_cur_line(&blank).category(), ChargeCategory::Fee);
        assert_eq!(blank.currency(), accepted.currency());
        assert_eq!(blank.usage_amount(), accepted.usage_amount());
        assert_eq!(blank.amount(), accepted.amount());
        assert_eq!(
            normalize_cur_line(blank.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId),
        );
        let replay = adapt_cur2_row(&accepted_row).expect("fee replay after blank identifier");
        assert_eq!(replay, accepted);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
    }
}

#[test]
fn priced_cur2_s3express_access_point_requires_matching_account_and_region() {
    let access_point_arn =
        "arn:aws:s3express:us-west-2:210987654321:accesspoint/example--usw2-lax1-az1--xa-s3";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonS3"),
        region: Some("us-west-2"),
        usage: Some("Requests-Tier1"),
        resource_id: Some(access_point_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced S3 Express access-point row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-west-2", "s3", access_point_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(accepted.normalized().usage(), "Requests-Tier1");
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    let multi_digit_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az10--xa-s3";
    let multi_digit_row = Cur2ExportRow {
        region: Some("us-east-1"),
        resource_id: Some(multi_digit_arn),
        ..accepted_row
    };
    let multi_digit = adapt_cur2_row(&multi_digit_row).expect("multi-digit availability zone");
    assert_eq!(
        matched_key_fields(&normalize_cur_line(multi_digit.normalized())),
        Some(("210987654321", "us-east-1", "s3", multi_digit_arn)),
    );
    assert_eq!(multi_digit.usage_amount(), accepted.usage_amount());
    assert_eq!(multi_digit.amount(), accepted.amount());
    assert_eq!(multi_digit.currency(), accepted.currency());

    let local_zone_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--usw2-lax1-az1--xa-s3";
    let local_zone_identity = normalize_cur_resource_identity(
        "210987654321",
        "us-east-1",
        "AmazonS3",
        Some(local_zone_arn),
    );
    assert_eq!(
        local_zone_identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    let local_zone_row = Cur2ExportRow {
        region: Some("us-east-1"),
        resource_id: Some(local_zone_arn),
        ..accepted_row
    };
    let local_zone = adapt_cur2_row(&local_zone_row)
        .expect("mismatched local-zone S3 Express ARN remains a priced row");
    assert_eq!(
        normalize_cur_line(local_zone.normalized()),
        local_zone_identity
    );
    assert_eq!(
        local_zone.normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(local_zone.normalized().usage(), "Requests-Tier1");
    assert_eq!(local_zone.usage_amount(), accepted.usage_amount());
    assert_eq!(local_zone.amount(), accepted.amount());
    let recovery = adapt_cur2_row(&accepted_row).expect("local-zone rejection recovers");
    assert_eq!(recovery, accepted);
    assert_eq!(normalize_cur_line(recovery.normalized()), accepted_identity);

    for mismatched_arn in [
        "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3",
        "arn:aws:s3express:us-west-2:210987654321:accesspoint/example--use1-az4--xa-s3",
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--usw2-lax1-az1--xa-s3",
    ] {
        assert_eq!(
            normalize_cur_resource_identity(
                "210987654321",
                "us-east-1",
                "AmazonS3",
                Some(mismatched_arn),
            ),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "public normalization rejects S3 Express ARN scope: {mismatched_arn}",
        );
        let mismatched_row = Cur2ExportRow {
            resource_id: Some(mismatched_arn),
            ..accepted_row
        };
        let mismatched = adapt_cur2_row(&mismatched_row)
            .expect("wrong-scope S3 Express ARN remains a priced CUR2 row");
        assert_eq!(
            normalize_cur_line(mismatched.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "S3 Express ARN: {mismatched_arn}"
        );
        assert_eq!(mismatched.normalized().payer_account(), "123456789012");
        assert_eq!(
            mismatched.normalized().usage_account(),
            Some("210987654321")
        );
        assert_eq!(mismatched.normalized().usage(), "Requests-Tier1");
        assert_eq!(mismatched.usage_amount(), accepted.usage_amount());
        assert_eq!(mismatched.amount(), accepted.amount());

        let replay = adapt_cur2_row(&accepted_row).expect("matching S3 Express replay");
        assert_eq!(replay, accepted);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
    }
}

#[test]
fn priced_cur2_s3express_directory_bucket_reserved_prefixes_are_bucket_only() {
    let accepted_access_point_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3";
    let accepted_access_point_row = Cur2ExportRow {
        service: Some("AmazonS3"),
        region: Some("us-east-1"),
        usage: Some("Requests-Tier1"),
        resource_id: Some(accepted_access_point_arn),
        ..priced_cur2_row()
    };
    let accepted_access_point =
        adapt_cur2_row(&accepted_access_point_row).expect("priced S3 Express access-point row");
    let accepted_access_point_identity = normalize_cur_line(accepted_access_point.normalized());
    assert_eq!(
        matched_key_fields(&accepted_access_point_identity),
        Some(("210987654321", "us-east-1", "s3", accepted_access_point_arn)),
    );

    let accepted_bucket_arn =
        "arn:aws:s3express:us-east-1:210987654321:bucket/owned-a--use1-az4--x-s3";
    let accepted_bucket_row = Cur2ExportRow {
        resource_id: Some(accepted_bucket_arn),
        ..accepted_access_point_row
    };
    let accepted_bucket =
        adapt_cur2_row(&accepted_bucket_row).expect("priced directory-bucket row");
    let accepted_bucket_identity = normalize_cur_line(accepted_bucket.normalized());
    assert_eq!(
        matched_key_fields(&accepted_bucket_identity),
        Some(("210987654321", "us-east-1", "s3", accepted_bucket_arn)),
    );
    assert_eq!(accepted_bucket.normalized().payer_account(), "123456789012");
    assert_eq!(
        accepted_bucket.normalized().usage_account(),
        Some("210987654321")
    );
    assert_eq!(accepted_bucket.normalized().usage(), "Requests-Tier1");
    assert_eq!(
        accepted_bucket.usage_amount().scaled_units(),
        25_000_000_000
    );
    assert_eq!(accepted_bucket.amount().scaled_units(), 234_500_000_000);
    let parsed_bucket = parse_cur_line(&RawCurLine {
        usage_account: Some("210987654321"),
        ..raw_line("AmazonS3", Some(accepted_bucket_arn))
    })
    .expect("valid directory bucket remains a parseable CUR line");
    assert_eq!(normalize_cur_line(&parsed_bucket), accepted_bucket_identity);

    for reserved_prefix in ["xn--", "sthree-", "amzn-s3-demo-"] {
        let directory_bucket_arn = format!(
            "arn:aws:s3express:us-east-1:210987654321:bucket/{reserved_prefix}example--use1-az4--x-s3"
        );
        let rejected_row = Cur2ExportRow {
            resource_id: Some(&directory_bucket_arn),
            ..accepted_bucket_row
        };
        let rejected = adapt_cur2_row(&rejected_row)
            .expect("reserved-prefix directory bucket remains a priced row");
        assert_eq!(rejected.resource_id(), Some(directory_bucket_arn.as_str()));
        assert_eq!(
            normalize_cur_line(rejected.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "reserved directory-bucket prefix: {reserved_prefix}",
        );
        assert_eq!(rejected.normalized().payer_account(), "123456789012");
        assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
        assert_eq!(rejected.normalized().usage(), "Requests-Tier1");
        assert_eq!(rejected.usage_amount(), accepted_bucket.usage_amount());
        assert_eq!(rejected.amount(), accepted_bucket.amount());
        let parsed_reserved_bucket = parse_cur_line(&RawCurLine {
            usage_account: Some("210987654321"),
            resource_id: Some(&directory_bucket_arn),
            ..raw_line("AmazonS3", Some(&directory_bucket_arn))
        })
        .expect("reserved-prefix directory bucket is syntactically parseable");
        assert_eq!(
            normalize_cur_line(&parsed_reserved_bucket),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "reserved directory-bucket prefix parses but stays unmatched: {reserved_prefix}",
        );

        let replay = adapt_cur2_row(&accepted_bucket_row)
            .expect("valid directory bucket recovers after reserved-prefix rejection");
        assert_eq!(replay, accepted_bucket);
        assert_eq!(
            normalize_cur_line(replay.normalized()),
            accepted_bucket_identity
        );

        let access_point_arn = format!(
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/{reserved_prefix}example--use1-az4--xa-s3"
        );
        let access_point_row = Cur2ExportRow {
            resource_id: Some(&access_point_arn),
            ..accepted_access_point_row
        };
        let access_point = adapt_cur2_row(&access_point_row)
            .expect("directory-bucket reserved prefix does not reject an access point");
        assert_eq!(
            matched_key_fields(&normalize_cur_line(access_point.normalized())),
            Some(("210987654321", "us-east-1", "s3", access_point_arn.as_str())),
            "S3 Express access point with prefix {reserved_prefix}",
        );
        assert_eq!(access_point.amount(), accepted_access_point.amount());
        assert_eq!(
            access_point.usage_amount(),
            accepted_access_point.usage_amount()
        );
    }

    for (mismatched_arn, cur_region) in [
        (
            "arn:aws:s3express:us-west-2:210987654321:bucket/owned-a--use1-az4--x-s3",
            "us-west-2",
        ),
        (
            "arn:aws:s3express:us-east-1:210987654321:bucket/owned-a--usw2-lax1-az1--x-s3",
            "us-east-1",
        ),
        (
            "arn:aws:s3express:us-west-2:210987654321:bucket/owned-a--usw2-lax1-az1--x-s3",
            "us-east-1",
        ),
    ] {
        assert_eq!(
            normalize_cur_resource_identity(
                "210987654321",
                cur_region,
                "AmazonS3",
                Some(mismatched_arn),
            ),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "S3 Express directory-bucket ARN/CUR scope: {mismatched_arn} in {cur_region}",
        );
        let mismatched_row = Cur2ExportRow {
            region: Some(cur_region),
            resource_id: Some(mismatched_arn),
            ..accepted_bucket_row
        };
        let mismatched = adapt_cur2_row(&mismatched_row)
            .expect("wrong-scope directory-bucket ARN remains priced");
        assert_eq!(
            normalize_cur_line(mismatched.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "S3 Express directory-bucket CUR normalization: {mismatched_arn} in {cur_region}",
        );
        assert_eq!(mismatched.normalized().payer_account(), "123456789012");
        assert_eq!(
            mismatched.normalized().usage_account(),
            Some("210987654321")
        );
        assert_eq!(mismatched.normalized().usage(), "Requests-Tier1");
        assert_eq!(mismatched.usage_amount(), accepted_bucket.usage_amount());
        assert_eq!(mismatched.amount(), accepted_bucket.amount());

        let replay = adapt_cur2_row(&accepted_bucket_row)
            .expect("valid directory bucket recovers after scope rejection");
        assert_eq!(replay, accepted_bucket);
        assert_eq!(
            normalize_cur_line(replay.normalized()),
            accepted_bucket_identity
        );
    }
}

#[test]
fn priced_cur2_ambiguous_s3_bucket_object_arn_stays_unmatched_without_losing_charges() {
    let accepted_arn = "arn:aws:s3:us-west-2:210987654321:accesspoint/Example";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonS3"),
        region: Some("us-west-2"),
        usage: Some("Requests-Tier1"),
        resource_id: Some(accepted_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced S3 access-point row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-west-2", "s3", accepted_arn)),
    );

    let ambiguous_row = Cur2ExportRow {
        resource_id: Some("arn:aws:s3:::accesspoint/Example"),
        ..accepted_row
    };
    let ambiguous =
        adapt_cur2_row(&ambiguous_row).expect("ambiguous S3 ARN remains a priced CUR2 row");
    assert_eq!(
        normalize_cur_line(ambiguous.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    assert_eq!(ambiguous.normalized().payer_account(), "123456789012");
    assert_eq!(ambiguous.normalized().usage_account(), Some("210987654321"));
    assert_eq!(ambiguous.normalized().usage(), "Requests-Tier1");
    assert_eq!(ambiguous.usage_amount(), accepted.usage_amount());
    assert_eq!(ambiguous.amount(), accepted.amount());

    let replay = adapt_cur2_row(&accepted_row).expect("S3 access-point replay");
    assert_eq!(replay, accepted);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
}

#[test]
fn priced_cur2_rds_global_row_accepts_omitted_arn_region_but_rejects_literal_global() {
    let omitted_region_arn = "arn:aws:rds::210987654321:global-cluster:orders";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonRDS"),
        region: Some("global"),
        usage: Some("AuroraGlobalDBReplicatedWriteIO"),
        resource_id: Some(omitted_region_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced global-cluster row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "global", "rds", omitted_region_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(
        accepted.normalized().usage(),
        "AuroraGlobalDBReplicatedWriteIO"
    );
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    let literal_global_arn = Cur2ExportRow {
        resource_id: Some("arn:aws:rds:global:210987654321:global-cluster:orders"),
        ..accepted_row
    };
    let rejected = adapt_cur2_row(&literal_global_arn)
        .expect("region-bearing global ARN remains a priced row");
    assert_eq!(
        normalize_cur_line(rejected.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    assert_eq!(rejected.normalized().payer_account(), "123456789012");
    assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
    assert_eq!(
        rejected.normalized().usage(),
        "AuroraGlobalDBReplicatedWriteIO"
    );
    assert_eq!(rejected.usage_amount(), accepted.usage_amount());
    assert_eq!(rejected.amount(), accepted.amount());

    let recovery = adapt_cur2_row(&accepted_row).expect("omitted-region global ARN recovery");
    assert_eq!(recovery, accepted);
    assert_eq!(normalize_cur_line(recovery.normalized()), accepted_identity);
}

#[test]
fn priced_cur2_rds_global_cluster_omits_region_but_db_does_not() {
    let global_cluster_arn = "arn:aws:rds::210987654321:global-cluster:orders";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonRDS"),
        region: Some("us-east-1"),
        usage: Some("AuroraGlobalDBReplicatedWriteIO"),
        resource_id: Some(global_cluster_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced RDS global-cluster row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-east-1", "rds", global_cluster_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(
        accepted.normalized().usage(),
        "AuroraGlobalDBReplicatedWriteIO"
    );
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    let regionless_db = Cur2ExportRow {
        resource_id: Some("arn:aws:rds::210987654321:db:ProdDB"),
        ..accepted_row
    };
    let rejected = adapt_cur2_row(&regionless_db).expect("regionless RDS db remains priced");
    assert_eq!(
        normalize_cur_line(rejected.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    assert_eq!(rejected.normalized().payer_account(), "123456789012");
    assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
    assert_eq!(
        rejected.normalized().usage(),
        "AuroraGlobalDBReplicatedWriteIO"
    );
    assert_eq!(rejected.usage_amount(), accepted.usage_amount());
    assert_eq!(rejected.amount(), accepted.amount());

    let replay = adapt_cur2_row(&accepted_row).expect("global-cluster replay after db rejection");
    assert_eq!(replay, accepted);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
}

#[test]
fn priced_cur2_s3_access_points_require_an_account_and_replay() {
    let access_point_arn = "arn:aws:s3:us-west-2:210987654321:accesspoint/Example";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonS3"),
        region: Some("us-west-2"),
        usage: Some("Requests-Tier1"),
        resource_id: Some(access_point_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced S3 access-point row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-west-2", "s3", access_point_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(accepted.normalized().usage(), "Requests-Tier1");
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    let missing_account = Cur2ExportRow {
        resource_id: Some("arn:aws:s3:us-west-2::accesspoint/Example"),
        ..accepted_row
    };
    let rejected =
        adapt_cur2_row(&missing_account).expect("account-less access point remains priced");
    assert_eq!(
        normalize_cur_line(rejected.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    assert_eq!(rejected.normalized().payer_account(), "123456789012");
    assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
    assert_eq!(rejected.normalized().usage(), "Requests-Tier1");
    assert_eq!(rejected.usage_amount(), accepted.usage_amount());
    assert_eq!(rejected.amount(), accepted.amount());

    for missing_scope_arn in [
        "arn:aws:s3::210987654321:accesspoint/Example",
        "arn:aws:s3:::accesspoint/Example.mrap",
        "arn:aws:s3:::accesspoint:Example.mrap",
    ] {
        let missing_scope = Cur2ExportRow {
            resource_id: Some(missing_scope_arn),
            ..accepted_row
        };
        let next_rejected = adapt_cur2_row(&missing_scope)
            .expect("unscoped S3 access point remains a priced CUR2 row");
        assert_eq!(
            normalize_cur_line(next_rejected.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "unscoped S3 access point: {missing_scope_arn}"
        );
        assert_eq!(next_rejected.normalized().payer_account(), "123456789012");
        assert_eq!(
            next_rejected.normalized().usage_account(),
            Some("210987654321")
        );
        assert_eq!(next_rejected.normalized().usage(), "Requests-Tier1");
        assert_eq!(next_rejected.usage_amount(), accepted.usage_amount());
        assert_eq!(next_rejected.amount(), accepted.amount());
    }

    for mrap_arn in [
        "arn:aws:s3::210987654321:accesspoint/Example.mrap",
        "arn:aws:s3::210987654321:accesspoint:Example.mrap",
    ] {
        let mrap_row = Cur2ExportRow {
            resource_id: Some(mrap_arn),
            ..accepted_row
        };
        let mrap = adapt_cur2_row(&mrap_row).expect("priced S3 MRAP row");
        let mrap_identity = normalize_cur_line(mrap.normalized());
        assert_eq!(
            matched_key_fields(&mrap_identity),
            Some(("210987654321", "us-west-2", "s3", mrap_arn)),
            "MRAP ARN: {mrap_arn}"
        );
        assert_eq!(mrap.normalized().payer_account(), "123456789012");
        assert_eq!(mrap.normalized().usage_account(), Some("210987654321"));
        assert_eq!(mrap.normalized().usage(), "Requests-Tier1");
        assert_eq!(mrap.usage_amount(), accepted.usage_amount());
        assert_eq!(mrap.amount(), accepted.amount());
        let replay = adapt_cur2_row(&mrap_row).expect("S3 MRAP replay");
        assert_eq!(replay, mrap);
        assert_eq!(normalize_cur_line(replay.normalized()), mrap_identity);
    }

    let replay = adapt_cur2_row(&accepted_row).expect("access-point replay after scope rejection");
    assert_eq!(replay, accepted);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
}

#[test]
fn priced_cur2_missing_arn_partition_rejects_without_narrowing_vendor_opaque_ids() {
    let vendor_arn = "arn:vendor:custom:elsewhere:someone:ProdDB";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonRDS"),
        region: Some("us-east-1"),
        resource_id: Some(vendor_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced vendor opaque ARN row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-east-1", "rds", vendor_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(accepted.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    let missing_partition = Cur2ExportRow {
        resource_id: Some("arn::cloudformation:us-east-1:210987654321:stack/worker/first"),
        ..accepted_row
    };
    let rejected = adapt_cur2_row(&missing_partition).expect("malformed ARN remains priced");
    assert_eq!(
        normalize_cur_line(rejected.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
    );
    assert_eq!(rejected.normalized().payer_account(), "123456789012");
    assert_eq!(rejected.normalized().usage_account(), Some("210987654321"));
    assert_eq!(rejected.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(rejected.usage_amount(), accepted.usage_amount());
    assert_eq!(rejected.amount(), accepted.amount());

    let replay = adapt_cur2_row(&accepted_row).expect("vendor opaque replay after malformed ARN");
    assert_eq!(replay, accepted);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
}

#[test]
fn priced_cur2_rds_option_group_arns_reject_malformed_qualifiers_and_recover() {
    let accepted_arn = "arn:aws:rds:us-east-1:210987654321:og:default:oracle-ee-19";
    let accepted_row = Cur2ExportRow {
        service: Some("AmazonRDS"),
        region: Some("us-east-1"),
        resource_id: Some(accepted_arn),
        ..priced_cur2_row()
    };
    let accepted = adapt_cur2_row(&accepted_row).expect("priced RDS option-group row");
    let accepted_identity = normalize_cur_line(accepted.normalized());
    assert_eq!(
        matched_key_fields(&accepted_identity),
        Some(("210987654321", "us-east-1", "rds", accepted_arn)),
    );
    assert_eq!(accepted.normalized().payer_account(), "123456789012");
    assert_eq!(accepted.normalized().usage_account(), Some("210987654321"));
    assert_eq!(accepted.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(accepted.usage_amount().scaled_units(), 25_000_000_000);
    assert_eq!(accepted.amount().scaled_units(), 234_500_000_000);

    for malformed_arn in [
        "arn:aws:rds:us-east-1:210987654321:og:default::oracle-ee-19",
        "arn:aws:rds:us-east-1:210987654321:og:default:",
        "arn:aws:rds:us-east-1:210987654321:og:default:default:oracle-ee-19",
    ] {
        let malformed_row = Cur2ExportRow {
            resource_id: Some(malformed_arn),
            ..accepted_row
        };
        let malformed =
            adapt_cur2_row(&malformed_row).expect("malformed option-group ARN remains priced");
        assert_eq!(malformed.resource_id(), Some(malformed_arn));
        assert_eq!(
            normalize_cur_line(malformed.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "resource ID: {malformed_arn}",
        );
        assert_eq!(malformed.normalized().payer_account(), "123456789012");
        assert_eq!(malformed.normalized().usage_account(), Some("210987654321"));
        assert_eq!(malformed.normalized().usage(), "BoxUsage:m7i.large");
        assert_eq!(malformed.usage_amount(), accepted.usage_amount());
        assert_eq!(malformed.amount(), accepted.amount());

        let recovery = adapt_cur2_row(&accepted_row).expect("valid option-group recovery");
        assert_eq!(recovery, accepted);
        assert_eq!(normalize_cur_line(recovery.normalized()), accepted_identity);
    }
}

proptest! {
    #[test]
    fn rds_arns_are_bound_to_the_billed_account_and_region(
        name in "[A-Za-z][A-Za-z0-9]{0,20}",
        account in prop_oneof![Just("123456789012"), Just("210987654321")],
        region in prop_oneof![Just("us-east-1"), Just("us-west-2")],
    ) {
        let arn = format!("arn:aws:rds:{region}:{account}:db:{name}");
        let identity = normalize_cur_resource_identity("123456789012", "us-east-1", "AmazonRDS", Some(&arn));
        if account == "123456789012" && region == "us-east-1" {
            prop_assert_eq!(matched_key_fields(&identity), Some((account, region, "rds", arn.as_str())));
        } else {
            prop_assert_eq!(identity, CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService));
        }
    }
}
