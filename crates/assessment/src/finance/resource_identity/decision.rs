#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

macro_rules! services {
    (
        shared_elb: $first:literal $(| $shared:literal)*;
        $($kind:ident => $name:literal $(| $label:literal)*),+ $(,)?
    ) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum CanonicalService {
            $($kind),+
        }

        impl CanonicalService {
            #[cfg_attr(inventory_verus, verus_spec(name => ensures
                $((self == Self::$kind) == (name@ == $name@)),+
            ))]
            pub(crate) fn as_str(self) -> &'static str {
                match self {
                    $(Self::$kind => $name),+
                }
            }
        }

        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            result.is_none() == (true $(&& value@ != $name@ $(&& value@ != $label@)*)+),
            $((result == Some(CanonicalService::$kind)) ==
                (value@ == $name@ $(|| value@ == $label@)*)),+
        ))]
        pub(crate) fn canonical_service(value: &str) -> Option<CanonicalService> {
            $(if value == $name $(|| value == $label)* {
                return Some(CanonicalService::$kind);
            })+
            None
        }

        #[cfg_attr(inventory_verus, verus_spec(shared => ensures
            shared == (value@ == $first@ $(|| value@ == $shared@)*),
        ))]
        pub(crate) fn is_shared_elb_label(value: &str) -> bool {
            value == $first $(|| value == $shared)*
        }
    };
}

services! {
    shared_elb: "elasticloadbalancing" | "AWSELB" | "Elastic Load Balancing"
        | "Amazon Elastic Load Balancing";
    Ec2 => "ec2" | "EC2" | "AmazonEC2" | "Amazon Elastic Compute Cloud"
        | "Amazon Elastic Compute Cloud - Compute" | "ebs" | "EBS" | "volume"
        | "Amazon Elastic Block Store",
    S3 => "s3" | "AmazonS3" | "Amazon Simple Storage Service",
    Rds => "rds" | "AmazonRDS" | "Amazon Relational Database Service",
    DynamoDb => "dynamodb" | "AmazonDynamoDB" | "Amazon DynamoDB",
    Lambda => "lambda" | "AWSLambda" | "AWS Lambda",
    ElasticLoadBalancing => "elastic-load-balancing",
    ElasticLoadBalancingV2 => "elastic-load-balancing-v2",
    CloudFront => "cloudfront" | "AmazonCloudFront" | "Amazon CloudFront",
    Elasticache => "elasticache" | "AmazonElastiCache" | "Amazon ElastiCache",
    Ecs => "ecs" | "AmazonECS" | "Amazon ECS" | "Amazon Elastic Container Service",
    Eks => "eks" | "AmazonEKS" | "Amazon EKS" | "Amazon Elastic Kubernetes Service",
    CloudWatch => "cloudwatch" | "Amazon CloudWatch" | "AmazonCloudWatch",
    Redshift => "redshift" | "AmazonRedshift" | "Amazon Redshift",
    Kinesis => "kinesis" | "AmazonKinesis" | "Amazon Kinesis",
    Sqs => "sqs" | "AWSQueueService" | "Amazon Simple Queue Service",
    Sns => "sns" | "AmazonSNS" | "Amazon Simple Notification Service",
    Efs => "efs" | "AmazonEFS" | "Amazon Elastic File System",
    Fsx => "fsx" | "AmazonFSx" | "Amazon FSx",
    Glue => "glue" | "AWSGlue" | "AWS Glue",
    Route53 => "route-53" | "route53" | "AmazonRoute53" | "Amazon Route 53",
}

pub(crate) fn elb_arn_service(
    account: &str,
    region: &str,
    identifier: &str,
) -> Option<CanonicalService> {
    let mut arn = identifier.splitn(6, ':');
    if arn.next()? != "arn"
        || partition_for_elb_region(region)? != arn.next()?
        || arn.next()? != "elasticloadbalancing"
        || arn.next()? != region
        || arn.next()? != account
    {
        return None;
    }
    let mut path = arn.next()?.splitn(5, '/');
    match (path.next()?, path.next()?, path.next(), path.next(), path.next()) {
        ("loadbalancer", name, None, None, None) if elb_name(name) => {
            Some(CanonicalService::ElasticLoadBalancing)
        }
        ("loadbalancer", "app" | "net" | "gwy", Some(name), Some(id), None)
        | ("targetgroup", name, Some(id), None, None)
            if elb_name(name) && elbv2_id(id) =>
        {
            Some(CanonicalService::ElasticLoadBalancingV2)
        }
        _ => None,
    }
}

