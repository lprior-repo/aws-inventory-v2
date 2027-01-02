use super::{
    CurResourceIdentity, MAX_RESOURCE_ID_BYTES, UnmatchedReason, normalize_cur_resource_identity,
};

macro_rules! repeated_a {
    (a) => {
        "a"
    };
    (a $($rest:tt)+) => {
        concat!(repeated_a!($($rest)+), repeated_a!($($rest)+))
    };
}

const RESOURCE_ID_4096: &str = repeated_a!(a a a a a a a a a a a a a);
const RESOURCE_ID_4097: &str = concat!(repeated_a!(a a a a a a a a a a a a a), "a");

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const SERVICE: &str = "ec2";
const S3EXPRESS_BASE_50_ARN: &str = concat!(
    "arn:aws:s3express:us-east-1:123456789012:accesspoint/",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "--use1-az4--xa-s3",
);
const S3EXPRESS_BASE_51_ARN: &str = concat!(
    "arn:aws:s3express:us-east-1:123456789012:accesspoint/",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "a--use1-az4--xa-s3",
);

fn assert_matched(identity: &CurResourceIdentity, expected_resource_id: &str) {
    assert_scoped_match(identity, ACCOUNT, REGION, SERVICE, expected_resource_id);
}

fn ec2_identifier_byte(nibble: u8, uppercase: bool) -> u8 {
    if nibble < 10 {
        return b'0' + nibble;
    }
    if uppercase {
        return b'A' + (nibble - 10);
    }
    b'a' + (nibble - 10)
}

fn generated_ec2_identifier(nibbles: [u8; 8], uppercase: bool) -> [u8; 10] {
    let mut identifier = *b"i-00000000";
    for (raw, slot) in nibbles.iter().zip(identifier.iter_mut().skip(2)) {
        *slot = ec2_identifier_byte(raw % 16, uppercase);
    }
    identifier
}

fn assert_scoped_match(
    identity: &CurResourceIdentity,
    expected_account: &str,
    expected_region: &str,
    expected_service: &str,
    expected_resource_id: &str,
) {
    assert!(matches!(identity, CurResourceIdentity::Matched(_)));
    if let CurResourceIdentity::Matched(key) = identity {
        assert_eq!(key.account().as_str(), expected_account);
        assert_eq!(key.region().as_str(), expected_region);
        assert_eq!(key.service().as_str(), expected_service);
        assert_eq!(key.resource_id().as_str(), expected_resource_id);
    }
}

