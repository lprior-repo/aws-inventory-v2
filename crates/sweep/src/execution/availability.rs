use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        LazyLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

use crossbeam_skiplist::{SkipMap, SkipSet};
use inventory_core::{
    catalog::runtime::{CallablePlan, EndpointClass, PlanScope, RequestRouting},
    inventory::{Region, ScopeKey},
};
use inventory_engine::inventory::WorkSpec;

#[cfg(test)]
mod feature_tests;

static SERVICE_REGIONS: LazyLock<BTreeMap<&'static str, BTreeSet<&'static str>>> =
    LazyLock::new(|| {
        parse_report(include_str!(
            "../../../../catalog/aws-service-regions.report"
        ))
        .unwrap_or_default()
    });

pub(super) const ENDPOINT_ABSENT_DETAIL: &str =
    "Skipped after an earlier lookup returned no address for this AWS service endpoint";

type AbsentByRegion = SkipMap<String, SkipSet<String>>;
type AbsentByService = SkipMap<String, AbsentByRegion>;

const MAX_KNOWN_ABSENT_ENDPOINTS: usize = 16_384;

#[derive(Default)]
pub(crate) struct KnownAbsentEndpoints {
    entries: AbsentByService,
    recorded: AtomicUsize,
    skipped_scopes: AtomicU64,
}

impl KnownAbsentEndpoints {
    pub(crate) fn contains(&self, scope: &ScopeKey, endpoint: &str) -> bool {
        self.entries
            .get(scope.service().as_str())
            .is_some_and(|regions| {
                regions
                    .value()
                    .get(scope.region().as_str())
                    .is_some_and(|endpoints| endpoints.value().contains(endpoint))
            })
    }

    pub(crate) fn insert(&self, scope: &ScopeKey, endpoint: &str) {
        if self.contains(scope, endpoint) || !self.reserve() {
            return;
        }
        let service = scope.service().as_str();
        let region = scope.region().as_str();
        self.entries
            .get_or_insert_with(service.to_owned(), AbsentByRegion::new)
            .value()
            .get_or_insert_with(region.to_owned(), SkipSet::new)
            .value()
            .get_or_insert(endpoint.to_owned());
    }

    fn reserve(&self) -> bool {
        self.recorded
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                (count < MAX_KNOWN_ABSENT_ENDPOINTS).then(|| count.saturating_add(1))
            })
            .is_ok()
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
        // Endpoint discovery (Timestream) starts with a call in the scope's
        // region too. Fixed-region and cross-region routes must stay eligible.
        || !matches!(
            plan.routing(),
            RequestRouting::Regional | RequestRouting::Discovered { .. }
        )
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
    matches!(scope.region(), Region::Regional(region) if {
        let service = scope.service().as_str();
        let inner_region = region.as_str();
        retired_service(service).is_some()
            || listed_region(inner_region)
                && (unavailable(service, inner_region)
                    || feature_unavailable(service, scope.operation().as_str(), inner_region))
    })
}

macro_rules! regions {
        ($service:ident, $operation:ident, $region:ident; $($feature:pat => $mode:ident [$($location:literal),+ $(,)?];)+) => {
            match ($service, $operation) {
                $($feature => regions!(@$mode $region, $($location)|+),)+
                _ => false,
            }
        };
        (@only $region:ident, $locations:pat) => { !matches!($region, $locations) };
        (@except $region:ident, $locations:pat) => { matches!($region, $locations) };
    }

fn feature_unavailable(service: &str, operation: &str, region: &str) -> bool {
    // EC2-Classic and Elastic Graphics have closed. Other EC2 inventory
    // operations, including ClassicLink settings, can still return results.
    if service == "ec2" && matches!(operation, "DescribeMovingAddresses" | "DescribeElasticGpus") {
        return true;
    }
    catalog_feature_unavailable(service, operation, region)
        || regional_feature_unavailable(service, operation, region)
        || model_feature_unavailable(service, operation, region)
        || integration_feature_unavailable(service, operation, region)
}

