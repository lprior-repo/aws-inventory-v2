#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CanonicalService {
    Ec2,
    S3,
    Rds,
    DynamoDb,
    Lambda,
    ElasticLoadBalancing,
    Ebs,
    Elasticache,
    Ecs,
    Eks,
    CloudWatch,
    Redshift,
    Kinesis,
    Sqs,
    Sns,
    Efs,
    Fsx,
    Glue,
    Route53,
}

impl CanonicalService {
    #[cfg_attr(inventory_verus, verus_verify)]
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Ec2 => "ec2",
            Self::S3 => "s3",
            Self::Rds => "rds",
            Self::DynamoDb => "dynamodb",
            Self::Lambda => "lambda",
            Self::ElasticLoadBalancing => "elasticloadbalancing",
            Self::Ebs => "ebs",
            Self::Elasticache => "elasticache",
            Self::Ecs => "ecs",
            Self::Eks => "eks",
            Self::CloudWatch => "cloudwatch",
            Self::Redshift => "redshift",
            Self::Kinesis => "kinesis",
            Self::Sqs => "sqs",
            Self::Sns => "sns",
            Self::Efs => "efs",
            Self::Fsx => "fsx",
            Self::Glue => "glue",
            Self::Route53 => "route53",
        }
    }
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

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (
        service.is_some()
            && resource_id.is_some()
            && !blank
            && resource_id.unwrap().len() > 0
            && resource_id.unwrap().len() <= maximum
    ),
    result.is_ok() ==> result.unwrap().service == service.unwrap(),
    result.is_ok() ==> result.unwrap().resource_id == resource_id.unwrap(),
    (result == Err(IdentityFault::Missing)) == resource_id.is_none(),
    (result == Err(IdentityFault::Blank)) == (
        resource_id.is_some() && (blank || resource_id.unwrap().len() == 0)
    ),
    (result == Err(IdentityFault::TooLong)) == (
        resource_id.is_some()
            && !blank
            && resource_id.unwrap().len() > 0
            && resource_id.unwrap().len() > maximum
    ),
    (result == Err(IdentityFault::UnknownService)) == (
        service.is_none()
            && resource_id.is_some()
            && !blank
            && resource_id.unwrap().len() > 0
            && resource_id.unwrap().len() <= maximum
    ),
))]
pub(crate) fn identity_decision<'a>(
    service: Option<CanonicalService>,
    resource_id: Option<&'a str>,
    blank: bool,
    maximum: usize,
) -> Result<IdentityParts<'a>, IdentityFault> {
    let Some(resource_id) = resource_id else {
        return Err(IdentityFault::Missing);
    };
    if blank {
        return Err(IdentityFault::Blank);
    }
    if resource_id.is_empty() {
        return Err(IdentityFault::Blank);
    }
    if !identifier_admissible(true, blank, resource_id.len(), maximum) {
        return Err(IdentityFault::TooLong);
    }
    let Some(service) = service else {
        return Err(IdentityFault::UnknownService);
    };
    Ok(IdentityParts {
        service,
        resource_id,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn canonical_service(value: &str) -> Option<CanonicalService> {
    match value {
        "ec2" | "Amazon Elastic Compute Cloud" | "Amazon Elastic Compute Cloud - Compute" => {
            Some(CanonicalService::Ec2)
        }
        "s3" | "Amazon Simple Storage Service" => Some(CanonicalService::S3),
        "rds" | "Amazon Relational Database Service" => Some(CanonicalService::Rds),
        "dynamodb" | "Amazon DynamoDB" => Some(CanonicalService::DynamoDb),
        "lambda" | "AWS Lambda" => Some(CanonicalService::Lambda),
        "elasticloadbalancing" | "Elastic Load Balancing" | "Amazon Elastic Load Balancing" => {
            Some(CanonicalService::ElasticLoadBalancing)
        }
        "ebs" | "Amazon Elastic Block Store" => Some(CanonicalService::Ebs),
        "elasticache" | "Amazon ElastiCache" => Some(CanonicalService::Elasticache),
        "ecs" | "Amazon ECS" | "Amazon Elastic Container Service" => Some(CanonicalService::Ecs),
        "eks" | "Amazon EKS" | "Amazon Elastic Kubernetes Service" => Some(CanonicalService::Eks),
        "cloudwatch" | "Amazon CloudWatch" | "AmazonCloudWatch" => Some(CanonicalService::CloudWatch),
        "redshift" | "Amazon Redshift" => Some(CanonicalService::Redshift),
        "kinesis" | "Amazon Kinesis" => Some(CanonicalService::Kinesis),
        "sqs" | "Amazon Simple Queue Service" => Some(CanonicalService::Sqs),
        "sns" | "Amazon Simple Notification Service" => Some(CanonicalService::Sns),
        "efs" | "Amazon Elastic File System" => Some(CanonicalService::Efs),
        "fsx" | "Amazon FSx" => Some(CanonicalService::Fsx),
        "glue" | "AWS Glue" => Some(CanonicalService::Glue),
        "route53" | "Amazon Route 53" => Some(CanonicalService::Route53),
        _ => None,
    }
}

#[cfg(inventory_verus)]
verus! {
    fn identity_decision_preserves_the_exact_known_service_and_resource() {
        let service = canonical_service("Amazon Elastic Compute Cloud");
        assert(service == Some(CanonicalService::Ec2));
        let key = identity_decision(service, Some("i-0123ABcd"), false, 4096);
        match key {
            Ok(parts) => {
                assert(parts.service == CanonicalService::Ec2);
                assert(parts.resource_id == "i-0123ABcd");
                assert(parts.service.as_str() == "ec2");
            },
            Err(_) => assert(false),
        }
    }

    fn blank_identifier_after_acceptance_cannot_produce_a_key() {
        let valid = identity_decision(Some(CanonicalService::Ec2), Some("i-0123ABcd"), false, 4096);
        assert(valid.is_ok());
        let blank = identity_decision(Some(CanonicalService::Ec2), Some(""), true, 4096);
        assert(blank == Err(IdentityFault::Blank));
        let whitespace = identity_decision(Some(CanonicalService::Ec2), Some(" \t\n"), true, 4096);
        assert(whitespace == Err(IdentityFault::Blank));
    }

    fn identity_decision_preserves_identifier_and_service(
        service: CanonicalService,
        resource_id: &str,
        blank: bool,
        maximum: usize,
    ) {
        let result = identity_decision(Some(service), Some(resource_id), blank, maximum);
        if result.is_ok() {
            assert(result.unwrap().service == service);
            assert(result.unwrap().resource_id == resource_id);
            assert(!blank);
            assert(resource_id.len() <= maximum);
        }
        if blank {
            assert(result == Err(IdentityFault::Blank));
        }
        if !blank && resource_id.len() > maximum {
            assert(result == Err(IdentityFault::TooLong));
        }
    }

    fn known_service_names_have_stable_canonical_values() {
        assert(canonical_service("ec2") == Some(CanonicalService::Ec2));
        assert(canonical_service("Amazon Elastic Compute Cloud") == Some(CanonicalService::Ec2));
        assert(canonical_service("s3") == Some(CanonicalService::S3));
        assert(canonical_service("Amazon Simple Storage Service") == Some(CanonicalService::S3));
        assert(canonical_service("unknown") == None);
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        CanonicalService, IdentityFault, IdentityParts, canonical_service, identity_decision,
        identifier_admissible,
    };

    #[kani::proof]
    fn bounded_symbolic_identity_decisions_cover_acceptance_and_rejection() {
        let variant: u8 = kani::any();
        let (service, resource_id, blank, maximum, expected) = match variant {
            0 => (
                Some(CanonicalService::Ec2),
                Some("i-0123ABcd"),
                false,
                4096,
                Ok(IdentityParts {
                    service: CanonicalService::Ec2,
                    resource_id: "i-0123ABcd",
                }),
            ),
            1 => (
                Some(CanonicalService::Ec2),
                Some("i-0123abcd"),
                false,
                4096,
                Ok(IdentityParts {
                    service: CanonicalService::Ec2,
                    resource_id: "i-0123abcd",
                }),
            ),
            2 => (
                Some(CanonicalService::Ec2),
                Some(""),
                true,
                4096,
                Err(IdentityFault::Blank),
            ),
            3 => (
                Some(CanonicalService::Ec2),
                Some(" \t\n"),
                true,
                4096,
                Err(IdentityFault::Blank),
            ),
            4 => (
                Some(CanonicalService::Ec2),
                None,
                false,
                4096,
                Err(IdentityFault::Missing),
            ),
            5 => (
                None,
                Some("resource-1"),
                false,
                4096,
                Err(IdentityFault::UnknownService),
            ),
            6 => (
                Some(CanonicalService::S3),
                Some("abc"),
                false,
                3,
                Ok(IdentityParts {
                    service: CanonicalService::S3,
                    resource_id: "abc",
                }),
            ),
            _ => (
                Some(CanonicalService::S3),
                Some("abcd"),
                false,
                3,
                Err(IdentityFault::TooLong),
            ),
        };
        assert_eq!(
            identity_decision(service, resource_id, blank, maximum),
            expected,
        );
        kani::cover!(variant == 0, "mixed-case EC2 identifier is accepted");
        kani::cover!(variant == 1, "lower-case EC2 identifier is separately accepted");
        kani::cover!(variant == 2, "empty identifier is rejected");
        kani::cover!(variant == 3, "whitespace identifier is rejected");
        kani::cover!(variant == 4, "missing identifier is rejected");
        kani::cover!(variant == 5, "unknown service is rejected");
        kani::cover!(variant == 6, "exact configured bound is accepted");
        kani::cover!(variant == 7, "adjacent over-bound input is rejected");
    }

    #[kani::proof]
    fn bounded_symbolic_identity_gate_covers_missing_blank_exact_and_adjacent_limits() {
        let present: bool = kani::any();
        let blank: bool = kani::any();
        let bytes: usize = kani::any();
        let admissible = identifier_admissible(present, blank, bytes, 4096);
        assert_eq!(admissible, present && !blank && bytes <= 4096);
        let valid = identity_decision(
            Some(CanonicalService::Ec2),
            Some("i-0123ABcd"),
            false,
            4096,
        );
        assert_eq!(valid.map(|parts| parts.resource_id), Ok("i-0123ABcd"));
        let rejected = identity_decision(
            Some(CanonicalService::Ec2),
            Some(""),
            true,
            4096,
        );
        assert_eq!(rejected, Err(IdentityFault::Blank));
        kani::cover!(!present && bytes == 0, "missing identifier domain is reachable");
        kani::cover!(present && blank && bytes == 0, "blank identifier domain is reachable");
        kani::cover!(present && !blank && bytes == 4096, "exact maximum is reachable");
        kani::cover!(present && !blank && bytes == 4097, "adjacent over-limit is reachable");
    }

    #[kani::proof]
    fn bounded_symbolic_identifiers_are_preserved_case_sensitively() {
        let variant: u8 = kani::any();
        let identifier = match variant {
            0 => "i-0123ABcd",
            1 => "i-0123abcd",
            2 => "arn:aws:s3:::Bucket/Path/Object",
            _ => "resource-0001",
        };
        let result = identity_decision(
            Some(CanonicalService::Ec2),
            Some(identifier),
            false,
            4096,
        );
        assert_eq!(result.map(|parts| parts.resource_id), Ok(identifier));
        kani::cover!(variant == 0, "mixed-case EC2 identifier is reachable");
        kani::cover!(variant == 1, "lower-case EC2 identifier is reachable");
        kani::cover!(variant == 2, "S3 ARN with case-sensitive path is reachable");
    }

    #[kani::proof]
    fn case_sensitive_resource_spellings_remain_distinct_keys() {
        let upper = identity_decision(
            Some(CanonicalService::Ec2),
            Some("i-0123ABcd"),
            false,
            4096,
        );
        let lower = identity_decision(
            Some(CanonicalService::Ec2),
            Some("i-0123abcd"),
            false,
            4096,
        );
        assert_eq!(upper.map(|parts| parts.resource_id), Ok("i-0123ABcd"));
        assert_eq!(lower.map(|parts| parts.resource_id), Ok("i-0123abcd"));
        assert_ne!(upper.map(|parts| parts.resource_id), lower.map(|parts| parts.resource_id));
        kani::cover!(upper.is_ok() && lower.is_ok(), "case variants are both admitted");
    }

    #[kani::proof]
    fn exact_resource_limit_is_admitted_and_adjacent_over_limit_is_rejected() {
        let bytes: usize = kani::any();
        let accepted = identifier_admissible(true, false, bytes, 4096);
        assert_eq!(accepted, bytes <= 4096);
        kani::cover!(bytes == 4096, "exact resource limit is reachable");
        kani::cover!(bytes == 4097, "one above the configured resource limit is reachable");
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
