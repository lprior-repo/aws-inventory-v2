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

fn assert_matched(identity: &CurResourceIdentity, expected_resource_id: &str) {
    assert_scoped_match(identity, REGION, SERVICE, expected_resource_id);
}

fn assert_scoped_match(
    identity: &CurResourceIdentity,
    expected_region: &str,
    expected_service: &str,
    expected_resource_id: &str,
) {
    assert!(matches!(identity, CurResourceIdentity::Matched(_)));
    if let CurResourceIdentity::Matched(key) = identity {
        assert_eq!(key.account().as_str(), ACCOUNT);
        assert_eq!(key.region().as_str(), expected_region);
        assert_eq!(key.service().as_str(), expected_service);
        assert_eq!(key.resource_id().as_str(), expected_resource_id);
    }
}

#[kani::proof]
#[kani::unwind(32)]
fn public_normalizer_preserves_bounded_symbolic_case_pairs() {
    let first_uppercase: bool = kani::any();
    let second_uppercase: bool = kani::any();
    let first_id = if first_uppercase {
        "i-0123ABcd"
    } else {
        "i-0123abcd"
    };
    let second_id = if second_uppercase {
        "i-0123ABcd"
    } else {
        "i-0123abcd"
    };

    let first = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(first_id));
    let second = normalize_cur_resource_identity(ACCOUNT, REGION, SERVICE, Some(second_id));

    assert_matched(&first, first_id);
    assert_matched(&second, second_id);
    if first_uppercase == second_uppercase {
        assert_eq!(first, second);
    } else {
        assert_ne!(first, second);
    }
    kani::cover!(
        first_uppercase && second_uppercase,
        "both identifiers use mixed case"
    );
    kani::cover!(
        first_uppercase && !second_uppercase,
        "mixed case precedes lowercase"
    );
    kani::cover!(
        !first_uppercase && second_uppercase,
        "lowercase precedes mixed case"
    );
    kani::cover!(
        !first_uppercase && !second_uppercase,
        "both identifiers use lowercase"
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
    let family = variant % 4;
    let unverified: bool = kani::any();
    let (label, region, id, expected_scope) = match family {
        0 => (if unverified { "EC2x" } else { "EC2" }, REGION, "i-1", "ec2"),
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
            if unverified { "AmazonRoute53x" } else { "AmazonRoute53" },
            "global",
            "/hostedzone/Z1D633PJN98FT9",
            "route-53",
        ),
        _ => (
            "AWSELB",
            REGION,
            if unverified {
                "example-alb"
            } else {
                "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/example-alb/50dc6c495c0c9188"
            },
            "elastic-load-balancing-v2",
        ),
    };
    let identity = normalize_cur_resource_identity(ACCOUNT, region, label, Some(id));
    if unverified {
        assert_eq!(
            identity,
            CurResourceIdentity::Unmatched(UnmatchedReason::UnknownService)
        );
    } else {
        assert_scoped_match(&identity, region, expected_scope, id);
    }
    kani::cover!(family == 0 && !unverified, "EC2 alias matches");
    kani::cover!(family == 0 && unverified, "EC2 near-neighbor is rejected");
    kani::cover!(family == 1 && !unverified, "CloudFront alias matches");
    kani::cover!(family == 1 && unverified, "CloudFront near-neighbor is rejected");
    kani::cover!(family == 2 && !unverified, "Route 53 alias matches");
    kani::cover!(family == 2 && unverified, "Route 53 near-neighbor is rejected");
    kani::cover!(family == 3 && !unverified, "ELB ARN verifies the V2 scope");
    kani::cover!(family == 3 && unverified, "ELB name alone is ambiguous");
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