fn partition_for_elb_region(region: &str) -> Option<&'static str> {
    let mut fields = region.rsplitn(3, '-');
    fields.next()?;
    fields.next()?;
    match fields.next()? {
        "af" | "ap" | "ca" | "eu" | "il" | "me" | "mx" | "sa" | "us" => Some("aws"),
        "cn" => Some("aws-cn"),
        "us-gov" => Some("aws-us-gov"),
        "us-iso" => Some("aws-iso"),
        "us-isob" => Some("aws-iso-b"),
        "eu-isoe" => Some("aws-iso-e"),
        "us-isof" => Some("aws-iso-f"),
        "eusc-de" => Some("aws-eusc"),
        _ => None,
    }
}

fn elb_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn elbv2_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IdentityFault {
    Missing,
    Blank,
    TooLong,
    UnknownService,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IdentityParts<'a> {
    pub(crate) service: CanonicalService,
    pub(crate) resource_id: &'a str,
}

#[cfg_attr(
    flux,
    flux::sig(fn(present: bool, blank: bool, bytes: usize, maximum: usize) -> bool[present && !blank && bytes <= maximum])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admissible => ensures
        admissible == (present && !blank && bytes <= maximum),
    )
)]
pub(crate) fn identifier_admissible(
    present: bool,
    blank: bool,
    bytes: usize,
    maximum: usize,
) -> bool {
    present && !blank && bytes <= maximum
}

#[cfg(inventory_verus)]
verus! {
    spec fn byte_at_spec(bytes: Seq<u8>, index: int) -> u8 {
        if 0 <= index < bytes.len() { bytes[index] } else { 0 }
    }

    spec fn whitespace_width_spec(bytes: Seq<u8>, index: int) -> int {
        let first = byte_at_spec(bytes, index);
        let second = byte_at_spec(bytes, index + 1);
        let third = byte_at_spec(bytes, index + 2);
        if first == 0x20 || 0x09 <= first <= 0x0d {
            1
        } else if index + 1 < bytes.len() && first == 0xc2
            && (second == 0x85 || second == 0xa0) {
            2
        } else if index + 2 < bytes.len() && (
            (first == 0xe1 && second == 0x9a && third == 0x80)
            || (first == 0xe2 && second == 0x80
                && (0x80 <= third <= 0x8a || third == 0xa8 || third == 0xa9 || third == 0xaf))
            || (first == 0xe2 && second == 0x81 && third == 0x9f)
            || (first == 0xe3 && second == 0x80 && third == 0x80)
        ) {
            3
        } else {
            0
        }
    }

    spec fn blank_suffix(bytes: Seq<u8>, start: int) -> bool
        decreases bytes.len() - start,
    {
        if 0 <= start < bytes.len() {
            let width = whitespace_width_spec(bytes, start);
            if width > 0 { blank_suffix(bytes, start + width) } else { false }
        } else {
            start == bytes.len()
        }
    }

    spec fn has_identifier(text: &str, maximum: usize) -> bool {
        0 < text.len() <= maximum && !blank_suffix(text.spec_bytes(), 0)
    }
}

#[cfg_attr(inventory_verus, verus_spec(byte => ensures
    byte == byte_at_spec(bytes@, index as int),
))]
fn byte_at(bytes: &[u8], index: usize) -> u8 {
    match bytes.get(index) {
        Some(&byte) => byte,
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_spec(width => requires
    index < bytes.len(),
    ensures
        width == whitespace_width_spec(bytes@, index as int),
        index + width <= bytes.len(),
))]
fn whitespace_width(bytes: &[u8], index: usize) -> usize {
    let first = byte_at(bytes, index);
    if matches!(first, b'\t'..=b'\r' | b' ') {
        return 1;
    }
    let second_index = index.saturating_add(1);
    if first == 0xc2 && second_index < bytes.len() {
        return if matches!(byte_at(bytes, second_index), 0x85 | 0xa0) {
            2
        } else {
            0
        };
    }
    let third_index = index.saturating_add(2);
    if !matches!(first, 0xe1..=0xe3) || third_index >= bytes.len() {
        return 0;
    }
    match (first, byte_at(bytes, second_index), byte_at(bytes, third_index)) {
        (0xe1, 0x9a, 0x80)
        | (0xe2, 0x80, 0x80..=0x8a | 0xa8 | 0xa9 | 0xaf)
        | (0xe2, 0x81, 0x9f)
        | (0xe3, 0x80, 0x80) => 3,
        _ => 0,
    }
}