#[kani::proof]
#[kani::unwind(32)]
fn public_normalizer_preserves_bounded_symbolic_case_pairs() {
    let nibbles: [u8; 8] = kani::any();
    let lowercase_bytes = generated_ec2_identifier(nibbles, false);
    let uppercase_bytes = generated_ec2_identifier(nibbles, true);
    let lowercase_id = core::str::from_utf8(&lowercase_bytes).unwrap();
    let uppercase_id = core::str::from_utf8(&uppercase_bytes).unwrap();

    let lowercase = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(lowercase_id));
    let lowercase_repeated =
        normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(lowercase_id));
    let uppercase = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(uppercase_id));

    assert_matched(&lowercase, lowercase_id);
    assert_eq!(lowercase, lowercase_repeated);
    assert_matched(&uppercase, uppercase_id);
    if lowercase_id == uppercase_id {
        assert_eq!(lowercase, uppercase);
    } else {
        assert_ne!(lowercase, uppercase);
    }
    kani::cover!(
        lowercase_id == uppercase_id,
        "generated identifiers contain digits only"
    );
    kani::cover!(
        lowercase_id != uppercase_id,
        "generated identifiers vary by case"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_normalizer_returns_blank_after_a_valid_key() {
    let valid = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some("i-0123ABcd"));
    assert_matched(&valid, "i-0123ABcd");

    let variant: u8 = kani::any();
    let id = match variant % 3 {
        0 => "",
        1 => " \t\n",
        _ => "\u{2003}\u{00a0}",
    };
    let blank = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(id));
    assert_eq!(
        blank,
        CurResourceIdentity::Unmatched(UnmatchedReason::BlankResourceId)
    );
    kani::cover!(variant == 0, "empty identifier is rejected after success");
    kani::cover!(variant == 1, "ASCII whitespace is rejected after success");
    kani::cover!(variant == 2, "Unicode whitespace is rejected after success");
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_maps_bounded_cur_aliases_to_inventory_scopes() {
    let variant: u8 = kani::any();
    let family = variant % 5;
    let unverified: bool = kani::any();
    let (label, region, id, expected_scope) = match family {
        0 => (
            if unverified { "EC2x" } else { "EC2" },
            REGION,
            "i-1",
            "ec2",
        ),
        1 => (
            if unverified {
                "Amazon CloudFrontx"
            } else {
                "Amazon CloudFront"
            },
            "global",
            "EDFDVBD6EXAMPLE",
            "cloudfront",
        ),
        2 => (
            if unverified {
                "AmazonRoute53x"
            } else {
                "AmazonRoute53"
            },
            "global",
            "/hostedzone/Z1D633PJN98FT9",
            "route-53",
        ),
        3 => (
            "AWSELB",
            REGION,
            if unverified {
                "example-alb"
            } else {
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/example-alb/50dc6c495c0c9188"
            },
            "elastic-load-balancing-v2",
        ),
        _ => (
            if unverified { "AmazonESx" } else { "AmazonES" },
            "us-east-1",
            "arn:aws:es:us-east-1:210987654321:domain/Orders",
            "opensearch",
        ),
    };
    let account = if family == 4 { "210987654321" } else { ACCOUNT };
    let identity = normalize_cur_resource_identity(account, region, label, Some(id));
    if unverified {
        assert_eq!(
            identity,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        );
    } else {
        assert_scoped_match(&identity, account, region, expected_scope, id);
    }
    kani::cover!(family == 0 && !unverified, "EC2 alias matches");
    kani::cover!(family == 0 && unverified, "EC2 near-neighbor is rejected");
    kani::cover!(family == 1 && !unverified, "CloudFront alias matches");
    kani::cover!(
        family == 1 && unverified,
        "CloudFront near-neighbor is rejected"
    );
    kani::cover!(family == 2 && !unverified, "Route 53 alias matches");
    kani::cover!(
        family == 2 && unverified,
        "Route 53 near-neighbor is rejected"
    );
    kani::cover!(family == 3 && !unverified, "ELB ARN verifies the V2 scope");
    kani::cover!(family == 3 && unverified, "ELB name alone is ambiguous");
    kani::cover!(family == 4 && !unverified, "AmazonES maps to OpenSearch");
    kani::cover!(
        family == 4 && unverified,
        "unknown OpenSearch near-neighbor is rejected"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_normalizer_rejects_bounded_nonblank_control_identifiers() {
    let variant: u8 = kani::any();
    let (resource_id, selected) = match variant % 3 {
        0 => ("\u{0001}resource", 0),
        1 => ("resource\nid", 1),
        _ => ("resource\tid", 2),
    };
    assert!(!resource_id.chars().all(char::is_whitespace));

    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(resource_id));
    assert_eq!(
        identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::InvalidResourceId)
    );
    kani::cover!(selected == 0, "leading non-whitespace control is reachable");
    kani::cover!(selected == 1, "embedded newline is reachable");
    kani::cover!(selected == 2, "embedded tab is reachable");
}

#[kani::proof]
#[kani::unwind(4100)]
fn public_normalizer_accepts_4096_and_rejects_adjacent_4097_bytes() {
    assert_eq!(RESOURCE_ID_4096.len(), MAX_RESOURCE_ID_BYTES);
    assert_eq!(RESOURCE_ID_4097.len(), MAX_RESOURCE_ID_BYTES + 1);

    let at_limit =
        normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(RESOURCE_ID_4096));
    assert_matched(&at_limit, RESOURCE_ID_4096);
    kani::cover!(
        matches!(&at_limit, CurResourceIdentity::Matched(_)),
        "4096-byte identifier is accepted"
    );

    let above_limit =
        normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(RESOURCE_ID_4097));
    assert_eq!(
        above_limit,
        CurResourceIdentity::Unmatched(UnmatchedReason::ResourceIdTooLong)
    );
    kani::cover!(
        matches!(
            &above_limit,
            CurResourceIdentity::Unmatched(UnmatchedReason::ResourceIdTooLong)
        ),
        "4097-byte identifier is rejected"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_normalizer_classifies_missing_resource_id() {
    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, None);
    assert_eq!(
        identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::MissingResourceId)
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_scoped_truststore_elb_v2_arns() {
    let truststore_arn =
        "arn:aws:elasticloadbalancing:us-east-1:123456789012:truststore/Example/50dc6c495c0c9188";
    let matched = normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(truststore_arn));
    assert_scoped_match(
        &matched,
        ACCOUNT,
        REGION,
        "elastic-load-balancing-v2",
        truststore_arn,
    );
    kani::cover!(
        matches!(&matched, CurResourceIdentity::Matched(_)),
        "scoped truststore ARN matches ELB V2"
    );

    let wrong_account_arn =
        "arn:aws:elasticloadbalancing:us-east-1:210987654321:truststore/Example/50dc6c495c0c9188";
    let wrong_account =
        normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(wrong_account_arn));
    assert_eq!(
        wrong_account,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    kani::cover!(
        matches!(
            &wrong_account,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        ),
        "truststore ARN with a different account is rejected"
    );

    let wrong_region_arn =
        "arn:aws:elasticloadbalancing:us-west-2:123456789012:truststore/Example/50dc6c495c0c9188";
    let wrong_region =
        normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(wrong_region_arn));
    assert_eq!(
        wrong_region,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    kani::cover!(
        matches!(
            &wrong_region,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        ),
        "truststore ARN with a different region is rejected"
    );
}

