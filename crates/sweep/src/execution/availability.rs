use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{
        LazyLock,
        atomic::{AtomicU64, Ordering},
    },
};

use tokio::sync::Mutex;

use inventory_core::{
    catalog::runtime::{CallablePlan, EndpointClass, PlanScope, RequestRouting},
    inventory::{Region, ScopeKey},
};
use inventory_engine::inventory::WorkSpec;

static SERVICE_REGIONS: LazyLock<BTreeMap<&'static str, BTreeSet<&'static str>>> =
    LazyLock::new(|| {
        parse_report(include_str!(
            "../../../../catalog/aws-service-regions.report"
        ))
        .unwrap_or_default()
    });

pub(super) const ENDPOINT_ABSENT_DETAIL: &str =
    "AWS service endpoint was proven absent earlier in this sweep";

#[derive(Default)]
pub(crate) struct KnownAbsentEndpoints {
    entries: Mutex<HashMap<String, HashMap<String, HashSet<String>>>>,
    skipped_scopes: AtomicU64,
}

impl KnownAbsentEndpoints {
    pub(crate) async fn contains(&self, scope: &ScopeKey, endpoint: &str) -> bool {
        self.entries
            .lock()
            .await
            .get(scope.service().as_str())
            .and_then(|regions| regions.get(scope.region().as_str()))
            .is_some_and(|endpoints| endpoints.contains(endpoint))
    }

    pub(crate) async fn insert(&self, scope: &ScopeKey, endpoint: &str) {
        let service = scope.service().as_str();
        let region = scope.region().as_str();
        let mut entries = self.entries.lock().await;
        if let Some(endpoints) = entries
            .get_mut(service)
            .and_then(|regions| regions.get_mut(region))
        {
            endpoints.insert(endpoint.to_owned());
            return;
        }
        entries
            .entry(service.to_owned())
            .or_default()
            .entry(region.to_owned())
            .or_default()
            .insert(endpoint.to_owned());
    }

    pub(crate) fn skipped_scope(&self) {
        self.skipped_scopes
            .update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                count.saturating_add(1)
            });
    }

    pub(crate) fn skipped_scopes(&self) -> u64 {
        self.skipped_scopes.load(Ordering::Relaxed)
    }
}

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

fn parse_report(report: &'static str) -> Option<BTreeMap<&'static str, BTreeSet<&'static str>>> {
    report
        .lines()
        .filter(|line| !line.starts_with('#'))
        .try_fold(
            BTreeMap::<&str, BTreeSet<&str>>::new(),
            |mut service_regions, line| {
                let mut fields = line.split('\t');
                let (Some(service), Some(ssm_name), Some(region)) =
                    (fields.next(), fields.next(), fields.next())
                else {
                    return None;
                };
                if fields.next().is_some()
                    || service.is_empty()
                    || ssm_name.is_empty()
                    || ssm_name == "-"
                    || region.is_empty()
                    || region == "-"
                {
                    return None;
                }
                service_regions.entry(service).or_default().insert(region);
                Some(service_regions)
            },
        )
}

fn unavailable(service: &str, region: &str) -> bool {
    SERVICE_REGIONS
        .get(service)
        .is_some_and(|regions| !regions.contains(region))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_region_gaps_exclude_only_mapped_services() {
        assert!(unavailable("forecast", "ap-northeast-3"));
        assert!(!unavailable("forecast", "us-west-2"));
        assert!(!unavailable("forecast", "eu-central-1"));
        assert!(unavailable("forecast", "eu-central-2"));
        assert!(!unavailable("unmapped-service", "us-east-1"));
    }

    #[test]
    fn valid_report_rows_create_mapped_region_data() {
        let report = "# title\nforecast\tforecast\tus-east-1\n";
        assert!(parse_report(report).is_some_and(|regions| regions.contains_key("forecast")));
    }

    #[test]
    fn malformed_report_is_rejected_conservatively() {
        let report = "# title\nforecast\tforecast\tus-east-1\nbroken-row\nunmapped\t-\t-\n";
        assert!(parse_report(report).is_none());
    }

    #[test]
    fn union_of_sources_gates_scope_service_keys() {
        // SSM devicefarm=[us-west-2]; docs and Botocore agree.
        assert!(unavailable("device-farm", "eu-west-1"));
        assert!(!unavailable("device-farm", "us-west-2"));
        // SSM frauddetector=[ap-southeast-1,ap-southeast-2,eu-west-1,us-east-1,us-east-2,us-west-2]
        assert!(unavailable("frauddetector", "ap-northeast-1"));
        assert!(!unavailable("frauddetector", "us-east-1"));
        // SSM iotwireless=[ap-northeast-1,ap-southeast-2,eu-central-1,eu-west-1,sa-east-1,us-east-1,us-west-2]
        assert!(unavailable("iot-wireless", "us-east-2"));
        assert!(!unavailable("iot-wireless", "us-west-2"));
        assert!(!unavailable("iot-wireless", "eu-central-1"));
        assert!(!unavailable("iot-wireless", "sa-east-1"));
        // The global report covers regions beyond the original commercial sweep.
        assert!(unavailable("device-farm", "me-central-1"));
        assert!(unavailable("frauddetector", "il-central-1"));
        assert!(unavailable("iot-wireless", "us-gov-west-1"));
        assert!(!unavailable("xray", "us-gov-west-1"));
    }
}
