#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

macro_rules! services {
    (
        shared_elb: $first:literal $(| $shared:literal)*;
        $($kind:ident = $code:literal => $name:literal $(| $label:literal)*),+ $(,)?
    ) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[cfg_attr(flux, flux::refined_by(code: int))]
        pub(crate) enum CanonicalService {
            $(
                #[cfg_attr(flux, flux::variant(CanonicalService[$code]))]
                $kind,
            )+
        }

        #[cfg(inventory_verus)]
        verus! {
            impl CanonicalService {
                pub(super) closed spec fn label(self) -> &'static str {
                    match self { $(Self::$kind => $name),+ }
                }

                pub(super) closed spec fn explicit_service(value: &str) -> Option<CanonicalService> {
                    $(if value@ == $name@ $(|| value@ == $label@)* {
                        Some(CanonicalService::$kind)
                    } else)+ { None }
                }

                pub(super) closed spec fn shared_elb_label(value: &str) -> bool {
                    value@ == $first@ $(|| value@ == $shared@)*
                }
            }
        }

        impl CanonicalService {
            pub(crate) fn cur_aliases(self) -> &'static [&'static str] {
                match self {
                    $(Self::$kind => &[$name $(, $label)*]),+
                }
            }

            #[cfg_attr(inventory_verus, verus_spec(name => ensures
                name == self.label(),
                $((self == Self::$kind) == (name@ == $name@)),+
            ))]
            pub(crate) fn as_str(self) -> &'static str {
                match self {
                    $(Self::$kind => $name),+
                }
            }
        }

        #[cfg_attr(inventory_verus, verus_spec(result => ensures
            result == CanonicalService::explicit_service(value),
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
            shared == CanonicalService::shared_elb_label(value),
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
    Ec2 = 0 => "ec2" | "EC2" | "AmazonEC2" | "Amazon Elastic Compute Cloud"
        | "Amazon Elastic Compute Cloud - Compute" | "ebs" | "EBS" | "volume"
        | "Amazon Elastic Block Store",
    S3 = 1 => "s3" | "AmazonS3" | "Amazon Simple Storage Service",
    Rds = 2 => "rds" | "AmazonRDS" | "Amazon Relational Database Service",
    DynamoDb = 3 => "dynamodb" | "AmazonDynamoDB" | "Amazon DynamoDB",
    Lambda = 4 => "lambda" | "AWSLambda" | "AWS Lambda",
    ElasticLoadBalancing = 5 => "elastic-load-balancing",
    ElasticLoadBalancingV2 = 6 => "elastic-load-balancing-v2",
    CloudFront = 7 => "cloudfront" | "AmazonCloudFront" | "Amazon CloudFront",
    Elasticache = 8 => "elasticache" | "AmazonElastiCache" | "Amazon ElastiCache",
    Ecs = 9 => "ecs" | "AmazonECS" | "Amazon ECS" | "Amazon Elastic Container Service",
    Eks = 10 => "eks" | "AmazonEKS" | "Amazon EKS" | "Amazon Elastic Kubernetes Service",
    CloudWatch = 11 => "cloudwatch" | "Amazon CloudWatch" | "AmazonCloudWatch",
    Redshift = 12 => "redshift" | "AmazonRedshift" | "Amazon Redshift",
    Kinesis = 13 => "kinesis" | "AmazonKinesis" | "Amazon Kinesis",
    Sqs = 14 => "sqs" | "AWSQueueService" | "Amazon Simple Queue Service",
    Sns = 15 => "sns" | "AmazonSNS" | "Amazon Simple Notification Service",
    Efs = 16 => "efs" | "AmazonEFS" | "Amazon Elastic File System",
    Fsx = 17 => "fsx" | "AmazonFSx" | "Amazon FSx",
    Glue = 18 => "glue" | "AWSGlue" | "AWS Glue",
    Route53 = 19 => "route-53" | "route53" | "AmazonRoute53" | "Amazon Route 53",
    OpenSearch = 20 => "opensearch" | "es" | "AmazonES"
        | "Amazon OpenSearch Service" | "Amazon Elasticsearch Service",
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ElbGeneration {
    Classic,
    V2,
}