fn catalog_feature_unavailable(service: &str, operation: &str, region: &str) -> bool {
    regions! {service,operation,region;
            // Public SSM /aws/service/global-infrastructure/services/<name>/regions,
            // 2026-12-30. These service names differ from the catalog IDs or were
            // missing from the snapshot. Absence of a DNS response is not evidence.
            ("appfabric", "ListAppBundles") => only ["ap-northeast-1", "eu-west-1", "us-east-1"]; // aws-appfabric
            ("deadline", "ListFarms" | "ListLicenseEndpoints" | "ListMonitors") => only [ // deadline-cloud
                "ap-northeast-1", "ap-northeast-2", "ap-southeast-1", "ap-southeast-2", "eu-central-1",
                "eu-west-1", "eu-west-2", "us-east-1", "us-east-2", "us-west-2"
            ];
            ("lex-models-v2", "ListBots") => only [ // lexv2-models
                "af-south-1", "ap-northeast-1", "ap-northeast-2", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-west-1", "eu-west-2", "us-east-1", "us-gov-west-1", "us-west-2"
            ];
            ("location", "ListMaps" | "ListTrackers" | "ListPlaceIndexes" | "ListRouteCalculators"
                | "ListGeofenceCollections") => except [ // amazonlocationservice
                "ap-northeast-2", "ap-northeast-3", "eu-west-3", "us-west-1"
            ];
            ("opensearchmemory", "ListSpaces") => only [
                "ap-northeast-1", "eu-central-1", "us-east-1", "us-west-2"
            ];
            ("qconnect", "ListAssistants" | "ListKnowledgeBases") => only [ // wisdom
                "af-south-1", "ap-northeast-1", "ap-northeast-2", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-west-2", "us-east-1", "us-west-2"
            ];
            ("wellarchitected", _) => except ["ap-northeast-3"]; // wellarchitectedtool
            // AWS General Reference: the service endpoints, not the set of
            // locations where a fleet can host sessions or a workflow can run.
            ("gameliftstreams", "ListStreamGroups" | "ListApplications") => only [
                "ap-northeast-1", "eu-central-1", "us-east-2", "us-west-2"
            ];
            ("gamelift", "ListBuilds" | "ListAliases" | "ListLocations" | "ListContainerFleets"
                | "ListGameServerGroups" | "DescribeFleetAttributes" | "DescribeMatchmakingRuleSets"
                | "ListScripts") => except ["ap-northeast-3", "eu-north-1", "eu-west-3"];
            // The DocumentDB elastic-cluster availability table is narrower than
            // the list of regions for standard instance-based clusters.
            ("docdb-elastic", "ListClusters" | "ListPendingMaintenanceActions") => except [
                "ap-northeast-3", "eu-north-1", "us-west-1"
            ];
            ("omics", "ListSequenceStores" | "ListReferenceStores") => except [
                "ap-northeast-1", "ap-northeast-2", "us-east-2"
            ];
            ("healthlake", "ListFHIRDatastores" | "ListDataTransformationProfiles") => only [
                "ap-south-1", "ap-southeast-2", "ca-central-1", "eu-west-1", "eu-west-2",
                "us-east-1", "us-east-2", "us-west-2"
            ];
            ("codeguru-security", "ListScans") => only [
                "ap-northeast-1", "ap-southeast-1", "ap-southeast-2", "eu-central-1", "eu-north-1",
                "eu-west-1", "eu-west-2", "us-east-1", "us-east-2", "us-west-2"
            ];

    }
}

