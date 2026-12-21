use super::core::{
    AwsSource, CheckId, EvidenceScope, Interval, Kind, Observation, Protection, Provenance, Signal,
    SignalUnit,
};
use crate::evidence::fact::{Finding, ObservationKey};
use inventory_core::inventory::ResourceKey;
use std::collections::HashSet;

pub const MAX_DEPLOYED_RECORDS: usize = 4096;

/// One deployed target group's complete registered-target count. `None` means
/// its health observation is missing, not an empty target group.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TargetGroupEvidence<'a> {
    pub arn: &'a str,
    pub load_balancer_arn: &'a str,
    pub registered_targets: Option<u32>,
}

/// One listener returned by the complete deployed listener enumeration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ListenerEvidence<'a> {
    pub arn: &'a str,
    pub load_balancer_arn: &'a str,
}

/// Source-complete deployed observations for one load balancer. Empty slices
/// are meaningful only when returned as `Some`, which distinguishes a complete
/// empty set from a collection that was never observed.
#[derive(Clone, Copy, Debug)]
pub struct DeployedBalancerEvidence<'a> {
    pub load_balancer_arn: &'a str,
    pub load_balancer_observed: bool,
    pub target_groups: Option<&'a [TargetGroupEvidence<'a>]>,
    pub target_health_complete: bool,
    pub listeners: Option<&'a [ListenerEvidence<'a>]>,
    pub listeners_complete: bool,
    pub target_groups_interval: Option<Interval>,
    pub target_health_interval: Option<Interval>,
    pub load_balancer_interval: Option<Interval>,
    pub listeners_interval: Option<Interval>,
    pub target_groups_provenance: Option<Provenance>,
    pub target_health_provenance: Option<Provenance>,
    pub load_balancer_provenance: Option<Provenance>,
    pub listeners_provenance: Option<Provenance>,
    pub protection: Protection,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ProducerError {
    #[error("finding does not identify the requested Balancing policy")]
    FindingMismatch,
    #[error("finding resource is not an Elastic Load Balancing v2 load balancer")]
    ResourceMismatch,
}

/// Convert a deployed load-balancer observation into the policy's production
/// evidence. Counts are derived from the returned target-group/listener records;
/// unavailable dependencies remain incomplete and cannot become a zero count.
pub fn observation_from_deployed_evidence(
    id: CheckId,
    finding: &Finding,
    resource: &ResourceKey,
    deployed: &DeployedBalancerEvidence<'_>,
) -> Result<Observation<ObservationKey>, ProducerError> {
    if finding.rule_id() != id.as_str().as_bytes()
        || finding.subject_key() != resource.id.as_str().as_bytes()
    {
        return Err(ProducerError::FindingMismatch);
    }
    if resource.kind.as_str() != "AWS::ElasticLoadBalancingV2::LoadBalancer"
        || !resource_matches_load_balancer_arn(resource, deployed.load_balancer_arn)
    {
        return Err(ProducerError::ResourceMismatch);
    }

    let (source, dependency_source, signal, scope, interval, provenance) = match id {
        CheckId::LoadBalancerNoTargets => {
            let source = deployed
                .target_groups
                .is_some()
                .then_some(AwsSource::DescribeTargetGroups);
            let dependency_source = deployed
                .target_health_complete
                .then_some(AwsSource::DescribeTargetHealth);
            let targets = if source.is_some()
                && dependency_source.is_some()
                && deployed
                    .target_groups
                    .is_some_and(|groups| groups.len() <= MAX_DEPLOYED_RECORDS)
            {
                deployed
                    .target_groups
                    .and_then(|groups| registered_target_count(groups, deployed.load_balancer_arn))
            } else {
                None
            };
            let scope = if source.is_none() {
                EvidenceScope::Unknown
            } else if dependency_source.is_none() || targets.is_none() {
                EvidenceScope::Partial
            } else {
                EvidenceScope::Complete
            };
            (
                source,
                dependency_source,
                targets.map(|count| Signal {
                    unit: SignalUnit::RegisteredTargets,
                    count,
                }),
                scope,
                paired_interval(deployed.target_groups_interval, deployed.target_health_interval),
                paired_provenance(
                    deployed.target_groups_provenance,
                    deployed.target_health_provenance,
                ),
            )
        }
        CheckId::LoadBalancerEmptyListeners => {
            let source = deployed
                .load_balancer_observed
                .then_some(AwsSource::DescribeLoadBalancers);
            let dependency_source = (deployed.listeners_complete && deployed.listeners.is_some())
                .then_some(AwsSource::DescribeListeners);
            let listeners = if source.is_some()
                && dependency_source.is_some()
                && deployed
                    .listeners
                    .is_some_and(|listeners| listeners.len() <= MAX_DEPLOYED_RECORDS)
            {
                deployed
                    .listeners
                    .and_then(|listeners| listener_count(listeners, deployed.load_balancer_arn))
            } else {
                None
            };
            let scope = if source.is_none() {
                EvidenceScope::Unknown
            } else if dependency_source.is_none() || listeners.is_none() {
                EvidenceScope::Partial
            } else {
                EvidenceScope::Complete
            };
            (
                source,
                dependency_source,
                listeners.map(|count| Signal {
                    unit: SignalUnit::Listeners,
                    count,
                }),
                scope,
                paired_interval(deployed.load_balancer_interval, deployed.listeners_interval),
                paired_provenance(
                    deployed.load_balancer_provenance,
                    deployed.listeners_provenance,
                ),
            )
        }
    };

    Ok(Observation {
        id,
        subject: finding.observation_key(),
        kind: Kind::Elbv2LoadBalancer,
        source,
        dependency_source,
        provenance,
        interval,
        scope,
        signal,
        protection: deployed.protection,
    })
}