#[kani::proof]
#[kani::unwind(256)]
fn public_normalizer_checks_scoped_listener_and_rule_elb_v2_arns() {
    let listener_arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/Example/50dc6c495c0c9188/2aa3c4d5e6f78901";
    let listener = normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(listener_arn));
    assert_scoped_match(
        &listener,
        ACCOUNT,
        REGION,
        "elastic-load-balancing-v2",
        listener_arn,
    );
    kani::cover!(
        matches!(&listener, CurResourceIdentity::Matched(_)),
        "scoped listener ARN matches ELB V2"
    );

    let invalid_listener_arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener/app/Example/50dc6c495c0c9188/2aa3c4d5e6f7890";
    let invalid_listener =
        normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(invalid_listener_arn));
    assert_eq!(
        invalid_listener,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    kani::cover!(
        matches!(
            &invalid_listener,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        ),
        "listener ARN with a short listener ID is rejected"
    );

    let rule_arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/app/Example/50dc6c495c0c9188/2aa3c4d5e6f78901/1";
    let rule = normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(rule_arn));
    assert_scoped_match(
        &rule,
        ACCOUNT,
        REGION,
        "elastic-load-balancing-v2",
        rule_arn,
    );
    kani::cover!(
        matches!(&rule, CurResourceIdentity::Matched(_)),
        "scoped listener-rule ARN matches ELB V2"
    );

    let invalid_rule_arn = "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/app/Example/50dc6c495c0c9188/2aa3c4d5e6f78901";
    let invalid_rule =
        normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(invalid_rule_arn));
    assert_eq!(
        invalid_rule,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    kani::cover!(
        matches!(
            &invalid_rule,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        ),
        "listener-rule ARN without a rule ID is rejected"
    );
}

#[kani::proof]
#[kani::unwind(256)]
fn public_normalizer_selects_bounded_nlb_alb_rule_aliases() {
    let selector: u8 = kani::any();
    let selected = selector % 8;
    let (rule_arn, expected_match) = match selected {
        0 => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/default",
            true,
        ),
        1 => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/defaultx",
            false,
        ),
        2 => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/1",
            true,
        ),
        3 => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/1x",
            false,
        ),
        4 => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/aabbccdd11223344",
            true,
        ),
        5 => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/net/my-nlb/1234567890abcdef/1234567890abcdef/aabbccdd1122334g",
            false,
        ),
        6 => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/aabbccdd11223344",
            true,
        ),
        _ => (
            "arn:aws:elasticloadbalancing:us-east-1:123456789012:listener-rule/app/my-alb/1234567890abcdef/1234567890abcdef/aabbccdd1122334g",
            false,
        ),
    };
    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, "AWSELB", Some(rule_arn));

    if expected_match {
        assert_scoped_match(
            &identity,
            ACCOUNT,
            REGION,
            "elastic-load-balancing-v2",
            rule_arn,
        );
    } else {
        assert_eq!(
            identity,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        );
    }

    kani::cover!(selected == 0, "exact NLB default rule matches");
    kani::cover!(selected == 1, "NLB defaultx near alias is rejected");
    kani::cover!(selected == 2, "exact ALB default rule matches");
    kani::cover!(selected == 3, "ALB 1x near alias is rejected");
    kani::cover!(
        selected == 4,
        "NLB sixteen-digit hexadecimal rule ID matches"
    );
    kani::cover!(selected == 5, "NLB nonhexadecimal rule suffix is rejected");
    kani::cover!(
        selected == 6,
        "ALB sixteen-digit hexadecimal rule ID matches"
    );
    kani::cover!(selected == 7, "ALB nonhexadecimal rule suffix is rejected");
}