fn regional_feature_unavailable(service: &str, operation: &str, region: &str) -> bool {
    regions! {service,operation,region;
            // Multi-party approval and DevOps Agent regional support tables.
            ("mpa", "ListIdentitySources" | "ListApprovalTeams") => only ["us-east-1"];
            ("devops-agent", "ListAgentSpaces" | "ListServices" | "ListPrivateConnections")
                => except ["us-west-1", "ap-northeast-3"];
            ("sagemaker", "ListAIBenchmarkJobs" | "ListAIRecommendationJobs" | "ListAIWorkloadConfigs") => only [
                "ap-northeast-1", "ap-southeast-1", "eu-central-1", "eu-west-1", "us-east-1",
                "us-east-2", "us-west-2"
            ];
            ("sagemaker", "ListGlobalInferenceGateways") => only [
                "ap-northeast-1", "ap-south-1", "ap-southeast-1", "ap-southeast-2", "eu-central-1",
                "eu-north-1", "eu-west-1", "eu-west-2", "sa-east-1", "us-east-1", "us-east-2",
                "us-west-1", "us-west-2"
            ];
            ("sagemaker", "ListFlowDefinitions" | "ListHumanTaskUis") => only [
                "ap-northeast-1", "ap-northeast-2", "ap-south-1", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-west-1", "eu-west-2", "us-east-1", "us-east-2",
                "us-west-2"
            ];
            ("resiliencehubv2", _) => only [
                "ap-northeast-1", "ap-northeast-2", "ap-south-1", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-north-1", "eu-west-1", "eu-west-2", "eu-west-3",
                "sa-east-1", "us-east-1", "us-east-2", "us-west-2"
            ];
            ("workspaces", "ListAccountModels" | "ListAgenticConnectors"
                | "ListAgenticContexts" | "ListAgenticPersonaConfigurations")
            | ("appmonetization", _) => only [
                "us-east-2"
            ];
            ("workspaces-thin-client", _) => only [
                "ap-south-1", "ca-central-1", "eu-central-1", "eu-west-1", "eu-west-2", "us-east-1",
                "us-west-2"
            ];
            ("bedrock-data-automation", "ListDataAutomationLibraries") => only [
                "ap-south-1", "ap-southeast-2", "eu-central-1", "eu-west-1", "eu-west-2", "us-east-1",
                "us-west-2"
            ];
            ("omics", "ListAnnotationStores" | "ListVariantStores") => only [
                "ap-southeast-1", "eu-central-1", "eu-west-1", "eu-west-2", "il-central-1", "us-east-1",
                "us-west-2"
            ];
            ("continuum", "ListCollectors" | "ListEnvironments" | "ListIntegrations")
            | ("chime-sdk-voice", "ListVoiceProfileDomains") => only ["us-east-1", "us-west-2"];
            ("lambda", "ListCodeSigningConfigs")
            | ("macie2", "ListAllowLists" | "GetAllowList")
            | ("s3-control", "ListStorageLensConfigurations") => except ["ap-northeast-3"];

    }
}

fn model_feature_unavailable(service: &str, operation: &str, region: &str) -> bool {
    regions! {service,operation,region;
            ("bedrock", "ListImportedModels" | "ListModelImportJobs" | "GetImportedModel") => only [
                "eu-central-1", "us-east-1", "us-east-2", "us-west-2"
            ];
            ("bedrock", "ListAutomatedReasoningPolicies") => only [
                "ap-southeast-2", "eu-central-1", "eu-west-1", "eu-west-3", "us-east-1", "us-east-2",
                "us-west-2"
            ];
            ("bedrock", "ListAdvancedPromptOptimizationJobs") => only [
                "ap-northeast-1", "ap-northeast-2", "ap-south-1", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-central-2", "eu-west-1", "eu-west-2", "sa-east-1",
                "us-east-1", "us-east-2", "us-west-2"
            ];
            ("chime-sdk-media-pipelines", "ListMediaInsightsPipelineConfigurations") => only [
                "eu-central-1", "us-east-1", "us-west-2"
            ];
            ("connect", "ListTrafficDistributionGroups") => only [
                "ap-northeast-1", "eu-central-1", "eu-west-2", "us-east-1", "us-west-2"
            ];
            ("bedrock-agent", "ListFlows" | "ListPrompts") => only [
                "ap-northeast-1", "ap-northeast-2", "ap-northeast-3", "ap-south-1", "ap-south-2",
                "ap-southeast-1", "ap-southeast-2", "ca-central-1", "eu-central-1", "eu-central-2",
                "eu-north-1", "eu-south-1", "eu-south-2", "eu-west-1", "eu-west-2", "eu-west-3",
                "sa-east-1", "us-east-1", "us-east-2", "us-gov-east-1", "us-gov-west-1", "us-west-2"
            ];
            ("bedrock-agent", "ListRetrievalInstructions") => only [
                "ap-northeast-1", "ap-south-1", "ap-southeast-1", "ap-southeast-2", "eu-central-1",
                "eu-west-1", "eu-west-2", "sa-east-1", "us-east-1", "us-west-2"
            ];
            ("connectcampaignsv2", "ListCampaigns") => only [
                "af-south-1", "ap-northeast-1", "ap-northeast-2", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-west-2", "us-east-1", "us-gov-west-1", "us-west-2"
            ];
            ("transcribe", "ListMedicalScribeJobs") => only ["us-east-1"];
            ("inspector2", "ListCodeSecurityIntegrations" | "ListCodeSecurityScanConfigurations") => only [
                "ap-northeast-1", "ap-southeast-1", "ap-southeast-2", "eu-central-1", "eu-north-1",
                "eu-west-1", "eu-west-2", "us-east-1", "us-east-2", "us-west-2"
            ];

    }
}