fn resource_matches_load_balancer_arn(resource: &ResourceKey, arn: &str) -> bool {
    let mut fields = arn.splitn(6, ':');
    let (
        Some("arn"),
        Some(partition),
        Some("elasticloadbalancing"),
        Some(region),
        Some(account),
        Some(resource_path),
    ) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    )
    else {
        return false;
    };
    let mut path = resource_path.split('/');
    let (Some("loadbalancer"), Some(scheme), Some(name), Some(generation), None) =
        (path.next(), path.next(), path.next(), path.next(), path.next())
    else {
        return false;
    };
    !partition.is_empty()
        && !region.is_empty()
        && !account.is_empty()
        && matches!(scheme, "app" | "net" | "gwy")
        && fields.next().is_none()
        && !resource_path.contains(':')
        && !name.is_empty()
        && !generation.is_empty()
        && resource.account.as_str() == account
        && resource.region.as_str() == region
        && resource.id.as_str() == arn
}

fn same_aws_region_account(left: &str, right: &str) -> bool {
    let mut left = left.splitn(6, ':');
    let mut right = right.splitn(6, ':');
    matches!(
        (
            left.next(),
            left.next(),
            left.next(),
            left.next(),
            left.next(),
            left.next(),
            right.next(),
            right.next(),
            right.next(),
            right.next(),
            right.next(),
            right.next(),
        ),
        (
            Some("arn"),
            Some(left_partition),
            Some("elasticloadbalancing"),
            Some(left_region),
            Some(left_account),
            Some(left_resource),
            Some("arn"),
            Some(right_partition),
            Some("elasticloadbalancing"),
            Some(right_region),
            Some(right_account),
            Some(right_resource),
        ) if !left_partition.is_empty()
            && !right_partition.is_empty()
            && !left_region.is_empty()
            && !right_region.is_empty()
            && !left_account.is_empty()
            && !right_account.is_empty()
            && !left_resource.is_empty()
            && !right_resource.is_empty()
            && !left_resource.contains(':')
            && !right_resource.contains(':')
            && left_partition == right_partition
            && left_region == right_region
            && left_account == right_account
    )
}