#[cfg_attr(inventory_verus, verus_spec(blank => ensures
    blank == blank_suffix(bytes@, 0),
    bytes.len() == 0 ==> blank,
))]
fn is_whitespace_only(bytes: &[u8]) -> bool {
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            blank_suffix(bytes@, 0) == blank_suffix(bytes@, index as int),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let width = whitespace_width(bytes, index);
        #[cfg(inventory_verus)]
        proof! {
            reveal_with_fuel(blank_suffix, 2);
            assert(blank_suffix(bytes@, index as int)
                == (width > 0 && blank_suffix(bytes@, index as int + width as int)));
        }
        if width == 0 {
            return false;
        }
        index = index.saturating_add(width);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(blank_suffix, 2);
        assert(blank_suffix(bytes@, index as int));
    }
    true
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (
        service.is_some() && resource_id.is_some() && has_identifier(resource_id.unwrap(), maximum)
    ),
    result.is_ok() ==> result.unwrap().service == service.unwrap(),
    result.is_ok() ==> result.unwrap().resource_id == resource_id.unwrap(),
    (result == Err(IdentityFault::Missing)) == resource_id.is_none(),
    (result == Err(IdentityFault::Blank)) == (
        resource_id.is_some()
            && resource_id.unwrap().len() <= maximum
            && blank_suffix(resource_id.unwrap().spec_bytes(), 0)
    ),
    (result == Err(IdentityFault::TooLong)) == (
        resource_id.is_some() && resource_id.unwrap().len() > maximum
    ),
    (result == Err(IdentityFault::UnknownService)) == (
        service.is_none() && resource_id.is_some() && has_identifier(resource_id.unwrap(), maximum)
    ),
))]
pub(crate) fn identity_decision<'a>(
    service: Option<CanonicalService>,
    resource_id: Option<&'a str>,
    maximum: usize,
) -> Result<IdentityParts<'a>, IdentityFault> {
    let Some(resource_id) = resource_id else {
        return Err(IdentityFault::Missing);
    };
    let bytes = resource_id.len();
    let blank = bytes <= maximum && is_whitespace_only(resource_id.as_bytes());
    if !identifier_admissible(true, blank, bytes, maximum) {
        return Err(if blank { IdentityFault::Blank } else { IdentityFault::TooLong });
    }
    let Some(service) = service else {
        return Err(IdentityFault::UnknownService);
    };
    Ok(IdentityParts {
        service,
        resource_id,
    })
}