fn integration_feature_unavailable(service: &str, operation: &str, region: &str) -> bool {
    regions! {service,operation,region;
            ("bedrock-agentcore-control", "ListHarnesses")
            | ("bedrock-agentcore-control", "ListMemories") => only [
                "ap-northeast-1", "ap-northeast-2", "ap-south-1", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-north-1", "eu-west-1", "eu-west-2", "eu-west-3",
                "sa-east-1", "us-east-1", "us-east-2", "us-gov-west-1", "us-west-2"
            ];
            ("bedrock-agentcore-control", "ListPaymentManagers") => only [
                "eu-central-1", "eu-north-1", "eu-south-1", "eu-south-2", "eu-west-1", "eu-west-2",
                "eu-west-3", "ap-southeast-1", "ap-southeast-2", "us-east-1", "us-east-2", "us-west-2"
            ];
            ("agent-registry-control", "ListRegistries" | "ListPublishers" | "ListPublisherAssociations") => only [
                "ap-northeast-1", "ap-southeast-2", "ca-central-1", "eu-central-1", "eu-west-1",
                "eu-west-2", "us-east-1", "us-east-2", "us-gov-west-1", "us-west-2"
            ];
            ("bedrock-agentcore-control", "ListCapacityProviders") => only [
                "ap-northeast-1", "ap-northeast-2", "ap-south-1", "ap-southeast-1", "ap-southeast-2",
                "ca-central-1", "eu-central-1", "eu-north-1", "eu-west-1", "eu-west-2", "eu-west-3",
                "us-east-1", "us-east-2", "us-gov-west-1", "us-west-1", "us-west-2"
            ];
            ("bedrock-agentcore-control", _) => except ["ap-northeast-3"]; // SSM bedrock-agentcore
            ("elb-proxy", "ListProxies")
            | ("eventbridgev2", _) => only [
                "ap-east-1", "ap-northeast-1", "ap-south-1", "ap-southeast-1", "ap-southeast-2",
                "ap-southeast-5", "ap-southeast-7", "eu-central-1", "eu-north-1", "eu-south-2",
                "eu-west-1", "us-east-1", "us-east-2", "us-west-2"
            ];
            ("glue", "DescribeIntegrations") => only [
                "ap-east-1", "ap-northeast-1", "ap-northeast-2", "ap-south-1", "ap-southeast-1",
                "ap-southeast-2", "ca-central-1", "eu-central-1", "eu-north-1", "eu-west-1",
                "eu-west-2", "sa-east-1", "us-east-1", "us-east-2", "us-gov-east-1", "us-gov-west-1",
                "us-west-2"
            ];
            ("observabilityadmin", "ListDatasetIntegrations") => only [
                "ap-northeast-1", "ap-south-1", "ap-southeast-1", "ap-southeast-2", "ca-central-1",
                "eu-central-1", "eu-west-1", "eu-west-2", "sa-east-1", "us-east-1", "us-east-2",
                "us-west-2"
            ];
            ("supplychain", "ListInstances") => only [
                "ap-southeast-2", "eu-central-1", "eu-west-1", "us-east-1", "us-west-2"
            ];
            ("rekognition", "DescribeProjects" | "ListMediaAnalysisJobs") => only [
                "ap-northeast-1", "ap-northeast-2", "ap-south-1", "ap-southeast-1", "ap-southeast-2",
                "eu-central-1", "eu-west-1", "eu-west-2", "us-east-1", "us-east-2", "us-west-2"
            ];
            ("rekognition", "ListStreamProcessors") => except ["ca-central-1", "il-central-1"];
    }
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

pub(super) fn retired_service(service: &str) -> Option<&'static str> {
    match service {
        "iotthingsgraph" => Some("iotthingsgraph"),
        "lookoutequipment" => Some("lookoutequipment"),
        _ => None,
    }
}