fn listener_belongs_to_load_balancer(listener_arn: &str, load_balancer_arn: &str) -> bool {
    if !same_aws_region_account(listener_arn, load_balancer_arn) {
        return false;
    }
    let Some(listener_path) = listener_arn.splitn(6, ':').nth(5) else {
        return false;
    };
    let Some(load_balancer_path) = load_balancer_arn.splitn(6, ':').nth(5) else {
        return false;
    };
    let mut listener_parts = listener_path.split('/');
    let mut load_balancer_parts = load_balancer_path.split('/');
    matches!(
        (
            listener_parts.next(),
            listener_parts.next(),
            listener_parts.next(),
            listener_parts.next(),
            listener_parts.next(),
            listener_parts.next(),
            load_balancer_parts.next(),
            load_balancer_parts.next(),
            load_balancer_parts.next(),
            load_balancer_parts.next(),
        ),
        (
            Some("listener"),
            Some(listener_scheme),
            Some(listener_name),
            Some(listener_generation),
            Some(listener_id),
            None,
            Some("loadbalancer"),
            Some(load_balancer_scheme),
            Some(load_balancer_name),
            Some(load_balancer_generation),
        ) if !listener_name.is_empty()
            && !listener_generation.is_empty()
            && !listener_id.is_empty()
            && !load_balancer_name.is_empty()
            && !load_balancer_generation.is_empty()
            && listener_scheme == load_balancer_scheme
            && listener_name == load_balancer_name
            && listener_generation == load_balancer_generation
            && load_balancer_parts.next().is_none()
    )
}

fn is_target_group_arn(arn: &str, load_balancer_arn: &str) -> bool {
    same_aws_region_account(arn, load_balancer_arn)
        && arn.splitn(6, ':').nth(5).is_some_and(|path| {
            if path.contains(':') {
                return false;
            }
            let mut parts = path.split('/');
            matches!(
                (parts.next(), parts.next(), parts.next(), parts.next()),
                (Some("targetgroup"), Some(name), Some(generation), None)
                    if !name.is_empty() && !generation.is_empty()
            )
        })
}

fn is_listener_arn(arn: &str, load_balancer_arn: &str) -> bool {
    listener_belongs_to_load_balancer(arn, load_balancer_arn)
        && arn.splitn(6, ':').nth(5).is_some_and(|path| {
            if path.contains(':') {
                return false;
            }
            let mut parts = path.split('/');
            matches!(
                (
                    parts.next(),
                    parts.next(),
                    parts.next(),
                    parts.next(),
                    parts.next(),
                    parts.next(),
                ),
                (
                    Some("listener"),
                    Some(scheme),
                    Some(name),
                    Some(generation),
                    Some(listener_id),
                    None,
                ) if matches!(scheme, "app" | "net" | "gwy")
                    && !name.is_empty()
                    && !generation.is_empty()
                    && !listener_id.is_empty()
            )
        })
}

fn paired_interval(left: Option<Interval>, right: Option<Interval>) -> Option<Interval> {
    match (left, right) {
        (Some(left), Some(right)) if left == right => Some(left),
        _ => None,
    }
}

fn paired_provenance(
    left: Option<Provenance>,
    right: Option<Provenance>,
) -> Option<Provenance> {
    match (left, right) {
        (Some(left), Some(right)) if left == right => Some(left),
        _ => None,
    }
}

fn registered_target_count(
    groups: &[TargetGroupEvidence<'_>],
    load_balancer_arn: &str,
) -> Option<i128> {
    let matching_count = groups
        .iter()
        .filter(|group| group.load_balancer_arn == load_balancer_arn)
        .count();
    let mut seen = HashSet::new();
    seen.try_reserve(matching_count).ok()?;
    let mut count = 0i128;
    for group in groups {
        if group.load_balancer_arn != load_balancer_arn {
            continue;
        }
        if group.arn.is_empty()
            || !is_target_group_arn(group.arn, load_balancer_arn)
            || !seen.insert(group.arn)
        {
            return None;
        }
        count = count.checked_add(i128::from(group.registered_targets?))?;
    }
    Some(count)
}

fn listener_count(listeners: &[ListenerEvidence<'_>], load_balancer_arn: &str) -> Option<i128> {
    let matching_count = listeners
        .iter()
        .filter(|listener| listener.load_balancer_arn == load_balancer_arn)
        .count();
    let mut seen = HashSet::new();
    seen.try_reserve(matching_count).ok()?;
    let mut count = 0usize;
    for listener in listeners {
        if listener.load_balancer_arn != load_balancer_arn {
            continue;
        }
        if listener.arn.is_empty()
            || !is_listener_arn(listener.arn, load_balancer_arn)
            || !seen.insert(listener.arn)
        {
            return None;
        }
        count = count.checked_add(1)?;
    }
    i128::try_from(count).ok()
}