impl ElbGeneration {
    #[cfg_attr(inventory_verus, verus_spec(service => ensures
        service == if self == Self::Classic { CanonicalService::ElasticLoadBalancing }
            else { CanonicalService::ElasticLoadBalancingV2 },
    ))]
    fn service(self) -> CanonicalService {
        match self {
            Self::Classic => CanonicalService::ElasticLoadBalancing,
            Self::V2 => CanonicalService::ElasticLoadBalancingV2,
        }
    }
}

pub(crate) fn scoped_elb_generation(
    account: &str,
    region: &str,
    identifier: &str,
) -> Option<ElbGeneration> {
    let mut arn = identifier.splitn(6, ':');
    if arn.next()? != "arn" {
        return None;
    }
    let partition = arn.next()?;
    if arn.next()? != "elasticloadbalancing"
        || !elb_scope_matches(
            (partition, arn.next()?, arn.next()?),
            (partition_for_elb_region(region)?, region, account),
        )
    {
        return None;
    }
    elb_path_generation(arn.next()?)
}

fn elb_path_generation(resource: &str) -> Option<ElbGeneration> {
    let mut path = resource.splitn(6, '/');
    match (
        path.next()?,
        path.next()?,
        path.next(),
        path.next(),
        path.next(),
        path.next(),
    ) {
        ("loadbalancer", name, None, None, None, None) if elb_name(name) => {
            Some(ElbGeneration::Classic)
        }
        ("loadbalancer", "app" | "net" | "gwy", Some(name), Some(id), None, None)
        | ("targetgroup" | "truststore", name, Some(id), None, None, None)
            if elb_name(name) && elbv2_id(id) =>
        {
            Some(ElbGeneration::V2)
        }
        ("listener", "app" | "net" | "gwy", Some(name), Some(lb), Some(listener), None)
            if elb_name(name) && elbv2_id(lb) && elbv2_id(listener) =>
        {
            Some(ElbGeneration::V2)
        }
        (
            "listener-rule",
            kind @ ("app" | "net"),
            Some(name),
            Some(lb),
            Some(listener),
            Some(rule),
        ) if elb_name(name)
            && elbv2_id(lb)
            && elbv2_id(listener)
            && (matches!((kind, rule), ("app", "1") | ("net", "default")) || elbv2_id(rule)) =>
        {
            Some(ElbGeneration::V2)
        }
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (actual.0@ == expected.0@ && actual.1@ == expected.1@ && actual.2@ == expected.2@),
))]
fn elb_scope_matches(actual: (&str, &str, &str), expected: (&str, &str, &str)) -> bool {
    actual.0 == expected.0 && actual.1 == expected.1 && actual.2 == expected.2
}