fn assert_scoped_omission(
    identity: &CurResourceIdentity,
    service: &str,
    resource_id: &str,
    expect_match: bool,
) -> (bool, bool) {
    let matched = matches!(identity, CurResourceIdentity::Matched(_));
    let rejected = matches!(
        identity,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );
    if expect_match {
        assert_scoped_match(identity, ACCOUNT, REGION, service, resource_id);
    } else {
        assert!(rejected);
    }
    (matched, rejected)
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_regionless_rds_global_clusters() {
    let case = kani::any::<u8>() % 6;
    let id = match case {
        0 => "arn:aws:rds::123456789012:global-cluster:Orders",
        1 => "arn:aws:rds::123456789012:global-cluster:",
        2 => "arn:aws:rds::123456789012:global-cluster: ",
        3 => "arn:aws:rds::123456789012:db:Orders",
        4 => "arn:aws:rds::210987654321:global-cluster:Orders",
        _ => "arn:aws-cn:rds::123456789012:global-cluster:Orders",
    };
    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonRDS", Some(id));
    let (matched, rejected) = assert_scoped_omission(&identity, "rds", id, case == 0);

    kani::cover!(
        case == 0 && matched,
        "named global cluster keeps the billed region"
    );
    kani::cover!(
        case == 1 && rejected,
        "empty global cluster name is rejected"
    );
    kani::cover!(
        case == 2 && rejected,
        "blank global cluster name is rejected"
    );
    kani::cover!(case == 3 && rejected, "regionless RDS DB is rejected");
    kani::cover!(
        case == 4 && rejected,
        "global cluster with the wrong owner is rejected"
    );
    kani::cover!(
        case == 5 && rejected,
        "global cluster in the wrong partition is rejected"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_tenant_snapshot_segmentation() {
    let case = kani::any::<u8>() % 4;
    let valid_arn =
        "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example";
    let invalid_arn = match case {
        0 => "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders",
        1 => "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:tdb-Example:extra",
        2 => "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database::tdb-Example",
        _ => "arn:aws:rds:us-east-1:123456789012:snapshot-tenant-database:Orders:",
    };

    let valid = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonRDS", Some(valid_arn));
    assert_scoped_match(&valid, ACCOUNT, REGION, "rds", valid_arn);

    let invalid = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonRDS", Some(invalid_arn));
    assert_eq!(
        invalid,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );

    let replay = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonRDS", Some(valid_arn));
    assert_eq!(replay, valid);

    kani::cover!(
        case == 0,
        "tenant snapshot without a tenant ID is rejected after success"
    );
    kani::cover!(
        case == 1,
        "tenant snapshot with an extra segment is rejected after success"
    );
    kani::cover!(
        case == 2,
        "tenant snapshot with an empty database name is rejected after success"
    );
    kani::cover!(
        case == 3,
        "tenant snapshot with an empty tenant ID is rejected after success"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_accountless_ec2_images_and_snapshots() {
    let case = kani::any::<u8>() % 6;
    let id = match case {
        0 => "arn:aws:ec2:us-east-1::image/ami-0123abcd",
        1 => "arn:aws:ec2:us-east-1::snapshot/snap-0123abcd",
        2 => "arn:aws:ec2:us-east-1::image/",
        3 => "arn:aws:ec2:us-east-1::snapshot/",
        4 => "arn:aws:ec2:us-east-1::instance/i-0123abcd",
        _ => "arn:aws:ec2:us-west-2::image/ami-0123abcd",
    };
    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonEC2", Some(id));
    let (matched, rejected) = assert_scoped_omission(&identity, "ec2", id, case < 2);

    kani::cover!(case == 0 && matched, "named image keeps the billed account");
    kani::cover!(
        case == 1 && matched,
        "named snapshot keeps the billed account"
    );
    kani::cover!(
        case == 2 && rejected,
        "accountless image without an ID is rejected"
    );
    kani::cover!(
        case == 3 && rejected,
        "accountless snapshot without an ID is rejected"
    );
    kani::cover!(case == 4 && rejected, "accountless instance is rejected");
    kani::cover!(
        case == 5 && rejected,
        "accountless image in another region is rejected"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_unscoped_s3_buckets_and_objects() {
    let case = kani::any::<u8>() % 5;
    let id = match case {
        0 => "arn:aws:s3:::reports",
        1 => "arn:aws:s3:::reports/Key",
        2 => "arn:aws:s3:::/Key",
        3 => "arn:aws:s3:::storage-lens/inventory-seed-lens",
        _ => "arn:aws:s3:us-east-1::reports/Key",
    };
    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonS3", Some(id));
    let (matched, rejected) = assert_scoped_omission(&identity, "s3", id, case < 2);

    kani::cover!(
        case == 0 && matched,
        "unscoped bucket keeps the billed scope"
    );
    kani::cover!(
        case == 1 && matched,
        "unscoped object keeps the billed scope"
    );
    kani::cover!(
        case == 2 && rejected,
        "unscoped object without a bucket is rejected"
    );
    kani::cover!(
        case == 3 && rejected,
        "unscoped Storage Lens ARN is rejected"
    );
    kani::cover!(
        case == 4 && rejected,
        "regional S3 object without an account is rejected"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_regionless_s3_access_points() {
    let case = kani::any::<u8>() % 5;
    let id = match case {
        0 => "arn:aws:s3::123456789012:accesspoint/reports.mrap",
        1 => "arn:aws:s3::123456789012:accesspoint:reports.mrap",
        2 => "arn:aws:s3::123456789012:accesspoint:reports",
        3 => "arn:aws:s3::123456789012:accesspoint:.mrap",
        _ => "arn:aws:s3:::accesspoint:reports.mrap",
    };
    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonS3", Some(id));
    let (matched, rejected) = assert_scoped_omission(&identity, "s3", id, case < 2);

    kani::cover!(
        case == 0 && matched,
        "slash-form MRAP keeps the billed region"
    );
    kani::cover!(
        case == 1 && matched,
        "colon-form MRAP keeps the billed region"
    );
    kani::cover!(
        case == 2 && rejected,
        "regionless non-MRAP access point is rejected"
    );
    kani::cover!(
        case == 3 && rejected,
        "regionless MRAP without a name is rejected"
    );
    kani::cover!(
        case == 4 && rejected,
        "regionless MRAP without an owner is rejected"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_scoped_s3express_access_points() {
    let case = kani::any::<u8>() % 8;
    let valid_arn = "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3";
    let invalid_arn = match case {
        0 => "arn:aws:s3express:us-east-1:210987654321:accesspoint/example--use1-az4--xa-s3",
        1 => "arn:aws:s3express:us-west-2:123456789012:accesspoint/example--use1-az4--xa-s3",
        2 => "arn:aws:s3express:us-east-1::accesspoint/example--use1-az4--xa-s3",
        3 => "arn:aws:s3express::123456789012:accesspoint/example--use1-az4--xa-s3",
        4 => "arn:aws:s3express:us-east-1:123456789012:accesspoint/",
        5 => {
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3/object/key"
        }
        6 => "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3:extra",
        _ => "arn:aws:s3express:us-east-1:123456789012:other/example",
    };

    let valid = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonS3", Some(valid_arn));
    assert_scoped_match(&valid, ACCOUNT, REGION, "s3", valid_arn);

    let invalid = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonS3", Some(invalid_arn));
    assert_eq!(
        invalid,
        CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
    );

    let replay = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonS3", Some(valid_arn));
    assert_eq!(replay, valid);

    kani::cover!(
        case == 0,
        "S3 Express access point with a different account is rejected"
    );
    kani::cover!(
        case == 1,
        "S3 Express access point with a different region is rejected"
    );
    kani::cover!(
        case == 2,
        "S3 Express access point without an account is rejected"
    );
    kani::cover!(
        case == 3,
        "S3 Express access point without a region is rejected"
    );
    kani::cover!(
        case == 4,
        "S3 Express access point without a name is rejected"
    );
    kani::cover!(
        case == 5,
        "S3 Express access point with an object path is rejected"
    );
    kani::cover!(
        case == 6,
        "S3 Express access point with an extra segment is rejected"
    );
    kani::cover!(
        case == 7,
        "S3 Express non-access-point resource is rejected"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn public_normalizer_checks_s3express_directory_bucket_name_grammar() {
    let case = kani::any::<u8>() % 21;
    let (arn, expect_match) = match case {
        0 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--xa-s3",
            true,
        ),
        1 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az10--xa-s3",
            true,
        ),
        2 => (
            "arn:aws:s3express:us-west-2:123456789012:accesspoint/ab--cd--usw2-lax1-az1--xa-s3",
            true,
        ),
        3 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/abc--use1-az4--xa-s3",
            true,
        ),
        4 => (S3EXPRESS_BASE_50_ARN, true),
        5 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example",
            false,
        ),
        6 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4--x-s3",
            false,
        ),
        7 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/ab--use1-az4--xa-s3",
            false,
        ),
        8 => (S3EXPRESS_BASE_51_ARN, false),
        9 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/Example--use1-az4--xa-s3",
            false,
        ),
        10 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/-ab--use1-az4--xa-s3",
            false,
        ),
        11 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/ab---use1-az4--xa-s3",
            false,
        ),
        12 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/ab_c--use1-az4--xa-s3",
            false,
        ),
        13 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az--xa-s3",
            false,
        ),
        14 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az0--xa-s3",
            false,
        ),
        15 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4",
            false,
        ),
        16 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1az4--xa-s3",
            false,
        ),
        17 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--az4--xa-s3",
            false,
        ),
        18 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/example--use1-az4a--xa-s3",
            false,
        ),
        19 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/ex-ample--use1-az4--xa-s3",
            true,
        ),
        20 => (
            "arn:aws:s3express:us-east-1:123456789012:accesspoint/123--use1-az4--xa-s3",
            true,
        ),
    };
    let identity = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonS3", Some(arn));

    if expect_match {
        assert_scoped_match(&identity, ACCOUNT, REGION, "s3", arn);
        let replay = normalize_cur_resource_identity(ACCOUNT, REGION, "AmazonS3", Some(arn));
        assert_eq!(replay, identity);
    } else {
        assert_eq!(
            identity,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        );
    }

    kani::cover!(
        case == 0 && expect_match,
        "standard availability-zone ID is accepted"
    );
    kani::cover!(
        case == 1 && expect_match,
        "multi-digit availability-zone ID is accepted"
    );
    kani::cover!(
        case == 2 && expect_match,
        "local-zone ID and interior double hyphen are accepted"
    );
    kani::cover!(
        case == 3 && expect_match,
        "three-character base is accepted"
    );
    kani::cover!(case == 4 && expect_match, "50-character base is accepted");
    kani::cover!(
        case == 5 && !expect_match,
        "old unzoned access-point name is rejected"
    );
    kani::cover!(
        case == 6 && !expect_match,
        "incorrect xa-s3 suffix is rejected"
    );
    kani::cover!(case == 7 && !expect_match, "two-character base is rejected");
    kani::cover!(case == 8 && !expect_match, "51-character base is rejected");
    kani::cover!(case == 9 && !expect_match, "uppercase base is rejected");
    kani::cover!(
        case == 10 && !expect_match,
        "leading hyphen in base is rejected"
    );
    kani::cover!(
        case == 11 && !expect_match,
        "trailing hyphen in base is rejected"
    );
    kani::cover!(
        case == 12 && !expect_match,
        "non-alphanumeric base character is rejected"
    );
    kani::cover!(
        case == 13 && !expect_match,
        "zone ID without digits is rejected"
    );
    kani::cover!(
        case == 14 && !expect_match,
        "zone ID with zero digits is rejected"
    );
    kani::cover!(
        case == 15 && !expect_match,
        "missing xa-s3 suffix is rejected"
    );
    kani::cover!(
        case == 16 && !expect_match,
        "malformed zone separator is rejected"
    );
    kani::cover!(
        case == 17 && !expect_match,
        "zone without region prefix is rejected"
    );
    kani::cover!(
        case == 18 && !expect_match,
        "zone with a nondigit AZ ending is rejected"
    );
    kani::cover!(
        case == 19 && expect_match,
        "single interior hyphen in base is accepted"
    );
    kani::cover!(
        case == 20 && expect_match,
        "numeric-leading base is accepted"
    );
}