fn listed_region(region: &str) -> bool {
    SERVICE_REGIONS
        .values()
        .any(|regions| regions.contains(region))
}

fn unavailable(service: &str, region: &str) -> bool {
    retired_service(service).is_some()
        || SERVICE_REGIONS
            .get(service)
            .is_some_and(|regions| !regions.contains(region))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_absences_remain_visible_only_for_matching_service_region_and_url()
    -> Result<(), Box<dyn std::error::Error>> {
        use inventory_core::inventory::{AccountId, OperationId, RegionId, ServiceId};
        use std::sync::Arc;

        let make_scope =
            |service: &str, region: &str| -> Result<ScopeKey, Box<dyn std::error::Error>> {
                Ok(ScopeKey::new(
                    AccountId::parse("123456789012")?,
                    Region::Regional(RegionId::parse(region)?),
                    ServiceId::parse(service)?,
                    OperationId::parse("ListThings")?,
                    None,
                )?)
            };
        let scope = make_scope("ec2", "us-east-1")?;
        let other_service = make_scope("s3", "us-east-1")?;
        let other_region = make_scope("ec2", "us-west-2")?;
        let absent = Arc::new(KnownAbsentEndpoints::default());
        if absent.contains(&scope, "https://unknown.example") || !absent.entries.is_empty() {
            return Err("a cold miss must leave the cache empty".into());
        }

        let writes = 32;
        let barrier = Arc::new(tokio::sync::Barrier::new(writes));
        let mut tasks = tokio::task::JoinSet::new();
        for ordinal in 0..writes {
            let absent_copy = Arc::clone(&absent);
            let barrier_copy = Arc::clone(&barrier);
            let scope_copy = scope.clone();
            tasks.spawn(async move {
                let endpoint = format!("https://endpoint-{ordinal}.example");
                barrier_copy.wait().await;
                let was_absent = absent_copy.contains(&scope_copy, &endpoint);
                absent_copy.insert(&scope_copy, &endpoint);
                let now_absent = absent_copy.contains(&scope_copy, &endpoint);
                (endpoint, was_absent, now_absent)
            });
        }
        while let Some(result) = tasks.join_next().await {
            let (endpoint, before, after) = result?;
            if before
                || !after
                || !absent.contains(&scope, &endpoint)
                || absent.contains(&other_service, &endpoint)
                || absent.contains(&other_region, &endpoint)
            {
                return Err(format!("incorrect absence for {endpoint}").into());
            }
        }
        Ok(())
    }

    #[test]
    fn a_full_absence_cache_keeps_its_entries_and_ignores_new_ones()
    -> Result<(), Box<dyn std::error::Error>> {
        use inventory_core::inventory::{AccountId, OperationId, RegionId, ServiceId};

        let scope = ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Regional(RegionId::parse("us-east-1")?),
            ServiceId::parse("ec2")?,
            OperationId::parse("ListThings")?,
            None,
        )?;
        let endpoint = |ordinal: usize| format!("https://endpoint-{ordinal}.example");
        let absent = KnownAbsentEndpoints::default();
        for ordinal in 0..MAX_KNOWN_ABSENT_ENDPOINTS {
            absent.insert(&scope, &endpoint(0));
            absent.insert(&scope, &endpoint(ordinal));
        }
        assert!(absent.contains(&scope, &endpoint(MAX_KNOWN_ABSENT_ENDPOINTS - 1)));
        absent.insert(&scope, &endpoint(MAX_KNOWN_ABSENT_ENDPOINTS));
        assert!(!absent.contains(&scope, &endpoint(MAX_KNOWN_ABSENT_ENDPOINTS)));
        assert!(absent.contains(&scope, &endpoint(0)));
        Ok(())
    }

    #[test]
    fn a_region_newer_than_the_snapshot_is_still_collected()
    -> Result<(), Box<dyn std::error::Error>> {
        use inventory_core::inventory::{AccountId, OperationId, RegionId, ServiceId};

        for (service, operation) in [
            ("ec2", "DescribeInstances"),
            ("sagemaker", "ListGlobalInferenceGateways"),
        ] {
            let scope = ScopeKey::new(
                AccountId::parse("123456789012")?,
                Region::Regional(RegionId::parse("ap-south-9")?),
                ServiceId::parse(service)?,
                OperationId::parse(operation)?,
                None,
            )?;
            assert!(!unavailable_pair(&scope), "{service}.{operation}");
        }
        Ok(())
    }

    #[test]
    fn published_region_gaps_exclude_only_mapped_services() {
        assert!(unavailable("forecast", "ap-northeast-3"));
        assert!(!unavailable("forecast", "us-west-2"));
        assert!(!unavailable("forecast", "eu-central-1"));
        assert!(unavailable("forecast", "eu-central-2"));
        assert!(!unavailable("unmapped-service", "us-east-1"));
    }

    #[test]
    fn sagemaker_inference_features_have_distinct_region_coverage()
    -> Result<(), Box<dyn std::error::Error>> {
        use inventory_core::inventory::{AccountId, OperationId, RegionId, ServiceId};
        let account = AccountId::parse("123456789012")?;
        let service = ServiceId::parse("sagemaker")?;
        for (region, operation, excluded) in [
            ("us-west-1", "ListAIBenchmarkJobs", true),
            ("us-west-1", "ListAIRecommendationJobs", true),
            ("us-west-1", "ListAIWorkloadConfigs", true),
            ("us-west-2", "ListAIBenchmarkJobs", false),
            ("eu-west-1", "ListAIRecommendationJobs", false),
            ("us-west-1", "ListGlobalInferenceGateways", false),
            ("ap-northeast-2", "ListGlobalInferenceGateways", true),
            ("ap-northeast-3", "ListGlobalInferenceGateways", true),
            ("ca-central-1", "ListGlobalInferenceGateways", true),
            ("eu-west-3", "ListGlobalInferenceGateways", true),
            ("eu-north-1", "ListFlowDefinitions", true),
            ("eu-west-3", "ListHumanTaskUis", true),
            ("sa-east-1", "ListFlowDefinitions", true),
            ("us-west-2", "ListHumanTaskUis", false),
            ("ap-northeast-2", "ListFlowDefinitions", false),
            ("us-west-1", "ListModels", false),
        ] {
            let scope = ScopeKey::new(
                account.clone(),
                Region::Regional(RegionId::parse(region)?),
                service.clone(),
                OperationId::parse(operation)?,
                None,
            )?;
            assert_eq!(unavailable_pair(&scope), excluded, "{region}:{operation}");
        }
        Ok(())
    }

    #[test]
    fn documented_feature_regions_gate_only_listed_operations() {
        for (service, operation, region, excluded) in [
            ("bedrock-agent", "ListPrompts", "us-west-1", true),
            ("bedrock-agent", "ListFlows", "us-west-2", false),
            (
                "bedrock-agent",
                "ListRetrievalInstructions",
                "us-gov-west-1",
                true,
            ),
            (
                "bedrock-agent",
                "ListRetrievalInstructions",
                "us-west-2",
                false,
            ),
            ("connectcampaignsv2", "ListCampaigns", "ap-south-1", true),
            ("connectcampaignsv2", "ListCampaigns", "af-south-1", false),
            ("transcribe", "ListMedicalScribeJobs", "us-west-2", true),
            ("transcribe", "ListMedicalScribeJobs", "us-east-1", false),
            (
                "inspector2",
                "ListCodeSecurityIntegrations",
                "us-west-1",
                true,
            ),
            (
                "inspector2",
                "ListCodeSecurityScanConfigurations",
                "eu-north-1",
                false,
            ),
            (
                "bedrock-agentcore-control",
                "ListPaymentManagers",
                "sa-east-1",
                true,
            ),
            (
                "bedrock-agentcore-control",
                "ListPaymentManagers",
                "eu-south-2",
                false,
            ),
            (
                "agent-registry-control",
                "ListRegistries",
                "ap-southeast-1",
                true,
            ),
            (
                "agent-registry-control",
                "ListRegistries",
                "us-gov-west-1",
                false,
            ),
            ("macie2", "ListAllowLists", "ap-northeast-3", true),
            ("macie2", "GetAllowList", "ap-northeast-3", true),
            ("macie2", "ListFindings", "ap-northeast-3", false),
            (
                "bedrock-agentcore-control",
                "ListHarnesses",
                "us-west-1",
                true,
            ),
            (
                "bedrock-agentcore-control",
                "ListHarnesses",
                "ap-south-1",
                false,
            ),
            ("appmonetization", "ListPlans", "us-east-2", false),
            ("appmonetization", "ListPlans", "us-west-2", true),
            ("resiliencehubv2", "ListDependencies", "us-west-1", true),
            ("resiliencehubv2", "ListPolicies", "us-west-2", false),
            (
                "resiliencehub",
                "ListResiliencyPolicies",
                "us-west-1",
                false,
            ),
            ("workspaces", "ListAccountModels", "us-east-1", true),
            ("workspaces", "ListAgenticConnectors", "us-east-2", false),
            ("workspaces", "ListAgenticContexts", "us-west-2", true),
            (
                "workspaces",
                "ListAgenticPersonaConfigurations",
                "eu-west-1",
                true,
            ),
            ("workspaces", "DescribeWorkspaces", "us-east-1", false),
            (
                "workspaces-thin-client",
                "ListDevices",
                "ap-northeast-1",
                true,
            ),
            (
                "workspaces-thin-client",
                "ListEnvironments",
                "eu-west-2",
                false,
            ),
            (
                "bedrock-data-automation",
                "ListDataAutomationLibraries",
                "ap-northeast-1",
                true,
            ),
            (
                "bedrock-data-automation",
                "ListDataAutomationLibraries",
                "ap-south-1",
                false,
            ),
            (
                "bedrock-data-automation",
                "ListDataAutomationProjects",
                "ap-northeast-1",
                false,
            ),
            ("omics", "ListAnnotationStores", "ap-northeast-2", true),
            ("omics", "ListVariantStores", "us-east-2", true),
            ("omics", "ListVariantStores", "il-central-1", false),
            ("omics", "ListWorkflows", "us-east-2", false),
            ("continuum", "ListCollectors", "eu-west-2", true),
            ("continuum", "ListCollectors", "eu-central-1", true),
            ("continuum", "ListCollectors", "eu-west-1", true),
            ("continuum", "ListCollectors", "us-east-1", false),
            ("continuum", "ListEnvironments", "eu-central-1", true),
            ("continuum", "ListEnvironments", "eu-west-1", true),
            ("continuum", "ListEnvironments", "us-west-2", false),
            ("continuum", "ListIntegrations", "eu-central-1", true),
            ("continuum", "ListIntegrations", "eu-west-1", true),
            ("continuum", "ListIntegrations", "us-east-1", false),
            ("lambda", "ListCodeSigningConfigs", "ap-northeast-3", true),
            ("lambda", "ListFunctions", "ap-northeast-3", false),
        ] {
            assert_eq!(
                feature_unavailable(service, operation, region),
                excluded,
                "{service}:{operation}:{region}"
            );
        }
    }

    #[test]
    fn region_selection_keeps_supported_bedrock_chime_and_connect_work()
    -> Result<(), Box<dyn std::error::Error>> {
        use inventory_core::inventory::{AccountId, OperationId, RegionId, ServiceId};
        let account = AccountId::parse("123456789012")?;
        for (service, operation, region, excluded) in [
            ("bedrock", "ListImportedModels", "eu-west-1", true),
            ("bedrock", "ListImportedModels", "us-east-2", false),
            ("bedrock", "ListModelImportJobs", "ap-northeast-1", true),
            ("bedrock", "ListModelImportJobs", "eu-central-1", false),
            ("bedrock", "GetImportedModel", "eu-west-1", true),
            (
                "bedrock",
                "ListAutomatedReasoningPolicies",
                "eu-west-2",
                true,
            ),
            (
                "bedrock",
                "ListAutomatedReasoningPolicies",
                "eu-west-3",
                false,
            ),
            (
                "bedrock",
                "ListAdvancedPromptOptimizationJobs",
                "ap-northeast-3",
                true,
            ),
            (
                "bedrock",
                "ListAdvancedPromptOptimizationJobs",
                "eu-west-3",
                true,
            ),
            (
                "bedrock",
                "ListAdvancedPromptOptimizationJobs",
                "ap-northeast-1",
                false,
            ),
            ("bedrock", "ListGuardrails", "eu-west-1", false),
            (
                "chime-sdk-media-pipelines",
                "ListMediaInsightsPipelineConfigurations",
                "ca-central-1",
                true,
            ),
            (
                "chime-sdk-media-pipelines",
                "ListMediaInsightsPipelineConfigurations",
                "eu-central-1",
                false,
            ),
            (
                "chime-sdk-media-pipelines",
                "ListMediaCapturePipelines",
                "ca-central-1",
                false,
            ),
            (
                "chime-sdk-voice",
                "ListVoiceProfileDomains",
                "eu-central-1",
                true,
            ),
            (
                "chime-sdk-voice",
                "ListVoiceProfileDomains",
                "us-west-2",
                false,
            ),
            (
                "chime-sdk-voice",
                "ListVoiceConnectors",
                "eu-central-1",
                false,
            ),
            (
                "connect",
                "ListTrafficDistributionGroups",
                "ap-southeast-2",
                true,
            ),
            (
                "connect",
                "ListTrafficDistributionGroups",
                "ap-northeast-3",
                true,
            ),
            (
                "connect",
                "ListTrafficDistributionGroups",
                "ap-northeast-1",
                false,
            ),
            ("connect", "ListInstances", "ap-southeast-2", false),
        ] {
            let scope = ScopeKey::new(
                account.clone(),
                Region::Regional(RegionId::parse(region)?),
                ServiceId::parse(service)?,
                OperationId::parse(operation)?,
                None,
            )?;
            assert_eq!(
                unavailable_pair(&scope),
                excluded,
                "{service}:{operation}:{region}"
            );
        }
        Ok(())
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
        assert!(unavailable("device-farm", "eu-west-1"));
        assert!(!unavailable("device-farm", "us-west-2"));
        assert!(unavailable("frauddetector", "ap-northeast-1"));
        assert!(!unavailable("frauddetector", "us-east-1"));
        assert!(unavailable("iot-wireless", "us-east-2"));
        assert!(!unavailable("iot-wireless", "us-west-2"));
        assert!(!unavailable("iot-wireless", "eu-central-1"));
        assert!(!unavailable("iot-wireless", "sa-east-1"));
        assert!(unavailable("device-farm", "me-central-1"));
        assert!(unavailable("frauddetector", "il-central-1"));
        assert!(unavailable("iot-wireless", "us-gov-west-1"));
        assert!(!unavailable("xray", "us-gov-west-1"));
    }
}
