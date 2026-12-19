use super::*;
use inventory_assessment::finance::resource_identity::CurResourceKey;
use std::collections::HashMap;

fn priced_resource_row<'a>(
    row_number: usize,
    service: &'a str,
    region: &'a str,
    resource_id: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        service: Some(service),
        region: Some(region),
        resource_id: Some(resource_id),
        ..row(row_number, Some(resource_id), "1.5", "0.1234567890")
    }
}

fn assert_priced_resource(line: &Cur2Line<'_>) {
    assert_eq!(line.normalized().payer_account(), "123456789012");
    assert_eq!(line.normalized().usage_account(), Some("210987654321"));
    assert_eq!(line.normalized().usage(), "BoxUsage:m7i.large");
    assert_eq!(line.usage_amount().scaled_units(), 15_000_000_000);
    assert_eq!(line.amount().scaled_units(), 1_234_567_890);
}

fn assert_named_key(
    identity: &CurResourceIdentity,
    resource_id: &str,
    service: &str,
    region: &str,
) {
    assert_resource_key(identity, "210987654321", region, service, resource_id);
}

fn matched_resource_key(identity: &CurResourceIdentity) -> &CurResourceKey {
    match identity {
        CurResourceIdentity::Matched(key) => key,
        CurResourceIdentity::Unmatched(reason) => {
            panic!("expected matched resource key, got {reason:?}")
        }
    }
}

fn assert_resource_key(
    identity: &CurResourceIdentity,
    account: &str,
    region: &str,
    service: &str,
    resource_id: &str,
) {
    assert!(matches!(
        identity,
        CurResourceIdentity::Matched(key)
            if key.account().as_str() == account
                && key.region().as_str() == region
                && key.service().as_str() == service
                && key.resource_id().as_str() == resource_id
    ));
}

fn s3express_billing_key(
    row: &Cur2ExportRow<'_>,
    expected_amount_scaled: i128,
) -> CurResourceIdentity {
    let line = adapt_cur2_row(row).expect("S3 Express billing row remains priced");
    let charge = classify_cur_line(&line);
    assert_eq!(charge.category(), ChargeCategory::Usage);
    assert_eq!(
        charge.line().amount().scaled_units(),
        expected_amount_scaled
    );
    normalize_cur_line(charge.line().normalized())
}

fn join_s3express_billing_charge<'a>(
    billing_join: &mut HashMap<&'a CurResourceKey, i128>,
    raw_candidates: &HashMap<&str, ()>,
    identity: &'a CurResourceIdentity,
    raw_resource_id: &str,
    amount_scaled: i128,
) -> bool {
    match identity {
        CurResourceIdentity::Matched(key)
            if key.resource_id().as_str() == raw_resource_id
                && raw_candidates.contains_key(raw_resource_id) =>
        {
            *billing_join.entry(key).or_insert(0) += amount_scaled;
            true
        }
        CurResourceIdentity::Matched(_) | CurResourceIdentity::Unmatched(_) => false,
    }
}

fn assert_s3express_accesspoint_matches(
    row_number: usize,
    accesspoint_arn: &str,
) -> CurResourceIdentity {
    let row = priced_resource_row(row_number, "AmazonS3", "us-east-1", accesspoint_arn);
    let line = adapt_cur2_row(&row).expect("valid S3 Express access point remains priced");
    let identity = normalize_cur_line(line.normalized());
    assert_named_key(&identity, accesspoint_arn, "s3", "us-east-1");
    assert_priced_resource(&line);
    assert_eq!(line.amount().scaled_units(), 1_234_567_890);
    identity
}

