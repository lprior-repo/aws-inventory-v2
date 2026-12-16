use inventory_core::catalog::runtime::CallablePlan;
use inventory_core::inventory::Region;

pub(crate) const BOOTSTRAP_ACCOUNT: &str = "bootstrap";

pub(crate) fn key(account: &str, region: &Region, group: &str) -> String {
    [account, region.as_str(), group].join("/")
}

/// Reviewed group labels are service-local. Identical labels such as `read`
/// must not share throttling feedback across unrelated AWS services.
pub(crate) fn quota_key(account: &str, region: &Region, service: &str, group: &str) -> String {
    if group == service {
        key(account, region, service)
    } else {
        [account, region.as_str(), service, group].join("/")
    }
}

pub(crate) fn plan_key(account: &str, region: &Region, plan: &CallablePlan<'_>) -> String {
    let service = plan.service_name();
    quota_key(account, region, service, cold_quota_group(plan))
}

pub fn cold_quota_group<'a>(plan: &'a CallablePlan<'_>) -> &'a str {
    admission_group(
        plan.service_name(),
        plan.operation_name(),
        plan.explicit_quota_group(),
    )
}

fn admission_group<'a>(service: &'a str, operation: &'a str, reviewed: Option<&'a str>) -> &'a str {
    match reviewed {
        Some(group) => group,
        // EC2 documents individual request buckets for each API, per account
        // and Region. Coupling unrelated EC2 reads to one service bucket hides
        // available capacity. Explicit catalog grouping still takes precedence.
        // https://docs.aws.amazon.com/ec2/latest/devguide/ec2-api-throttling.html
        None if matches!(service, "ec2" | "sfn") => operation,
        None if service == "lambda" && matches!(operation, "GetFunction" | "GetPolicy") => {
            operation
        }
        None => service,
    }
}

pub fn throttle_spacing(plan: &CallablePlan<'_>) -> Option<std::time::Duration> {
    let rate = match (plan.service_name(), plan.operation_name()) {
        ("lambda", "GetFunction") => 100,
        ("lambda", _) => 15,
        ("sfn", "ListStateMachineAliases" | "ListStateMachineVersions" | "ListTagsForResource") => {
            1
        }
        _ => return None,
    };
    Some(std::time::Duration::from_nanos(
        1_000_000_000_u64.div_ceil(rate),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::InventoryError;

    const ACCOUNT: &str = "123456789012";

    #[test]
    fn ec2_default_buckets_are_per_api_but_reviewed_groups_win() {
        let first = admission_group("ec2", "DescribeInstances", None);
        let second = admission_group("ec2", "DescribeVpcs", None);
        assert_ne!(
            quota_key(ACCOUNT, &Region::Global, "ec2", first),
            quota_key(ACCOUNT, &Region::Global, "ec2", second)
        );
        assert_eq!(
            admission_group("ec2", "DescribeInstances", Some("ec2")),
            "ec2"
        );
        assert_eq!(admission_group("ec2", "DescribeVpcs", Some("read")), "read");
    }

    #[test]
    fn other_service_defaults_keep_shared_service_buckets() {
        for service in ["rds", "s3", "iam", "route53", "ecs", "fleetfixture"] {
            assert_eq!(admission_group(service, "ListFirst", None), service);
            assert_eq!(admission_group(service, "ListSecond", None), service);
        }
    }

    #[test]
    fn custom_quota_groups_are_shared_only_inside_the_same_service() {
        assert_ne!(
            quota_key(ACCOUNT, &Region::Global, "ec2", "read"),
            quota_key(ACCOUNT, &Region::Global, "s3", "read")
        );
        assert_ne!(
            quota_key(ACCOUNT, &Region::Global, "ec2", "read"),
            quota_key(ACCOUNT, &Region::Global, "ec2", "tags")
        );
        assert_eq!(
            quota_key(ACCOUNT, &Region::Global, "ec2", "ec2"),
            key(ACCOUNT, &Region::Global, "ec2")
        );
    }

    #[test]
    fn given_a_regional_scope_when_keyed_then_the_region_name_is_the_middle_part()
    -> Result<(), InventoryError> {
        let region = Region::parse("us-east-1")?;
        assert_eq!(key(ACCOUNT, &region, "ec2"), "123456789012/us-east-1/ec2");
        Ok(())
    }

    #[test]
    fn given_an_account_wide_scope_when_keyed_then_the_middle_part_is_global() {
        assert_eq!(
            key(ACCOUNT, &Region::Global, "iam"),
            "123456789012/global/iam"
        );
    }

    #[test]
    fn given_two_regions_when_keyed_then_the_keys_differ() -> Result<(), InventoryError> {
        let east = Region::parse("us-east-1")?;
        let west = Region::parse("eu-west-1")?;
        assert_ne!(key(ACCOUNT, &east, "ec2"), key(ACCOUNT, &west, "ec2"));
        Ok(())
    }

    #[test]
    fn given_two_accounts_when_keyed_then_the_keys_differ() -> Result<(), InventoryError> {
        let region = Region::parse("us-east-1")?;
        assert_ne!(
            key(ACCOUNT, &region, "ec2"),
            key("234567890123", &region, "ec2")
        );
        Ok(())
    }

    #[test]
    fn given_no_known_account_when_keyed_then_the_account_part_is_bootstrap()
    -> Result<(), InventoryError> {
        let region = Region::parse("us-east-1")?;
        assert_eq!(
            key(BOOTSTRAP_ACCOUNT, &region, "sts"),
            "bootstrap/us-east-1/sts"
        );
        Ok(())
    }

    #[test]
    fn given_the_longest_parts_when_keyed_then_the_key_fits_the_limiter_bound()
    -> Result<(), InventoryError> {
        let region = Region::parse("ap-southeast-11")?;
        let group = "g".repeat(63);
        let key = key(ACCOUNT, &region, &group);
        assert_eq!(key.len(), 92);
        assert!(key.len() <= 512);
        Ok(())
    }
}