#[cfg(inventory_verus)]
verus! {
    fn identity_decision_preserves_the_exact_known_service_and_resource() {
        proof {
            reveal_strlit("i-0123ABcd");
            vstd::string::is_ascii_spec_bytes("i-0123ABcd");
            reveal_with_fuel(blank_suffix, 2);
            assert(!blank_suffix("i-0123ABcd".spec_bytes(), 0));
        }
        let service = canonical_service("Amazon Elastic Compute Cloud");
        assert(service == Some(CanonicalService::Ec2));
        let key = identity_decision(service, Some("i-0123ABcd"), 4096);
        match key {
            Ok(parts) => {
                assert(parts.service == CanonicalService::Ec2);
                assert(parts.resource_id == "i-0123ABcd");
                let canonical = parts.service.as_str();
                assert(canonical@ == "ec2"@);
            },
            Err(_) => assert(false),
        }
    }

    fn blank_identifier_after_acceptance_cannot_produce_a_key() {
        proof {
            reveal_strlit("i-0123ABcd");
            reveal_strlit("");
            reveal_strlit(" \t\n");
            vstd::string::is_ascii_spec_bytes("i-0123ABcd");
            vstd::string::is_ascii_spec_bytes("");
            vstd::string::is_ascii_spec_bytes(" \t\n");
            reveal_with_fuel(blank_suffix, 5);
            assert(!blank_suffix("i-0123ABcd".spec_bytes(), 0));
            assert(blank_suffix("".spec_bytes(), 0));
            assert(blank_suffix(" \t\n".spec_bytes(), 0));
        }
        let valid = identity_decision(Some(CanonicalService::Ec2), Some("i-0123ABcd"), 4096);
        assert(valid.is_ok());
        let blank = identity_decision(Some(CanonicalService::Ec2), Some(""), 4096);
        assert(blank == Err(IdentityFault::Blank));
        let whitespace = identity_decision(Some(CanonicalService::Ec2), Some(" \t\n"), 4096);
        assert(whitespace == Err(IdentityFault::Blank));
    }

    fn identity_decision_preserves_identifier_and_service(
        service: CanonicalService,
        resource_id: &str,
        maximum: usize,
    ) {
        let result = identity_decision(Some(service), Some(resource_id), maximum);
        if result.is_ok() {
            assert(result.unwrap().service == service);
            assert(result.unwrap().resource_id == resource_id);
            assert(!blank_suffix(resource_id.spec_bytes(), 0));
            assert(resource_id.len() <= maximum);
        }
        assert(resource_id.len() <= maximum && blank_suffix(resource_id.spec_bytes(), 0)
            ==> result == Err(IdentityFault::Blank));
        assert(resource_id.len() > maximum ==> result == Err(IdentityFault::TooLong));
    }

    fn known_service_names_have_stable_canonical_values() {
        let product = canonical_service("AmazonEC2");
        let volume = canonical_service("ebs");
        let alias = canonical_service("Amazon Simple Storage Service");
        let unknown = canonical_service("unknown");
        assert(product == Some(CanonicalService::Ec2));
        assert(volume == product);
        assert(alias == Some(CanonicalService::S3));
        assert(unknown == None);
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        CanonicalService, IdentityFault, IdentityParts, canonical_service, identifier_admissible,
        identity_decision,
    };

    #[kani::proof]
    #[kani::unwind(32)]
    fn bounded_symbolic_identity_decisions_cover_acceptance_and_rejection() {
        let variant: u8 = kani::any();
        let (service, resource_id, maximum, expected) = match variant {
            0 => (
                Some(CanonicalService::Ec2),
                Some("i-0123ABcd"),
                4096,
                Ok(IdentityParts {
                    service: CanonicalService::Ec2,
                    resource_id: "i-0123ABcd",
                }),
            ),
            1 => (
                Some(CanonicalService::Ec2),
                Some("i-0123abcd"),
                4096,
                Ok(IdentityParts {
                    service: CanonicalService::Ec2,
                    resource_id: "i-0123abcd",
                }),
            ),
            2 => (
                Some(CanonicalService::Ec2),
                Some(""),
                4096,
                Err(IdentityFault::Blank),
            ),
            3 => (
                Some(CanonicalService::Ec2),
                Some(" \t\n"),
                4096,
                Err(IdentityFault::Blank),
            ),
            4 => (
                Some(CanonicalService::Ec2),
                None,
                4096,
                Err(IdentityFault::Missing),
            ),
            5 => (
                None,
                Some("resource-1"),
                4096,
                Err(IdentityFault::UnknownService),
            ),
            6 => (
                Some(CanonicalService::S3),
                Some("abc"),
                3,
                Ok(IdentityParts {
                    service: CanonicalService::S3,
                    resource_id: "abc",
                }),
            ),
            8 => (
                Some(CanonicalService::Ec2),
                Some("\u{1680}\u{85}"),
                4096,
                Err(IdentityFault::Blank),
            ),
            _ => (
                Some(CanonicalService::S3),
                Some("abcd"),
                3,
                Err(IdentityFault::TooLong),
            ),
        };
        assert_eq!(
            identity_decision(service, resource_id, maximum),
            expected,
        );
        kani::cover!(variant == 0, "mixed-case EC2 identifier is accepted");
        kani::cover!(
            variant == 1,
            "lower-case EC2 identifier is separately accepted"
        );
        kani::cover!(variant == 2, "empty identifier is rejected");
        kani::cover!(variant == 3, "whitespace identifier is rejected");
        kani::cover!(variant == 4, "missing identifier is rejected");
        kani::cover!(variant == 5, "unknown service is rejected");
        kani::cover!(variant == 6, "exact configured bound is accepted");
        kani::cover!(variant == 7, "adjacent over-bound input is rejected");
        kani::cover!(variant == 8, "multibyte whitespace identifier is rejected");
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn bounded_symbolic_identity_gate_covers_missing_blank_exact_and_adjacent_limits() {
        let present: bool = kani::any();
        let blank: bool = kani::any();
        let bytes: usize = kani::any();
        let admissible = identifier_admissible(present, blank, bytes, 4096);
        assert_eq!(admissible, present && !blank && bytes <= 4096);
        let valid = identity_decision(Some(CanonicalService::Ec2), Some("i-0123ABcd"), 4096);
        assert_eq!(valid.map(|parts| parts.resource_id), Ok("i-0123ABcd"));
        let rejected = identity_decision(Some(CanonicalService::Ec2), Some(""), 4096);
        assert_eq!(rejected, Err(IdentityFault::Blank));
        kani::cover!(
            !present && bytes == 0,
            "missing identifier domain is reachable"
        );
        kani::cover!(
            present && blank && bytes == 0,
            "blank identifier domain is reachable"
        );
        kani::cover!(
            present && !blank && bytes == 4096,
            "exact maximum is reachable"
        );
        kani::cover!(
            present && !blank && bytes == 4097,
            "adjacent over-limit is reachable"
        );
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn bounded_symbolic_identifiers_are_preserved_case_sensitively() {
        let variant: u8 = kani::any();
        let identifier = match variant {
            0 => "i-0123ABcd",
            1 => "i-0123abcd",
            2 => "arn:aws:s3:::Bucket/Path/Object",
            _ => "resource-0001",
        };
        let result = identity_decision(Some(CanonicalService::Ec2), Some(identifier), 4096);
        assert_eq!(result.map(|parts| parts.resource_id), Ok(identifier));
        kani::cover!(variant == 0, "mixed-case EC2 identifier is reachable");
        kani::cover!(variant == 1, "lower-case EC2 identifier is reachable");
        kani::cover!(variant == 2, "S3 ARN with case-sensitive path is reachable");
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn case_sensitive_resource_spellings_remain_distinct_keys() {
        let upper = identity_decision(Some(CanonicalService::Ec2), Some("i-0123ABcd"), 4096);
        let lower = identity_decision(Some(CanonicalService::Ec2), Some("i-0123abcd"), 4096);
        assert_eq!(upper.map(|parts| parts.resource_id), Ok("i-0123ABcd"));
        assert_eq!(lower.map(|parts| parts.resource_id), Ok("i-0123abcd"));
        assert_ne!(
            upper.map(|parts| parts.resource_id),
            lower.map(|parts| parts.resource_id)
        );
        kani::cover!(
            upper.is_ok() && lower.is_ok(),
            "case variants are both admitted"
        );
    }

    #[kani::proof]
    fn exact_resource_limit_is_admitted_and_adjacent_over_limit_is_rejected() {
        let bytes: usize = kani::any();
        let accepted = identifier_admissible(true, false, bytes, 4096);
        assert_eq!(accepted, bytes <= 4096);
        kani::cover!(bytes == 4096, "exact resource limit is reachable");
        kani::cover!(
            bytes == 4097,
            "one above the configured resource limit is reachable"
        );
    }

    #[kani::proof]
    fn service_normalization_maps_known_labels_and_rejects_unknown_labels() {
        let variant: u8 = kani::any();
        let (label, expected) = match variant {
            0 => ("ec2", Some(CanonicalService::Ec2)),
            1 => ("Amazon Elastic Compute Cloud", Some(CanonicalService::Ec2)),
            2 => ("s3", Some(CanonicalService::S3)),
            3 => ("Amazon Simple Storage Service", Some(CanonicalService::S3)),
            _ => ("Unknown CUR service", None),
        };
        assert_eq!(canonical_service(label), expected);
        kani::cover!(variant == 0, "canonical service spelling is reachable");
        kani::cover!(variant == 1, "CUR EC2 label is reachable");
        kani::cover!(variant == 2, "canonical S3 spelling is reachable");
        kani::cover!(variant == 3, "CUR S3 label is reachable");
        kani::cover!(variant == 4, "unknown service rejection is reachable");
    }
}