#[cfg_attr(inventory_verus, verus_spec(resolved => ensures
    resolved == if explicit.is_some() { explicit }
        else if shared_arn == Some(ElbGeneration::Classic) {
            Some(CanonicalService::ElasticLoadBalancing)
        } else if shared_arn == Some(ElbGeneration::V2) {
            Some(CanonicalService::ElasticLoadBalancingV2)
        } else { None },
))]
pub(crate) fn resolve_service(
    explicit: Option<CanonicalService>,
    shared_arn: Option<ElbGeneration>,
) -> Option<CanonicalService> {
    match (explicit, shared_arn) {
        (Some(_), _) => explicit,
        (None, Some(generation)) => Some(generation.service()),
        (None, None) => None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(generation => ensures
    (generation == Some(ElbGeneration::Classic)) == (service == CanonicalService::ElasticLoadBalancing),
    (generation == Some(ElbGeneration::V2)) == (service == CanonicalService::ElasticLoadBalancingV2),
    generation.is_none() == (service != CanonicalService::ElasticLoadBalancing
        && service != CanonicalService::ElasticLoadBalancingV2),
))]
pub(crate) fn elb_generation(service: CanonicalService) -> Option<ElbGeneration> {
    match service {
        CanonicalService::ElasticLoadBalancing => Some(ElbGeneration::Classic),
        CanonicalService::ElasticLoadBalancingV2 => Some(ElbGeneration::V2),
        CanonicalService::Ec2
        | CanonicalService::S3
        | CanonicalService::Rds
        | CanonicalService::DynamoDb
        | CanonicalService::Lambda
        | CanonicalService::CloudFront
        | CanonicalService::Elasticache
        | CanonicalService::Ecs
        | CanonicalService::Eks
        | CanonicalService::CloudWatch
        | CanonicalService::Redshift
        | CanonicalService::Kinesis
        | CanonicalService::Sqs
        | CanonicalService::Sns
        | CanonicalService::Efs
        | CanonicalService::Fsx
        | CanonicalService::Glue
        | CanonicalService::Route53
        | CanonicalService::OpenSearch => None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if scoped_arn == Some(expected) { Ok(()) } else { Err(UnmatchedReason::UnknownService) },
))]
pub(crate) fn require_elb_scope(
    expected: ElbGeneration,
    scoped_arn: Option<ElbGeneration>,
) -> Result<(), UnmatchedReason> {
    match (expected, scoped_arn) {
        (ElbGeneration::Classic, Some(ElbGeneration::Classic))
        | (ElbGeneration::V2, Some(ElbGeneration::V2)) => Ok(()),
        _ => Err(UnmatchedReason::UnknownService),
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
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn elbv2_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum UnmatchedReason {
    #[cfg_attr(flux, flux::variant(UnmatchedReason[0]))]
    MissingResourceId,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[1]))]
    BlankResourceId,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[2]))]
    ResourceIdTooLong,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[3]))]
    InvalidResourceId,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[4]))]
    MissingAccount,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[5]))]
    InvalidAccount,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[6]))]
    MissingRegion,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[7]))]
    InvalidRegion,
    #[cfg_attr(flux, flux::variant(UnmatchedReason[8]))]
    UnknownService,
}

#[cfg_attr(flux, flux::sig(fn(bytes: usize, maximum: usize) -> Result<(), UnmatchedReason>[bytes <= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if bytes > maximum { Err(UnmatchedReason::InvalidRegion) } else { Ok(()) },
))]
pub(crate) fn check_region_size(bytes: usize, maximum: usize) -> Result<(), UnmatchedReason> {
    if bytes > maximum {
        Err(UnmatchedReason::InvalidRegion)
    } else {
        Ok(())
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if account_bytes == 0 { Err(UnmatchedReason::MissingAccount) }
        else if !account_valid { Err(UnmatchedReason::InvalidAccount) }
        else if region_bytes == 0 { Err(UnmatchedReason::MissingRegion) }
        else if !region_valid { Err(UnmatchedReason::InvalidRegion) }
        else { Ok(()) },
))]
pub(crate) fn validate_scope(
    account_bytes: usize,
    account_valid: bool,
    region_bytes: usize,
    region_valid: bool,
) -> Result<(), UnmatchedReason> {
    if account_bytes == 0 {
        return Err(UnmatchedReason::MissingAccount);
    }
    if !account_valid {
        return Err(UnmatchedReason::InvalidAccount);
    }
    if region_bytes == 0 {
        return Err(UnmatchedReason::MissingRegion);
    }
    if !region_valid {
        return Err(UnmatchedReason::InvalidRegion);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_spec(fault => ensures
    fault == if resource_valid { scope_fault } else { UnmatchedReason::InvalidResourceId },
))]
pub(crate) fn resource_or_scope_fault(
    resource_valid: bool,
    scope_fault: UnmatchedReason,
) -> UnmatchedReason {
    if resource_valid {
        scope_fault
    } else {
        UnmatchedReason::InvalidResourceId
    }
}

