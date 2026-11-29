use inventory_core::{
    catalog::runtime::{CallablePlan, EndpointClass, PlanScope, RequestRouting},
    inventory::{Region, ScopeKey},
};
use inventory_engine::inventory::WorkSpec;

pub(super) fn mark(work: &mut WorkSpec, plan: &CallablePlan<'_>) {
    if excludes(plan, work.scope()) {
        work.mark_region_unavailable();
    }
}

pub(super) fn excludes(plan: &CallablePlan<'_>, scope: &ScopeKey) -> bool {
    if plan.scope() != PlanScope::Region
        || plan.endpoint_class() != EndpointClass::Regional
        || !matches!(plan.routing(), RequestRouting::Regional)
        || !unavailable_pair(scope)
    {
        return false;
    }
    plan.branches().is_empty()
        || plan.branches().iter().any(|branch| {
            Some(branch.discriminator.as_str()) == scope.branch()
                && branch.scope == PlanScope::Region
                && branch.request_region.is_none()
        })
}

pub(super) fn unavailable_pair(scope: &ScopeKey) -> bool {
    matches!(scope.region(), Region::Regional(region) if unavailable(scope.service().as_str(), region.as_str()))
}

// Explicit negatives, not a positive allowlist. A pair must be absent both from AWS
// Systems Manager public global-infrastructure service lists and from Botocore 1.44.3
// endpoint records for the same service, and from the reviewed AWS endpoint table.
// Snapshot: 2026-11-29, 17 commercial Regions. Other Regions/services and disagreements
// remain eligible. Never use DNS, authorization, or transient health as a negative.
fn unavailable(service: &str, region: &str) -> bool {
    match service {
        // https://docs.aws.amazon.com/general/latest/gr/braket.html
        "braket" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-west-1"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/chime-sdk.html
        "chime-sdk-identity" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/chime-sdk.html
        "chime-sdk-messaging" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/clouddirectory.html
        "clouddirectory" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "eu-north-1"
                | "eu-west-3"
                | "sa-east-1"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/comprehend.html
        "comprehend" => matches!(
            region,
            "ap-northeast-3" | "eu-north-1" | "eu-west-3" | "sa-east-1" | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/billing.html
        "cost-optimization-hub" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/datapipeline.html
        "datapipeline" => matches!(
            region,
            "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/devicefarm.html
        "devicefarm" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-1"
                | "us-east-2"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/ecr-public.html
        "ecr-public" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/forecast.html
        "forecast" => matches!(
            region,
            "ap-northeast-3"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/iotfleetwise.html
        "iotfleetwise" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/kendra.html
        "kendra" => matches!(
            region,
            "ap-northeast-2"
                | "ap-northeast-3"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-3"
                | "sa-east-1"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/lookoutequipment.html
        "lookoutequipment" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/machinelearning.html
        "machinelearning" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/managedblockchain.html
        "managedblockchain" => matches!(
            region,
            "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/aws-marketplace.html
        "marketplace-catalog" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/aws-marketplace.html
        "marketplace-entitlement" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/aws-marketplace.html
        "marketplacecommerceanalytics" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/migrationhubstrategy.html
        "migrationhubstrategy" => matches!(
            region,
            "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/billing.html
        "pricing" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/quicksight.html
        "quicksight" => matches!(region, "ap-northeast-3" | "us-west-1"),
        // https://docs.aws.amazon.com/general/latest/gr/r53.html
        "route53domains" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
                | "us-west-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/sdb.html
        "sdb" => matches!(
            region,
            "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "us-east-2"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/awssupport.html
        "support-app" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/timestream.html
        "timestream-query" => matches!(
            region,
            "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-southeast-1"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/timestream.html
        "timestream-write" => matches!(
            region,
            "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-southeast-1"
                | "ca-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-west-1"
        ),
        // https://docs.aws.amazon.com/general/latest/gr/workmail.html
        "workmail" => matches!(
            region,
            "ap-northeast-1"
                | "ap-northeast-2"
                | "ap-northeast-3"
                | "ap-south-1"
                | "ap-southeast-1"
                | "ap-southeast-2"
                | "ca-central-1"
                | "eu-central-1"
                | "eu-north-1"
                | "eu-west-2"
                | "eu-west-3"
                | "sa-east-1"
                | "us-east-2"
                | "us-west-1"
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_gaps_do_not_exclude_supported_or_unreviewed_pairs() {
        assert!(unavailable("forecast", "ap-northeast-3"));
        assert!(unavailable("quicksight", "us-west-1"));
        assert!(unavailable("comprehend", "eu-north-1"));
        assert!(!unavailable("forecast", "us-west-2"));
        assert!(!unavailable("quicksight", "eu-north-1"));
        assert!(!unavailable("forecast", "eu-central-2"));
        assert!(!unavailable("ec2", "ap-northeast-3"));
    }
}