fn assert_s3express_accesspoint_is_unmatched(row_number: usize, accesspoint_arn: &str) {
    let row = priced_resource_row(row_number, "AmazonS3", "us-east-1", accesspoint_arn);
    let line = adapt_cur2_row(&row).expect("invalid access point ARN keeps its charge");
    assert_eq!(line.resource_id(), Some(accesspoint_arn));
    assert_eq!(
        normalize_cur_line(line.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
        "resource ID: {accesspoint_arn}"
    );
    assert_priced_resource(&line);
    assert_eq!(line.amount().scaled_units(), 1_234_567_890);
}

#[test]
fn priced_cur2_rds_db_arns_distinguish_named_from_missing_or_empty_and_replay() {
    let named_arn = "arn:aws:rds:us-east-1:210987654321:db:ProdDB";
    let named_row = priced_resource_row(401, "AmazonRDS", "us-east-1", named_arn);
    let named_line = adapt_cur2_row(&named_row).expect("named RDS DB remains priced");
    let named_identity = normalize_cur_line(named_line.normalized());
    assert_named_key(&named_identity, named_arn, "rds", "us-east-1");
    assert_priced_resource(&named_line);

    for (row_number, invalid_arn) in [
        (402, "arn:aws:rds:us-east-1:210987654321:db"),
        (403, "arn:aws:rds:us-east-1:210987654321:db:"),
        (404, "arn:aws:rds:us-east-1:210987654321:db: "),
    ] {
        let invalid_row = priced_resource_row(row_number, "AmazonRDS", "us-east-1", invalid_arn);
        let invalid_line = adapt_cur2_row(&invalid_row).expect("invalid ARN keeps its charge");
        assert_eq!(
            normalize_cur_line(invalid_line.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "resource ID: {invalid_arn}"
        );
        assert_priced_resource(&invalid_line);

        let replay = adapt_cur2_row(&named_row).expect("named RDS identity replays");
        assert_eq!(replay, named_line);
        assert_eq!(normalize_cur_line(replay.normalized()), named_identity);
        assert_priced_resource(&replay);
    }
}

#[test]
fn priced_cur2_rds_qualified_snapshot_arns_require_a_name_and_replay() {
    let snapshot_arn = "arn:aws:rds:us-east-1:210987654321:snapshot:rds:Orders-2026-01-01";
    let accepted_row = priced_resource_row(405, "AmazonRDS", "us-east-1", snapshot_arn);
    let accepted_line =
        adapt_cur2_row(&accepted_row).expect("qualified RDS snapshot remains priced");
    let accepted_identity = normalize_cur_line(accepted_line.normalized());
    assert_named_key(&accepted_identity, snapshot_arn, "rds", "us-east-1");
    assert_priced_resource(&accepted_line);

    for (row_number, malformed_arn) in [
        (406, "arn:aws:rds:us-east-1:210987654321:snapshot:rds:"),
        (407, "arn:aws:rds:us-east-1:210987654321:snapshot:rds: "),
        (
            408,
            "arn:aws:rds:us-east-1:210987654321:snapshot:rds::Orders-2026-01-01",
        ),
    ] {
        let malformed_row =
            priced_resource_row(row_number, "AmazonRDS", "us-east-1", malformed_arn);
        let malformed_line =
            adapt_cur2_row(&malformed_row).expect("malformed snapshot keeps its charge");
        assert_eq!(malformed_line.resource_id(), Some(malformed_arn));
        assert_eq!(
            normalize_cur_line(malformed_line.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "resource ID: {malformed_arn}"
        );
        assert_priced_resource(&malformed_line);

        let replay = adapt_cur2_row(&accepted_row).expect("qualified snapshot identity replays");
        assert_eq!(replay, accepted_line);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
        assert_priced_resource(&replay);
    }
}

#[test]
fn priced_cur2_rds_tenant_database_snapshot_requires_both_names_and_replays() {
    let snapshot_arn =
        "arn:aws:rds:us-east-1:210987654321:snapshot-tenant-database:Orders:tdb-Example";
    let accepted_row = priced_resource_row(421, "AmazonRDS", "us-east-1", snapshot_arn);
    let accepted_line =
        adapt_cur2_row(&accepted_row).expect("tenant database snapshot remains priced");
    let accepted_identity = normalize_cur_line(accepted_line.normalized());
    assert_named_key(&accepted_identity, snapshot_arn, "rds", "us-east-1");
    assert_priced_resource(&accepted_line);

    for (row_number, invalid_arn) in [
        (
            422,
            "arn:aws:rds:us-west-2:210987654321:snapshot-tenant-database:Orders:tdb-Example",
        ),
        (
            423,
            "arn:aws:rds:123456789012:snapshot-tenant-database:Orders:tdb-Example",
        ),
        (
            424,
            "arn:aws:rds:us-east-1:210987654321:snapshot-tenant-database:Orders",
        ),
        (
            425,
            "arn:aws:rds:us-east-1:210987654321:snapshot-tenant-database:Orders:",
        ),
        (
            426,
            "arn:aws:rds:us-east-1:210987654321:snapshot-tenant-database:Orders::tdb-Example",
        ),
        (
            427,
            "arn:aws:rds:us-east-1:210987654321:snapshot-tenant-database:Orders:tdb-Example:extra",
        ),
    ] {
        let invalid_row = priced_resource_row(row_number, "AmazonRDS", "us-east-1", invalid_arn);
        let invalid_line =
            adapt_cur2_row(&invalid_row).expect("invalid snapshot ARN keeps its charge");
        assert_eq!(invalid_line.resource_id(), Some(invalid_arn));
        assert_eq!(
            normalize_cur_line(invalid_line.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "resource ID: {invalid_arn}"
        );
        assert_priced_resource(&invalid_line);

        let replay = adapt_cur2_row(&accepted_row).expect("tenant database snapshot replays");
        assert_eq!(replay, accepted_line);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
        assert_priced_resource(&replay);
    }
}

#[test]
fn priced_cur2_s3express_accesspoint_uses_final_zone_delimiter_and_valid_name_bounds() {
    let accepted_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3";
    let accepted_identity = assert_s3express_accesspoint_matches(431, accepted_arn);

    for (row_number, valid_arn) in [
        (
            432,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az10--xa-s3",
        ),
        (
            434,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/ab--cd--use1-az4--xa-s3",
        ),
        (
            435,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/abc--use1-az4--xa-s3",
        ),
        (
            436,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/abc-def--use1-az4--xa-s3",
        ),
        (
            437,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/abc--def--ghi--use1-az4--xa-s3",
        ),
    ] {
        let identity = assert_s3express_accesspoint_matches(row_number, valid_arn);
        assert_ne!(identity, accepted_identity, "resource ID: {valid_arn}");
    }

    let max_base = "a".repeat(50);
    let max_base_arn =
        format!("arn:aws:s3express:us-east-1:210987654321:accesspoint/{max_base}--use1-az4--xa-s3");
    let max_base_identity = assert_s3express_accesspoint_matches(438, &max_base_arn);
    assert_ne!(max_base_identity, accepted_identity);
}

#[test]
fn priced_cur2_s3express_accesspoint_rejects_malformed_names_and_replays() {
    let accepted_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3";
    let accepted_row = priced_resource_row(431, "AmazonS3", "us-east-1", accepted_arn);
    let accepted_line =
        adapt_cur2_row(&accepted_row).expect("valid S3 Express access point remains priced");
    let accepted_identity = normalize_cur_line(accepted_line.normalized());
    assert_named_key(&accepted_identity, accepted_arn, "s3", "us-east-1");
    assert_priced_resource(&accepted_line);

    for (row_number, invalid_arn) in [
        (
            441,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example",
        ),
        (
            442,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--x-s3",
        ),
        (
            443,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/ab--use1-az4--xa-s3",
        ),
        (
            444,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/-abc--use1-az4--xa-s3",
        ),
        (
            445,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/abc---use1-az4--xa-s3",
        ),
        (
            446,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/abC--use1-az4--xa-s3",
        ),
        (
            447,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/abc_def--use1-az4--xa-s3",
        ),
        (
            448,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az0--xa-s3",
        ),
        (
            449,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az00--xa-s3",
        ),
        (
            450,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az--xa-s3",
        ),
        (
            451,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4x--xa-s3",
        ),
        (
            452,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--xa-s3",
        ),
    ] {
        assert_s3express_accesspoint_is_unmatched(row_number, invalid_arn);

        let replay = adapt_cur2_row(&accepted_row).expect("S3 Express access point replays");
        assert_eq!(replay, accepted_line);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
        assert_priced_resource(&replay);
    }

    let too_long_base = "a".repeat(51);
    let too_long_arn = format!(
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/{too_long_base}--use1-az4--xa-s3"
    );
    assert_s3express_accesspoint_is_unmatched(453, &too_long_arn);

    let replay =
        adapt_cur2_row(&accepted_row).expect("S3 Express access point replays after rejection");
    assert_eq!(replay, accepted_line);
    assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
    assert_priced_resource(&replay);
}

#[test]
fn priced_cur2_s3express_accesspoint_requires_matching_scope_and_replays() {
    let accepted_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3";
    let accepted_row = priced_resource_row(461, "AmazonS3", "us-east-1", accepted_arn);
    let accepted_line =
        adapt_cur2_row(&accepted_row).expect("S3 Express access point remains priced");
    let accepted_identity = normalize_cur_line(accepted_line.normalized());
    assert_named_key(&accepted_identity, accepted_arn, "s3", "us-east-1");
    assert_priced_resource(&accepted_line);

    let local_zone_arn =
        "arn:aws:s3express:us-west-2:210987654321:accesspoint/example--usw2-lax1-az1--xa-s3";
    let local_zone_row = priced_resource_row(466, "AmazonS3", "us-west-2", local_zone_arn);
    let local_zone_line =
        adapt_cur2_row(&local_zone_row).expect("matching local-zone ARN remains priced");
    let local_zone_identity = normalize_cur_line(local_zone_line.normalized());
    assert_named_key(&local_zone_identity, local_zone_arn, "s3", "us-west-2");
    assert_priced_resource(&local_zone_line);

    let scope_mismatches = [
        (
            462,
            "arn:aws:s3express:us-west-2:210987654321:accesspoint/example--use1-az4--xa-s3",
        ),
        (
            463,
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3",
        ),
        (
            464,
            "arn:aws:s3express:us-east-1:210987654321:bucket/example--use1-az4--xa-s3",
        ),
        (
            465,
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--usw2-lax1-az1--xa-s3",
        ),
    ];

    for (row_number, invalid_arn) in scope_mismatches {
        assert_s3express_accesspoint_is_unmatched(row_number, invalid_arn);

        let replay = adapt_cur2_row(&accepted_row).expect("S3 Express access point replays");
        assert_eq!(replay, accepted_line);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
        assert_priced_resource(&replay);

        let local_zone_replay = adapt_cur2_row(&local_zone_row)
            .expect("matching local-zone ARN recovers after rejection");
        assert_eq!(local_zone_replay, local_zone_line);
        assert_eq!(
            normalize_cur_line(local_zone_replay.normalized()),
            local_zone_identity
        );
        assert_named_key(&local_zone_identity, local_zone_arn, "s3", "us-west-2");
        assert_priced_resource(&local_zone_replay);
    }
}

#[test]
fn priced_cur2_s3_accesspoint_remains_distinct_from_s3express() {
    let ordinary_arn = "arn:aws:s3:us-west-2:210987654321:accesspoint/Example";
    let ordinary_row = priced_resource_row(461, "AmazonS3", "us-west-2", ordinary_arn);
    let ordinary_line =
        adapt_cur2_row(&ordinary_row).expect("ordinary S3 access point remains priced");
    let ordinary_identity = normalize_cur_line(ordinary_line.normalized());
    assert_named_key(&ordinary_identity, ordinary_arn, "s3", "us-west-2");
    assert_priced_resource(&ordinary_line);

    let express_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3";
    let express_row = priced_resource_row(462, "AmazonS3", "us-east-1", express_arn);
    let express_line =
        adapt_cur2_row(&express_row).expect("S3 Express access point remains priced");
    let express_identity = normalize_cur_line(express_line.normalized());
    assert_named_key(&express_identity, express_arn, "s3", "us-east-1");
    assert_ne!(ordinary_identity, express_identity);
    assert_priced_resource(&express_line);
}

#[test]
fn priced_cur2_s3express_accesspoint_billing_join_uses_full_typed_key() {
    let accesspoint_arn =
        "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3";
    let first_row = priced_resource_row(471, "AmazonS3", "us-east-1", accesspoint_arn);
    let repeated_row = Cur2ExportRow {
        row_number: 472,
        usage_amount: Some("2.5"),
        amount: Some("3.25"),
        ..first_row
    };
    let first_identity = s3express_billing_key(&first_row, 1_234_567_890);
    let repeated_identity = s3express_billing_key(&repeated_row, 32_500_000_000);
    let first_key = matched_resource_key(&first_identity);
    let mut billing_join: HashMap<&CurResourceKey, i128> = HashMap::new();
    let mut raw_candidates = HashMap::new();
    raw_candidates.insert(accesspoint_arn, ());
    assert!(join_s3express_billing_charge(
        &mut billing_join,
        &raw_candidates,
        &first_identity,
        accesspoint_arn,
        1_234_567_890,
    ));
    assert!(join_s3express_billing_charge(
        &mut billing_join,
        &raw_candidates,
        &repeated_identity,
        accesspoint_arn,
        32_500_000_000,
    ));
    assert_eq!(billing_join.len(), 1);
    assert_eq!(billing_join.get(&first_key), Some(&33_734_567_890));
    assert_resource_key(
        &first_identity,
        "210987654321",
        "us-east-1",
        "s3",
        accesspoint_arn,
    );
    assert_eq!(first_identity, repeated_identity);

    let distinct = [
        (
            473,
            "210987654321",
            "us-east-1",
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/another--use1-az4--xa-s3",
        ),
        (
            474,
            "210987654321",
            "us-east-1",
            "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az10--xa-s3",
        ),
        (
            475,
            "123456789012",
            "us-east-1",
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3",
        ),
        (
            476,
            "210987654321",
            "us-west-2",
            "arn:aws:s3express:us-west-2:210987654321:accesspoint/example--usw2-lax1-az1--xa-s3",
        ),
    ]
    .map(|(row_number, account, region, arn)| {
        let row = Cur2ExportRow {
            usage_account: Some(account),
            ..priced_resource_row(row_number, "AmazonS3", region, arn)
        };
        let identity = s3express_billing_key(&row, 1_234_567_890);
        assert_resource_key(&identity, account, region, "s3", arn);
        assert_ne!(first_identity, identity, "resource ID: {arn}");
        (identity, arn)
    });
    raw_candidates.extend(distinct.iter().map(|(_, arn)| (*arn, ())));
    for (identity, arn) in &distinct {
        assert!(
            join_s3express_billing_charge(
                &mut billing_join,
                &raw_candidates,
                identity,
                arn,
                1_234_567_890,
            ),
            "distinct full resource keys must not collide: {arn}"
        );
    }
    assert_eq!(billing_join.len(), 5);
    assert_eq!(billing_join.get(&first_key), Some(&33_734_567_890));
}

#[test]
fn priced_cur2_s3express_directory_bucket_rejects_reserved_prefixes_and_keeps_neighbor() {
    let reserved_buckets = [
        (
            481,
            "arn:aws:s3express:us-east-1:210987654321:bucket/xn--abc--use1-az4--x-s3",
        ),
        (
            482,
            "arn:aws:s3express:us-east-1:210987654321:bucket/sthree-example--use1-az4--x-s3",
        ),
        (
            483,
            "arn:aws:s3express:us-east-1:210987654321:bucket/amzn-s3-demo-example--use1-az4--x-s3",
        ),
    ];
    let neighboring_arn = "arn:aws:s3express:us-east-1:210987654321:bucket/xn-a--use1-az4--x-s3";
    let mut raw_candidates: HashMap<&str, ()> =
        reserved_buckets.iter().map(|(_, arn)| (*arn, ())).collect();
    raw_candidates.insert(neighboring_arn, ());

    for (row_number, reserved_arn) in reserved_buckets {
        let row = priced_resource_row(row_number, "AmazonS3", "us-east-1", reserved_arn);
        let line =
            adapt_cur2_row(&row).expect("reserved-prefix S3 Express bucket keeps its charge");
        assert_eq!(line.resource_id(), Some(reserved_arn));
        let identity = normalize_cur_line(line.normalized());
        assert_eq!(
            identity,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
            "resource ID: {reserved_arn}"
        );
        assert_priced_resource(&line);
        assert!(raw_candidates.contains_key(reserved_arn));
        let mut billing_join = HashMap::new();
        assert!(!join_s3express_billing_charge(
            &mut billing_join,
            &raw_candidates,
            &identity,
            reserved_arn,
            line.amount().scaled_units(),
        ));
        assert!(billing_join.is_empty());
    }

    let neighboring_row = priced_resource_row(484, "AmazonS3", "us-east-1", neighboring_arn);
    let neighboring_line =
        adapt_cur2_row(&neighboring_row).expect("neighboring non-reserved bucket keeps its charge");
    let neighboring_identity = normalize_cur_line(neighboring_line.normalized());
    assert_named_key(&neighboring_identity, neighboring_arn, "s3", "us-east-1");
    assert_priced_resource(&neighboring_line);
    assert!(raw_candidates.contains_key(neighboring_arn));
    let mut billing_join = HashMap::new();
    assert!(join_s3express_billing_charge(
        &mut billing_join,
        &raw_candidates,
        &neighboring_identity,
        neighboring_arn,
        neighboring_line.amount().scaled_units(),
    ));
    assert_eq!(billing_join.len(), 1);
    assert_eq!(
        billing_join.get(matched_resource_key(&neighboring_identity)),
        Some(&1_234_567_890)
    );
}

#[test]
fn priced_cur2_s3express_directory_bucket_rejects_embedded_delimiter_and_recovers() {
    let malformed_arn =
        "arn:aws:s3express:us-east-1:210987654321:bucket/prod--data--use1-az4--x-s3";
    let malformed_row = priced_resource_row(485, "AmazonS3", "us-east-1", malformed_arn);
    let malformed_line = adapt_cur2_row(&malformed_row)
        .expect("malformed directory-bucket name keeps its CUR charge");
    assert_eq!(malformed_line.resource_id(), Some(malformed_arn));
    assert_eq!(
        normalize_cur_line(malformed_line.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
        "a valid zone suffix does not make an embedded delimiter a valid bucket name"
    );
    assert_priced_resource(&malformed_line);
    let malformed_charge = classify_cur_line(&malformed_line);
    assert_eq!(malformed_charge.category(), ChargeCategory::Usage);
    assert_eq!(
        malformed_charge.line().amount().scaled_units(),
        1_234_567_890
    );

    let accepted_arn = "arn:aws:s3express:us-east-1:210987654321:bucket/abc--use1-az4--x-s3";
    let accepted_row = priced_resource_row(486, "AmazonS3", "us-east-1", accepted_arn);
    let accepted_line =
        adapt_cur2_row(&accepted_row).expect("three-character directory-bucket name is valid");
    let accepted_identity = normalize_cur_line(accepted_line.normalized());
    assert_named_key(&accepted_identity, accepted_arn, "s3", "us-east-1");
    assert_eq!(accepted_line.resource_id(), Some(accepted_arn));
    assert_priced_resource(&accepted_line);
    let accepted_charge = classify_cur_line(&accepted_line);
    assert_eq!(accepted_charge.category(), ChargeCategory::Usage);
    assert_eq!(
        accepted_charge.line().amount().scaled_units(),
        1_234_567_890
    );

    let recovered_line =
        adapt_cur2_row(&accepted_row).expect("valid directory bucket recovers after rejection");
    assert_eq!(recovered_line, accepted_line);
    assert_eq!(
        normalize_cur_line(recovered_line.normalized()),
        accepted_identity
    );
    assert_priced_resource(&recovered_line);

    let malformed_replay = adapt_cur2_row(&malformed_row)
        .expect("malformed directory-bucket row remains chargeable after valid input");
    assert_eq!(malformed_replay, malformed_line);
    assert_eq!(
        normalize_cur_line(malformed_replay.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    assert_priced_resource(&malformed_replay);
    let malformed_replay_charge = classify_cur_line(&malformed_replay);
    assert_eq!(malformed_replay_charge.category(), ChargeCategory::Usage);
    assert_eq!(
        malformed_replay_charge.line().amount().scaled_units(),
        1_234_567_890
    );
}

#[test]
fn priced_cur2_s3express_directory_bucket_accepts_63_byte_name_rejects_64_and_replays() {
    let accepted_name = format!("{}--use1-az4--x-s3", "a".repeat(47));
    let rejected_name = format!("{}--use1-az4--x-s3", "a".repeat(48));
    assert_eq!(accepted_name.len(), 63);
    assert_eq!(rejected_name.len(), 64);

    let accepted_arn = format!("arn:aws:s3express:us-east-1:210987654321:bucket/{accepted_name}");
    let accepted_row = priced_resource_row(487, "AmazonS3", "us-east-1", &accepted_arn);
    let accepted_line = adapt_cur2_row(&accepted_row).expect("63-byte directory bucket is valid");
    let accepted_identity = normalize_cur_line(accepted_line.normalized());
    assert_named_key(&accepted_identity, &accepted_arn, "s3", "us-east-1");
    assert_eq!(accepted_line.resource_id(), Some(accepted_arn.as_str()));
    assert_priced_resource(&accepted_line);
    let accepted_charge = classify_cur_line(&accepted_line);
    assert_eq!(accepted_charge.category(), ChargeCategory::Usage);
    assert_eq!(
        accepted_charge.line().amount().scaled_units(),
        1_234_567_890
    );

    let rejected_arn = format!("arn:aws:s3express:us-east-1:210987654321:bucket/{rejected_name}");
    let rejected_row = priced_resource_row(488, "AmazonS3", "us-east-1", &rejected_arn);
    let rejected_line = adapt_cur2_row(&rejected_row).expect("64-byte bucket keeps its CUR charge");
    let rejected_identity = normalize_cur_line(rejected_line.normalized());
    assert_eq!(
        rejected_identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    assert_eq!(rejected_line.resource_id(), Some(rejected_arn.as_str()));
    assert_priced_resource(&rejected_line);
    let rejected_charge = classify_cur_line(&rejected_line);
    assert_eq!(rejected_charge.category(), ChargeCategory::Usage);
    assert_eq!(
        rejected_charge.line().amount().scaled_units(),
        1_234_567_890
    );

    let accepted_replay = adapt_cur2_row(&accepted_row).expect("63-byte bucket replays");
    assert_eq!(accepted_replay, accepted_line);
    assert_eq!(
        normalize_cur_line(accepted_replay.normalized()),
        accepted_identity
    );
    assert_priced_resource(&accepted_replay);
    let accepted_replay_charge = classify_cur_line(&accepted_replay);
    assert_eq!(accepted_replay_charge.category(), ChargeCategory::Usage);
    assert_eq!(
        accepted_replay_charge.line().amount().scaled_units(),
        1_234_567_890
    );

    let rejected_replay =
        adapt_cur2_row(&rejected_row).expect("64-byte bucket remains chargeable on replay");
    assert_eq!(rejected_replay, rejected_line);
    assert_eq!(
        normalize_cur_line(rejected_replay.normalized()),
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    assert_priced_resource(&rejected_replay);
    let rejected_replay_charge = classify_cur_line(&rejected_replay);
    assert_eq!(rejected_replay_charge.category(), ChargeCategory::Usage);
    assert_eq!(
        rejected_replay_charge.line().amount().scaled_units(),
        1_234_567_890
    );
}

#[test]
fn priced_cur2_s3express_directory_bucket_requires_matching_scope_and_replays() {
    let directory_bucket_arn =
        "arn:aws:s3express:us-east-1:210987654321:bucket/owned-a--use1-az4--x-s3";
    let accepted_row = priced_resource_row(411, "AmazonS3", "us-east-1", directory_bucket_arn);
    let accepted_line = adapt_cur2_row(&accepted_row).expect("S3 Express row remains priced");
    let accepted_identity = normalize_cur_line(accepted_line.normalized());
    assert_named_key(&accepted_identity, directory_bucket_arn, "s3", "us-east-1");
    assert_priced_resource(&accepted_line);

    let local_zone_directory_bucket_arn =
        "arn:aws:s3express:us-west-2:210987654321:bucket/owned-a--usw2-lax1-az1--x-s3";
    let local_zone_bucket_row = priced_resource_row(
        417,
        "AmazonS3",
        "us-west-2",
        local_zone_directory_bucket_arn,
    );
    let local_zone_bucket_line = adapt_cur2_row(&local_zone_bucket_row)
        .expect("valid local-zone --x-s3 bucket remains priced");
    let local_zone_bucket_identity = normalize_cur_line(local_zone_bucket_line.normalized());
    assert_named_key(
        &local_zone_bucket_identity,
        local_zone_directory_bucket_arn,
        "s3",
        "us-west-2",
    );
    assert_priced_resource(&local_zone_bucket_line);

    let scope_mismatches = [
        priced_resource_row(
            412,
            "AmazonS3",
            "us-east-1",
            "arn:aws:s3express:us-west-2:210987654321:bucket/owned-a--use1-az4--x-s3",
        ),
        priced_resource_row(
            413,
            "AmazonS3",
            "us-east-1",
            "arn:aws:s3express:us-east-1:123456789012:bucket/owned-a--use1-az4--x-s3",
        ),
        priced_resource_row(414, "AmazonEC2", "us-east-1", directory_bucket_arn),
        priced_resource_row(
            415,
            "AmazonS3",
            "us-east-1",
            "arn:aws:s3express::210987654321:bucket/owned-a--use1-az4--x-s3",
        ),
        priced_resource_row(
            416,
            "AmazonS3",
            "us-east-1",
            "arn:aws:s3express:us-east-1::bucket/owned-a--use1-az4--x-s3",
        ),
        priced_resource_row(
            418,
            "AmazonS3",
            "us-east-1",
            "arn:aws:s3express:us-east-1:210987654321:bucket/owned-a--usw2-lax1-az1--x-s3",
        ),
    ];

    for mismatched_row in scope_mismatches {
        let mismatched_line =
            adapt_cur2_row(&mismatched_row).expect("scope mismatch keeps its charge");
        assert_eq!(
            normalize_cur_line(mismatched_line.normalized()),
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService),
        );
        assert_priced_resource(&mismatched_line);

        let replay = adapt_cur2_row(&accepted_row).expect("S3 Express identity replays");
        assert_eq!(replay, accepted_line);
        assert_eq!(normalize_cur_line(replay.normalized()), accepted_identity);
        assert_priced_resource(&replay);

        let local_zone_bucket_replay = adapt_cur2_row(&local_zone_bucket_row)
            .expect("matching local-zone bucket recovers after rejection");
        assert_eq!(local_zone_bucket_replay, local_zone_bucket_line);
        assert_eq!(
            normalize_cur_line(local_zone_bucket_replay.normalized()),
            local_zone_bucket_identity
        );
        assert_named_key(
            &local_zone_bucket_identity,
            local_zone_directory_bucket_arn,
            "s3",
            "us-west-2",
        );
        assert_priced_resource(&local_zone_bucket_replay);
    }
}