#[cfg_attr(flux, flux::sig(fn(Result<I, E>[@ok]) -> Result<I, UnmatchedReason>[ok]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == parsed.is_ok(),
    result.is_ok() ==> result->Ok_0 == parsed->Ok_0,
    parsed.is_err() ==> result == Err(UnmatchedReason::InvalidResourceId),
))]
pub(crate) fn typed_resource<I, E>(parsed: Result<I, E>) -> Result<I, UnmatchedReason> {
    match parsed {
        Ok(resource) => Ok(resource),
        Err(_) => Err(UnmatchedReason::InvalidResourceId),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct KeyFields<A, R, S, I> {
    pub(crate) account: A,
    pub(crate) region: R,
    pub(crate) service: S,
    pub(crate) resource_id: I,
}

#[cfg_attr(flux, flux::sig(fn(
    Result<A, E>[@a], Result<R, E>[@r], Result<S, E>[@s], I
) -> Result<KeyFields<A, R, S, I>, UnmatchedReason>[a && r && s]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (account.is_ok() && region.is_ok() && service.is_ok()),
    result.is_ok() ==> result == Ok(KeyFields {
        account: account->Ok_0,
        region: region->Ok_0,
        service: service->Ok_0,
        resource_id,
    }),
    account.is_err() ==> result == Err(UnmatchedReason::InvalidAccount),
    account.is_ok() && region.is_err() ==> result == Err(UnmatchedReason::InvalidRegion),
    account.is_ok() && region.is_ok() && service.is_err()
        ==> result == Err(UnmatchedReason::UnknownService),
))]
pub(crate) fn typed_key<A, R, S, I, E>(
    account: Result<A, E>,
    region: Result<R, E>,
    service: Result<S, E>,
    resource_id: I,
) -> Result<KeyFields<A, R, S, I>, UnmatchedReason> {
    let Ok(resolved_account) = account else {
        return Err(UnmatchedReason::InvalidAccount);
    };
    let Ok(resolved_region) = region else {
        return Err(UnmatchedReason::InvalidRegion);
    };
    let Ok(resolved_service) = service else {
        return Err(UnmatchedReason::UnknownService);
    };
    Ok(KeyFields {
        account: resolved_account,
        region: resolved_region,
        service: resolved_service,
        resource_id,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(service_code: int))]
pub(crate) struct IdentityParts<'a> {
    #[cfg_attr(flux, flux::field(CanonicalService[service_code]))]
    pub(crate) service: CanonicalService,
    pub(crate) resource_id: &'a str,
}

#[cfg_attr(flux, flux::sig(fn(bytes: usize, blank: bool, maximum: usize) ->
    Result<usize{v: v == bytes && 0 < v && v <= maximum}, UnmatchedReason{fault:
        (fault == 1 && bytes <= maximum && (bytes == 0 || blank))
            || (fault == 2 && bytes > maximum)
    }>
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if bytes > maximum { Err(UnmatchedReason::ResourceIdTooLong) }
        else if bytes == 0 || blank { Err(UnmatchedReason::BlankResourceId) }
        else { Ok(bytes) },
))]
fn admit_identifier(bytes: usize, blank: bool, maximum: usize) -> Result<usize, UnmatchedReason> {
    if bytes > maximum {
        Err(UnmatchedReason::ResourceIdTooLong)
    } else if bytes == 0 || blank {
        Err(UnmatchedReason::BlankResourceId)
    } else {
        Ok(bytes)
    }
}

