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
    matches!(scope.region(), Region::Regional(region) if {
        let service = scope.service().as_str();
        let region = region.as_str();
        unavailable(service, region)
            || feature_unavailable(service, scope.operation().as_str(), region)
    })
}

const AGENTCORE_INSTANCES: &[&str] = &[
    "ap-northeast-1",
    "ap-northeast-2",
    "ap-south-1",
    "ap-southeast-1",
    "ap-southeast-2",
    "ca-central-1",
    "eu-central-1",
    "eu-north-1",
    "eu-west-1",
    "eu-west-2",
    "eu-west-3",
    "us-east-1",
    "us-east-2",
    "us-gov-west-1",
    "us-west-1",
    "us-west-2",
];

const AGENTCORE_MEMORY: &[&str] = &[
    "ap-northeast-1",
    "ap-northeast-2",
    "ap-south-1",
    "ap-southeast-1",
    "ap-southeast-2",
    "ca-central-1",
    "eu-central-1",
    "eu-north-1",
    "eu-west-1",
    "eu-west-2",
    "eu-west-3",
    "sa-east-1",
    "us-east-1",
    "us-east-2",
    "us-gov-west-1",
    "us-west-2",
];

const ELB_ENVOY: &[&str] = &[
    "ap-east-1",
    "ap-northeast-1",
    "ap-south-1",
    "ap-southeast-1",
    "ap-southeast-2",
    "ap-southeast-5",
    "ap-southeast-7",
    "eu-central-1",
    "eu-north-1",
    "eu-south-2",
    "eu-west-1",
    "us-east-1",
    "us-east-2",
    "us-west-2",
];

const EVENTBRIDGE_CUSTOM_BUS: &[&str] = &[
    "ap-east-1",
    "ap-northeast-1",
    "ap-south-1",
    "ap-southeast-1",
    "ap-southeast-2",
    "ap-southeast-5",
    "ap-southeast-7",
    "eu-central-1",
    "eu-north-1",
    "eu-south-2",
    "eu-west-1",
    "us-east-1",
    "us-east-2",
    "us-west-2",
];

const GLUE_ZERO_ETL: &[&str] = &[
    "ap-east-1",
    "ap-northeast-1",
    "ap-northeast-2",
    "ap-south-1",
    "ap-southeast-1",
    "ap-southeast-2",
    "ca-central-1",
    "eu-central-1",
    "eu-north-1",
    "eu-west-1",
    "eu-west-2",
    "sa-east-1",
    "us-east-1",
    "us-east-2",
    "us-gov-east-1",
    "us-gov-west-1",
    "us-west-2",
];

const CLOUDWATCH_OMNI: &[&str] = &[
    "ap-northeast-1",
    "ap-south-1",
    "ap-southeast-1",
    "ap-southeast-2",
    "ca-central-1",
    "eu-central-1",
    "eu-west-1",
    "eu-west-2",
    "sa-east-1",
    "us-east-1",
    "us-east-2",
    "us-west-2",
];

const REKOGNITION_PROJECTS_AND_BULK_ANALYSIS: &[&str] = &[
    "ap-northeast-1",
    "ap-northeast-2",
    "ap-south-1",
    "ap-southeast-1",
    "ap-southeast-2",
    "eu-central-1",
    "eu-west-1",
    "eu-west-2",
    "us-east-1",
    "us-east-2",
    "us-west-2",
];

