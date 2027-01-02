pub(crate) fn resource_type_matches_kind(resource_type: &str, inventory_kind: &str) -> bool {
    let Some((namespace, tail)) = inventory_kind.split_once("::") else {
        return false;
    };
    let Some((service, name)) = tail.split_once("::") else {
        return false;
    };
    if !namespace.eq_ignore_ascii_case("aws") || name.contains("::") {
        return false;
    }

    if let Some(present_resource_type) = resource_type
        .strip_prefix("AWS::")
        .or_else(|| resource_type.strip_prefix("aws::"))
    {
        return cfn_type_matches_kind(present_resource_type, service, name);
    }
    if let Some(present_resource_type) = resource_type.strip_prefix("aws:") {
        return pulumi_type_matches_kind(present_resource_type, service, name);
    }
    if let Some(present_resource_type) = resource_type.strip_prefix("aws_") {
        return terraform_type_matches_kind(present_resource_type, service, name);
    }
    false
}

fn cfn_type_matches_kind(resource_type: &str, service: &str, name: &str) -> bool {
    let Some((declared_service, declared_name)) = resource_type.split_once("::") else {
        return false;
    };
    !declared_name.contains("::")
        && ascii_service_matches(declared_service, service)
        && declared_name == name
}

fn pulumi_type_matches_kind(resource_type: &str, service: &str, name: &str) -> bool {
    let Some((declared_service, resource)) = resource_type.split_once('/') else {
        return false;
    };
    let Some((module, declared_name)) = resource.split_once(':') else {
        return false;
    };
    !declared_service.contains(':')
        && declared_service
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
        && module.split('/').all(|segment| {
            !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        && !declared_name.is_empty()
        && !declared_name.contains('/')
        && !declared_name.contains(':')
        && declared_service.eq_ignore_ascii_case(service)
        && declared_name == name
}

fn terraform_type_matches_kind(resource_type: &str, service: &str, name: &str) -> bool {
    match resource_type {
        "vpc" => return service.eq_ignore_ascii_case("ec2") && name == "VPC",
        "instance" => return service.eq_ignore_ascii_case("ec2") && name == "Instance",
        "db_instance" | "rds_db_instance" => {
            return service.eq_ignore_ascii_case("rds") && name == "DBInstance";
        }
        _ => {}
    }
    let Some((declared_service, declared_name)) = resource_type.split_once('_') else {
        return false;
    };
    declared_service
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric())
        && declared_service.eq_ignore_ascii_case(service)
        && terraform_name_matches(declared_name, name)
}

fn ascii_service_matches(declared: &str, observed: &str) -> bool {
    !declared.is_empty()
        && declared.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && declared.eq_ignore_ascii_case(observed)
}

fn terraform_name_matches(declared: &str, observed: &str) -> bool {
    if declared.is_empty() || declared.split('_').any(str::is_empty) {
        return false;
    }
    let mut inner_observed = observed.chars();
    for segment in declared.split('_') {
        if !segment_matches_observed(segment, &mut inner_observed) {
            return false;
        }
    }
    inner_observed.next().is_none()
}

fn segment_matches_observed(segment: &str, observed: &mut std::str::Chars<'_>) -> bool {
    for (index, character) in segment.chars().enumerate() {
        let expected = if index == 0 {
            character.to_ascii_uppercase()
        } else {
            character
        };
        let Some(actual) = observed.next() else {
            return false;
        };
        if actual != expected {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::resource_type_matches_kind;

    #[test]
    fn resource_types_map_to_inventory_kinds() {
        assert!(resource_type_matches_kind(
            "AWS::S3::Bucket",
            "aws::s3::Bucket"
        ));
        assert!(resource_type_matches_kind(
            "aws_s3_bucket",
            "aws::s3::Bucket"
        ));
        assert!(resource_type_matches_kind(
            "aws:s3/bucket:Bucket",
            "aws::s3::Bucket"
        ));
        assert!(!resource_type_matches_kind(
            "AWS::EC2::Bucket",
            "aws::s3::Bucket"
        ));
        assert!(!resource_type_matches_kind(
            "aws_s3_bucket",
            "aws::ec2::Instance"
        ));
        assert!(resource_type_matches_kind("aws_vpc", "aws::ec2::VPC"));
        assert!(resource_type_matches_kind(
            "aws_db_instance",
            "aws::rds::DBInstance"
        ));
        assert!(resource_type_matches_kind(
            "aws_rds_db_instance",
            "aws::rds::DBInstance"
        ));
        assert!(!resource_type_matches_kind("aws_vpc", "aws::ec2::Instance"));
        assert!(!resource_type_matches_kind(
            "aws_some_resource",
            "aws::service::Resource"
        ));
    }

    #[test]
    fn canonical_and_lowercase_kind_spellings_are_equivalent() {
        assert!(resource_type_matches_kind(
            "AWS::EC2::Instance",
            "AWS::EC2::Instance"
        ));
        assert!(resource_type_matches_kind(
            "AWS::EC2::Instance",
            "aws::ec2::Instance"
        ));
        assert!(resource_type_matches_kind(
            "aws:ec2/instance:Instance",
            "AWS::EC2::Instance"
        ));
        assert!(resource_type_matches_kind(
            "aws_instance",
            "AWS::EC2::Instance"
        ));
        assert!(resource_type_matches_kind("aws_vpc", "AWS::EC2::VPC"));
        assert!(!resource_type_matches_kind(
            "AWS::EC2::Instance",
            "AWS::EC2::VPC"
        ));
        assert!(!resource_type_matches_kind(
            "AWS::EC2::Instance",
            "AWS::ECS::Instance"
        ));
    }
}