#[cfg_attr(flux, flux::sig(fn(bytes: &[u8][@n], maximum: usize) ->
    Result<usize{v: v == n && 0 < v && v <= maximum}, UnmatchedReason>
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if bytes.len() > maximum { Err(UnmatchedReason::ResourceIdTooLong) }
        else if blank_suffix(bytes@, 0) { Err(UnmatchedReason::BlankResourceId) }
        else { Ok(bytes.len()) },
    result.is_ok() ==> 0 < result.unwrap() <= maximum,
))]
fn admit_resource_bytes(bytes: &[u8], maximum: usize) -> Result<usize, UnmatchedReason> {
    let length = bytes.len();
    let blank = length <= maximum && is_whitespace_only(bytes);
    admit_identifier(length, blank, maximum)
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

    pub(super) closed spec fn has_identifier(text: &str, maximum: usize) -> bool {
        0 < text.len() <= maximum && !blank_suffix(text.spec_bytes(), 0)
    }

    pub(super) closed spec fn blank_identifier(text: &str, maximum: usize) -> bool {
        text.len() <= maximum && blank_suffix(text.spec_bytes(), 0)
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

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn arn_prefix(text: &str) -> bool {
        let bytes = text.spec_bytes();
        byte_at_spec(bytes, 0) == 97 && byte_at_spec(bytes, 1) == 114
            && byte_at_spec(bytes, 2) == 110 && byte_at_spec(bytes, 3) == 58
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == arn_prefix(text),))]
pub(super) fn has_arn_prefix(text: &str) -> bool {
    let bytes = text.as_bytes();
    byte_at(bytes, 0) == b'a'
        && byte_at(bytes, 1) == b'r'
        && byte_at(bytes, 2) == b'n'
        && byte_at(bytes, 3) == b':'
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
    match (
        first,
        byte_at(bytes, second_index),
        byte_at(bytes, third_index),
    ) {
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
    while bytes.get(index).is_some() {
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.service == service,
    result.resource_id == resource_id,
))]
#[cfg_attr(
    flux,
    flux::sig(fn(service: CanonicalService[@service_code], resource_id: &str) -> IdentityParts[service_code])
)]
fn identity_parts<'a>(service: CanonicalService, resource_id: &'a str) -> IdentityParts<'a> {
    IdentityParts {
        service,
        resource_id,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (
        service.is_some() && resource_id.is_some() && has_identifier(resource_id.unwrap(), maximum)
    ),
    result.is_ok() ==> result.unwrap().service == service.unwrap(),
    result.is_ok() ==> result.unwrap().resource_id == resource_id.unwrap(),
    result.is_ok() ==> 0 < result.unwrap().resource_id.len() <= maximum,
    (result == Err(UnmatchedReason::MissingResourceId)) == resource_id.is_none(),
    (result == Err(UnmatchedReason::BlankResourceId)) == (
        resource_id.is_some() && blank_identifier(resource_id.unwrap(), maximum)
    ),
    (result == Err(UnmatchedReason::ResourceIdTooLong)) == (
        resource_id.is_some() && resource_id.unwrap().len() > maximum
    ),
    (result == Err(UnmatchedReason::UnknownService)) == (
        service.is_none() && resource_id.is_some() && has_identifier(resource_id.unwrap(), maximum)
    ),
))]
pub(crate) fn identity_decision<'a>(
    service: Option<CanonicalService>,
    resource_id: Option<&'a str>,
    maximum: usize,
) -> Result<IdentityParts<'a>, UnmatchedReason> {
    let Some(present_resource_id) = resource_id else {
        return Err(UnmatchedReason::MissingResourceId);
    };
    admit_resource_bytes(present_resource_id.as_bytes(), maximum)?;
    let Some(present_service) = service else {
        return Err(UnmatchedReason::UnknownService);
    };
    Ok(identity_parts(present_service, present_resource_id))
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

    fn open_search_identifier_is_preserved_with_its_canonical_service() {
        proof {
            reveal_strlit("arn:aws:es:us-east-1:210987654321:domain/Orders");
            vstd::string::is_ascii_spec_bytes(
                "arn:aws:es:us-east-1:210987654321:domain/Orders",
            );
            reveal_with_fuel(blank_suffix, 2);
            assert(!blank_suffix(
                "arn:aws:es:us-east-1:210987654321:domain/Orders".spec_bytes(),
                0,
            ));
        }
        let service = canonical_service("AmazonES");
        assert(service == Some(CanonicalService::OpenSearch));
        match service {
            Some(service) => {
                let first = identity_decision(
                    Some(service),
                    Some("arn:aws:es:us-east-1:210987654321:domain/Orders"),
                    4096,
                );
                let second = identity_decision(
                    Some(service),
                    Some("arn:aws:es:us-east-1:210987654321:domain/Orders"),
                    4096,
                );
                match first {
                    Ok(parts) => {
                        assert(parts.service == CanonicalService::OpenSearch);
                        assert(parts.resource_id
                            == "arn:aws:es:us-east-1:210987654321:domain/Orders");
                        assert(second == Ok(parts));
                    },
                    Err(_) => assert(false),
                }
            },
            None => assert(false),
        }
    }

    fn blank_identifier_after_acceptance_cannot_produce_a_key() {
        proof {
            reveal_strlit("i-0123ABcd");
            reveal_strlit("");
            reveal_strlit(" \t\n");
            reveal_strlit("\u{2003}\u{00a0}");
            assert("\u{2003}\u{00a0}"@ =~= seq!['\u{2003}', '\u{00a0}']);
            assert('\u{2003}' as u32 == 0x2003);
            assert('\u{00a0}' as u32 == 0xa0);
            assert(vstd::utf8::encode_scalar(0x2003)
                =~= seq![0xe2u8, 0x80u8, 0x83u8]) by (compute);
            assert(vstd::utf8::encode_scalar(0xa0)
                =~= seq![0xc2u8, 0xa0u8]) by (compute);
            reveal_with_fuel(vstd::utf8::encode_utf8, 3);
            assert("\u{2003}\u{00a0}".spec_bytes()
                =~= seq![0xe2u8, 0x80u8, 0x83u8, 0xc2u8, 0xa0u8]);
            vstd::string::is_ascii_spec_bytes("i-0123ABcd");
            vstd::string::is_ascii_spec_bytes("");
            vstd::string::is_ascii_spec_bytes(" \t\n");
            reveal_with_fuel(blank_suffix, 5);
            assert(!blank_suffix("i-0123ABcd".spec_bytes(), 0));
            assert(blank_suffix("".spec_bytes(), 0));
            assert(blank_suffix(" \t\n".spec_bytes(), 0));
            assert(blank_suffix("\u{2003}\u{00a0}".spec_bytes(), 0));
        }
        let valid = identity_decision(Some(CanonicalService::Ec2), Some("i-0123ABcd"), 4096);
        assert(valid.is_ok());
        let blank = identity_decision(Some(CanonicalService::Ec2), Some(""), 4096);
        assert(blank == Err(UnmatchedReason::BlankResourceId));
        let whitespace = identity_decision(Some(CanonicalService::Ec2), Some(" \t\n"), 4096);
        assert(whitespace == Err(UnmatchedReason::BlankResourceId));
        let unicode_whitespace = identity_decision(
            Some(CanonicalService::Ec2),
            Some("\u{2003}\u{00a0}"),
            4096,
        );
        assert(unicode_whitespace == Err(UnmatchedReason::BlankResourceId));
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
            ==> result == Err(UnmatchedReason::BlankResourceId));
        assert(resource_id.len() > maximum ==> result == Err(UnmatchedReason::ResourceIdTooLong));
    }

    fn known_service_names_have_stable_canonical_values() {
        proof {
            reveal_strlit("opensearch");
            vstd::string::is_ascii_spec_bytes("opensearch");
            reveal_strlit("arn:aws:es:us-east-1:210987654321:domain/Orders");
            vstd::string::is_ascii_spec_bytes(
                "arn:aws:es:us-east-1:210987654321:domain/Orders",
            );
            reveal_with_fuel(blank_suffix, 2);
            assert(!blank_suffix(
                "arn:aws:es:us-east-1:210987654321:domain/Orders".spec_bytes(), 0,
            ));
        }
        let product = canonical_service("AmazonEC2");
        let volume = canonical_service("ebs");
        let alias = canonical_service("Amazon Simple Storage Service");
        let opensearch = canonical_service("AmazonES");
        let opensearch_alias = canonical_service("Amazon OpenSearch Service");
        let elasticsearch_alias = canonical_service("Amazon Elasticsearch Service");
        let unknown = canonical_service("unknown");
        assert(product == Some(CanonicalService::Ec2));
        assert(volume == product);
        assert(alias == Some(CanonicalService::S3));
        assert(opensearch == Some(CanonicalService::OpenSearch));
        assert(opensearch_alias == opensearch);
        assert(elasticsearch_alias == opensearch);
        match opensearch {
            Some(service) => {
                assert(service == CanonicalService::OpenSearch);
                let canonical = service.as_str();
                assert(canonical@ == "opensearch"@);
                let decision = identity_decision(
                    Some(service),
                    Some("arn:aws:es:us-east-1:210987654321:domain/Orders"),
                    4096,
                );
                match decision {
                    Ok(parts) => {
                        assert(parts.service == CanonicalService::OpenSearch);
                        assert(parts.resource_id
                            == "arn:aws:es:us-east-1:210987654321:domain/Orders");
                    },
                    Err(_) => assert(false),
                }
            },
            None => assert(false),
        }
        assert(unknown == None);
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::super::{CurResourceIdentity, normalize_cur_resource_identity};
    use super::{
        CanonicalService, IdentityParts, UnmatchedReason, admit_identifier, canonical_service,
        identity_decision,
    };

    #[kani::proof]
    #[kani::unwind(32)]
    fn bounded_symbolic_identity_decisions_cover_acceptance_and_rejection() {
        let accepted = |service, resource_id, maximum| {
            (
                Some(service),
                Some(resource_id),
                maximum,
                Ok(IdentityParts {
                    service,
                    resource_id,
                }),
            )
        };
        let variant: u8 = kani::any();
        let (service, resource_id, maximum, expected) = match variant {
            0 => accepted(CanonicalService::Ec2, "i-0123ABcd", 4096),
            1 => accepted(CanonicalService::Ec2, "i-0123abcd", 4096),
            2 => (
                Some(CanonicalService::Ec2),
                Some(""),
                4096,
                Err(UnmatchedReason::BlankResourceId),
            ),
            3 => (
                Some(CanonicalService::Ec2),
                Some(" \t\n"),
                4096,
                Err(UnmatchedReason::BlankResourceId),
            ),
            4 => (
                Some(CanonicalService::Ec2),
                None,
                4096,
                Err(UnmatchedReason::MissingResourceId),
            ),
            5 => (
                None,
                Some("resource-1"),
                4096,
                Err(UnmatchedReason::UnknownService),
            ),
            6 => accepted(CanonicalService::S3, "abc", 3),
            8 => (
                Some(CanonicalService::Ec2),
                Some("\u{1680}\u{85}"),
                4096,
                Err(UnmatchedReason::BlankResourceId),
            ),
            9 => accepted(CanonicalService::Ec2, "resource-0001", 4096),
            _ => (
                Some(CanonicalService::S3),
                Some("abcd"),
                3,
                Err(UnmatchedReason::ResourceIdTooLong),
            ),
        };
        assert_eq!(identity_decision(service, resource_id, maximum), expected,);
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
        kani::cover!(
            variant == 9,
            "opaque identifier passes the EC2 admission gate"
        );
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn bounded_symbolic_identity_gate_covers_missing_blank_exact_and_adjacent_limits() {
        let present: bool = kani::any();
        let blank: bool = kani::any();
        let bytes: usize = kani::any();
        let admitted = admit_identifier(bytes, blank, 4096);
        assert_eq!(admitted.is_ok(), !blank && (1..=4096).contains(&bytes));
        if let Ok(length) = admitted {
            assert_eq!(length, bytes);
        }
        assert_eq!(
            admitted == Err(UnmatchedReason::ResourceIdTooLong),
            bytes > 4096
        );
        assert_eq!(
            admitted == Err(UnmatchedReason::BlankResourceId),
            bytes <= 4096 && (bytes == 0 || blank)
        );
        let valid = identity_decision(Some(CanonicalService::Ec2), Some("i-0123ABcd"), 4096);
        assert_eq!(valid.map(|parts| parts.resource_id), Ok("i-0123ABcd"));
        let resource = if present { Some("") } else { None };
        let rejected = identity_decision(Some(CanonicalService::Ec2), resource, 4096);
        let reason = if present {
            UnmatchedReason::BlankResourceId
        } else {
            UnmatchedReason::MissingResourceId
        };
        assert_eq!(rejected, Err(reason));
        kani::cover!(
            !present && rejected == Err(UnmatchedReason::MissingResourceId),
            "missing identifier is rejected"
        );
        kani::cover!(
            present && rejected == Err(UnmatchedReason::BlankResourceId),
            "blank identifier is rejected"
        );
        kani::cover!(
            bytes == 4096 && admitted == Ok(4096),
            "exact maximum is admitted"
        );
        kani::cover!(
            bytes == 4097 && admitted == Err(UnmatchedReason::ResourceIdTooLong),
            "adjacent over-limit is rejected"
        );
    }

    #[kani::proof]
    #[kani::unwind(96)]
    fn public_normalizer_checks_s3_object_case_scope_and_unknown_form() {
        let account = "123456789012";
        let region = "us-east-1";
        let case = kani::any::<u8>() % 4;
        let id = match case {
            0 => "arn:aws:s3:::cost-data/CurReport.csv",
            1 => "arn:aws:s3:::cost-data/curreport.csv",
            2 => "arn:aws-cn:s3:::cost-data/CurReport.csv",
            _ => "arn:aws:s3-object-lambda:us-east-1:123456789012:accesspoint/reports",
        };
        let identity = normalize_cur_resource_identity(account, region, "AmazonS3", Some(id));
        let fields = match &identity {
            CurResourceIdentity::Matched(key) => Ok((
                key.account().as_str(),
                key.region().as_str(),
                key.service().as_str(),
                key.resource_id().as_str(),
            )),
            CurResourceIdentity::Unmatched(reason) => Err(*reason),
        };
        let expected = if case < 2 {
            Ok((account, region, "s3", id))
        } else {
            Err(UnmatchedReason::UnknownService)
        };
        assert_eq!(fields, expected);
        kani::cover!(case == 0 && fields.is_ok(), "mixed-case S3 object matches");
        kani::cover!(case == 1 && fields.is_ok(), "lowercase S3 object matches");
        kani::cover!(
            case == 2 && fields.is_err(),
            "wrong-partition S3 object is rejected"
        );
        kani::cover!(
            case == 3 && fields.is_err(),
            "unlisted S3 Object Lambda form is rejected"
        );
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
        let accepted = admit_identifier(bytes, false, 4096);
        assert_eq!(accepted.is_ok(), (1..=4096).contains(&bytes));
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
            4 => ("es", Some(CanonicalService::OpenSearch)),
            5 => ("AmazonES", Some(CanonicalService::OpenSearch)),
            6 => (
                "Amazon OpenSearch Service",
                Some(CanonicalService::OpenSearch),
            ),
            7 => (
                "Amazon Elasticsearch Service",
                Some(CanonicalService::OpenSearch),
            ),
            _ => ("Unknown CUR service", None),
        };
        assert_eq!(canonical_service(label), expected);
        kani::cover!(variant == 0, "canonical service spelling is reachable");
        kani::cover!(variant == 1, "CUR EC2 label is reachable");
        kani::cover!(variant == 2, "canonical S3 spelling is reachable");
        kani::cover!(variant == 3, "CUR S3 label is reachable");
        kani::cover!(variant == 4, "OpenSearch service spelling is reachable");
        kani::cover!(variant == 5, "AmazonES service label is reachable");
        kani::cover!(variant == 6, "OpenSearch product label is reachable");
        kani::cover!(variant == 7, "Elasticsearch product label is reachable");
        kani::cover!(variant >= 8, "unknown service rejection is reachable");
    }
}