fn feature_unavailable(service: &str, operation: &str, region: &str) -> bool {
    let supported: &[&str] = match (service, operation) {
        (
            "sagemaker",
            "ListAIBenchmarkJobs" | "ListAIRecommendationJobs" | "ListAIWorkloadConfigs",
        ) => &[
            "ap-northeast-1",
            "ap-southeast-1",
            "eu-central-1",
            "eu-west-1",
            "us-east-1",
            "us-east-2",
            "us-west-2",
        ],
        ("sagemaker", "ListGlobalInferenceGateways") => &[
            "ap-northeast-1",
            "ap-south-1",
            "ap-southeast-1",
            "ap-southeast-2",
            "eu-central-1",
            "eu-north-1",
            "eu-west-1",
            "eu-west-2",
            "sa-east-1",
            "us-east-1",
            "us-east-2",
            "us-west-1",
            "us-west-2",
        ],
        ("sagemaker", "ListFlowDefinitions" | "ListHumanTaskUis") => &[
            "ap-northeast-1",
            "ap-northeast-2",
            "ap-south-1",
            "ap-southeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-west-1",
            "eu-west-2",
            "us-east-1",
            "us-east-2",
            "us-west-2",
        ],
        ("resiliencehubv2", _) => &[
            "ap-northeast-1",
            "ap-northeast-2",
            "ap-south-1",
            "ap-southeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-north-1",
            "eu-west-1",
            "eu-west-2",
            "eu-west-3",
            "sa-east-1",
            "us-east-1",
            "us-east-2",
            "us-west-2",
        ],
        (
            "workspaces",
            "ListAccountModels"
            | "ListAgenticConnectors"
            | "ListAgenticContexts"
            | "ListAgenticPersonaConfigurations",
        ) => &["us-east-2"],
        ("workspaces-thin-client", _) => &[
            "ap-south-1",
            "ca-central-1",
            "eu-central-1",
            "eu-west-1",
            "eu-west-2",
            "us-east-1",
            "us-west-2",
        ],
        ("bedrock-data-automation", "ListDataAutomationLibraries") => &[
            "ap-south-1",
            "ap-southeast-2",
            "eu-central-1",
            "eu-west-1",
            "eu-west-2",
            "us-east-1",
            "us-west-2",
        ],
        ("omics", "ListAnnotationStores" | "ListVariantStores") => &[
            "ap-southeast-1",
            "eu-central-1",
            "eu-west-1",
            "eu-west-2",
            "il-central-1",
            "us-east-1",
            "us-west-2",
        ],
        ("continuum", "ListCollectors" | "ListEnvironments" | "ListIntegrations") => {
            &["us-east-1", "us-west-2"]
        }
        ("lambda", "ListCodeSigningConfigs") => return region == "ap-northeast-3",
        ("bedrock", "ListImportedModels" | "ListModelImportJobs" | "GetImportedModel") => {
            &["eu-central-1", "us-east-1", "us-east-2", "us-west-2"]
        }
        ("bedrock", "ListAutomatedReasoningPolicies") => &[
            "ap-southeast-2",
            "eu-central-1",
            "eu-west-1",
            "eu-west-3",
            "us-east-1",
            "us-east-2",
            "us-west-2",
        ],
        ("bedrock", "ListAdvancedPromptOptimizationJobs") => &[
            "ap-northeast-1",
            "ap-northeast-2",
            "ap-south-1",
            "ap-southeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-central-2",
            "eu-west-1",
            "eu-west-2",
            "sa-east-1",
            "us-east-1",
            "us-east-2",
            "us-west-2",
        ],
        ("chime-sdk-media-pipelines", "ListMediaInsightsPipelineConfigurations") => {
            &["eu-central-1", "us-east-1", "us-west-2"]
        }
        ("chime-sdk-voice", "ListVoiceProfileDomains") => &["us-east-1", "us-west-2"],
        ("connect", "ListTrafficDistributionGroups") => &[
            "ap-northeast-1",
            "eu-central-1",
            "eu-west-2",
            "us-east-1",
            "us-west-2",
        ],
        ("bedrock-agent", "ListFlows" | "ListPrompts") => &[
            "ap-northeast-1",
            "ap-northeast-2",
            "ap-northeast-3",
            "ap-south-1",
            "ap-south-2",
            "ap-southeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-central-2",
            "eu-north-1",
            "eu-south-1",
            "eu-south-2",
            "eu-west-1",
            "eu-west-2",
            "eu-west-3",
            "sa-east-1",
            "us-east-1",
            "us-east-2",
            "us-gov-east-1",
            "us-gov-west-1",
            "us-west-2",
        ],
        ("bedrock-agent", "ListRetrievalInstructions") => &[
            "ap-northeast-1",
            "ap-south-1",
            "ap-southeast-1",
            "ap-southeast-2",
            "eu-central-1",
            "eu-west-1",
            "eu-west-2",
            "sa-east-1",
            "us-east-1",
            "us-west-2",
        ],
        ("connectcampaignsv2", "ListCampaigns") => &[
            "af-south-1",
            "ap-northeast-1",
            "ap-northeast-2",
            "ap-southeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-west-2",
            "us-east-1",
            "us-gov-west-1",
            "us-west-2",
        ],
        ("transcribe", "ListMedicalScribeJobs") => &["us-east-1"],
        ("inspector2", "ListCodeSecurityIntegrations" | "ListCodeSecurityScanConfigurations") => &[
            "ap-northeast-1",
            "ap-southeast-1",
            "ap-southeast-2",
            "eu-central-1",
            "eu-north-1",
            "eu-west-1",
            "eu-west-2",
            "us-east-1",
            "us-east-2",
            "us-west-2",
        ],
        ("macie2", "ListAllowLists" | "GetAllowList") => return region == "ap-northeast-3",
        ("bedrock-agentcore-control", "ListHarnesses") => &[
            "ap-northeast-1",
            "ap-northeast-2",
            "ap-south-1",
            "ap-southeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-north-1",
            "eu-west-1",
            "eu-west-2",
            "eu-west-3",
            "sa-east-1",
            "us-east-1",
            "us-east-2",
            "us-gov-west-1",
            "us-west-2",
        ],
        ("bedrock-agentcore-control", "ListPaymentManagers") => &[
            "eu-central-1",
            "eu-north-1",
            "eu-south-1",
            "eu-south-2",
            "eu-west-1",
            "eu-west-2",
            "eu-west-3",
            "ap-southeast-1",
            "ap-southeast-2",
            "us-east-1",
            "us-east-2",
            "us-west-2",
        ],
        (
            "agent-registry-control",
            "ListRegistries" | "ListPublishers" | "ListPublisherAssociations",
        ) => &[
            "ap-northeast-1",
            "ap-southeast-2",
            "ca-central-1",
            "eu-central-1",
            "eu-west-1",
            "eu-west-2",
            "us-east-1",
            "us-east-2",
            "us-gov-west-1",
            "us-west-2",
        ],
        ("bedrock-agentcore-control", "ListCapacityProviders") => AGENTCORE_INSTANCES,
        ("bedrock-agentcore-control", "ListMemories") => AGENTCORE_MEMORY,
        ("elb-proxy", "ListProxies") => ELB_ENVOY,
        ("eventbridgev2", _) => EVENTBRIDGE_CUSTOM_BUS,
        ("glue", "DescribeIntegrations") => GLUE_ZERO_ETL,
        ("observabilityadmin", "ListDatasetIntegrations") => CLOUDWATCH_OMNI,
        ("supplychain", "ListInstances") => &[
            "ap-southeast-2",
            "eu-central-1",
            "eu-west-1",
            "us-east-1",
            "us-west-2",
        ],
        ("rekognition", "DescribeProjects" | "ListMediaAnalysisJobs") => {
            REKOGNITION_PROJECTS_AND_BULK_ANALYSIS
        }
        ("rekognition", "ListStreamProcessors") => {
            return matches!(region, "ca-central-1" | "il-central-1");
        }
        ("s3-control", "ListStorageLensConfigurations") => return region == "ap-northeast-3",
        ("appmonetization", _) => &["us-east-2"],
        _ => return false,
    };
    !supported.contains(&region)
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
        "lookoutequipment" => Some("lookoutequipment"),
        _ => None,
    }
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
            let absent = Arc::clone(&absent);
            let barrier = Arc::clone(&barrier);
            let scope = scope.clone();
            tasks.spawn(async move {
                let endpoint = format!("https://endpoint-{ordinal}.example");
                barrier.wait().await;
                let was_absent = absent.contains(&scope, &endpoint);
                absent.insert(&scope, &endpoint);
                let now_absent = absent.contains(&scope, &endpoint);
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
