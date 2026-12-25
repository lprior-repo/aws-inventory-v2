//! Checks visible to the report. An unavailable evidence source is not a negative observation.

use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::ResourceKey, record::Record};
use std::num::NonZeroU64;

mod ebs;
mod snapshots;

pub const SECTION: &str = "waste";

#[derive(Clone, Copy, Debug)]
pub struct Check {
    pub id: &'static str,
    pub kinds: &'static [&'static str],
    pub required_evidence: &'static str,
    pub runner: Runner,
}

#[derive(Clone, Copy, Debug)]
pub enum Runner {
    Unavailable(&'static str),
    Snapshot(for<'a> fn(&Context<'a>, &ResourceKey, &Record) -> Disposition),
}

type ScopeComplete<'a> = Box<dyn Fn(&ResourceKey, &str, &str) -> bool + 'a>;

pub struct Context<'a> {
    pub catalog: &'a RuntimeCatalog<'a>,
    pub records: &'a [(ResourceKey, Record)],
    pub observed_at_ms: i64,
    manual_snapshot: Option<snapshots::Fields<'a>>,
    ebs: Option<ebs::Inventory<'a>>,
    scope_complete: ScopeComplete<'a>,
}

impl<'a> Context<'a> {
    /// `scope_complete(resource, service, operation)` is whether the latest
    /// sweep of that root operation covered the resource's scope completely.
    pub fn new(
        catalog: &'a RuntimeCatalog<'a>,
        records: &'a [(ResourceKey, Record)],
        observed_at_ms: i64,
        scope_complete: impl Fn(&ResourceKey, &str, &str) -> bool + 'a,
    ) -> Self {
        Self {
            catalog,
            records,
            manual_snapshot: snapshots::Fields::new(catalog),
            ebs: ebs::Inventory::build(catalog, records, |resource, operation| {
                scope_complete(resource, "ec2", operation)
            }),
            observed_at_ms,
            scope_complete: Box::new(scope_complete),
        }
    }

    pub(crate) fn scope_complete(
        &self,
        resource: &ResourceKey,
        service: &str,
        operation: &str,
    ) -> bool {
        (self.scope_complete)(resource, service, operation)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        reason: &'static str,
        age_days: Option<i64>,
        savings: Option<SavingsClaim>,
    },
    NoFinding,
    NotAssessed(&'static str),
}

/// Only admissible after the evaluator has matched an exact billed quantity
/// and compatible quote. Use the canonical billing dimension, not the rule ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsClaim {
    pub dimension: &'static str,
    pub usd_micros: NonZeroU64,
    month: (u16, u8),
}

impl SavingsClaim {
    pub const fn for_billing_month(
        dimension: &'static str,
        period: crate::finance::cur_line::BillingPeriod<'_>,
        usd_micros: NonZeroU64,
    ) -> Self {
        Self {
            dimension,
            usd_micros,
            month: (period.year, period.month),
        }
    }

    pub const fn month(self) -> (u16, u8) {
        self.month
    }
}

macro_rules! check {
    ($id:literal, [$($kind:literal),+], $required:expr, $runner:expr) => {
        Check { id: $id, kinds: &[$($kind),+], required_evidence: $required, runner: $runner }
    };
    ($id:literal, [$($kind:literal),+], $available:literal; $missing:literal) => {
        check!($id, [$($kind),+], concat!($available, "; ", $missing), Runner::Unavailable($missing))
    };
}

#[rustfmt::skip]
pub const CHECKS: &[Check] = &[
    check!("backup.old_manual_db_snapshot", ["AWS::RDS::DBSnapshot"], "SnapshotType, SnapshotCreateTime, exact snapshot ARN and explicit inventory:waste-protection tag", Runner::Snapshot(snapshots::manual)),
    check!("backup.unreferenced_ebs_snapshot", ["AWS::EC2::Snapshot"], "StartTime, exact SnapshotId, complete owned snapshot/AMI/volume/lock inventory and explicit inventory:waste-protection tag", Runner::Snapshot(ebs::unreferenced)),
    check!("backup.unneeded_warm_tier", ["AWS::Backup::RecoveryPoint"], "recovery point storage tier"; "bound warm-tier billed quantity and offer, observation window and protection"),
    check!("backup.legal_hold_cleanup_excluded", ["AWS::Backup::RecoveryPoint"], "recovery point identity"; "legal-hold membership and cleanup eligibility for the recovery point"),
    check!("balancing.zero_requests_window", ["AWS::ElasticLoadBalancingV2::LoadBalancer", "AWS::ElasticLoadBalancing::LoadBalancer"], "load balancer identity and type"; "complete 30-day load balancer request metrics"),
    check!("balancing.zero_connections_window", ["AWS::ElasticLoadBalancingV2::LoadBalancer", "AWS::ElasticLoadBalancing::LoadBalancer"], "load balancer identity and type"; "complete 30-day load balancer new and active connection metrics"),
    check!("balancing.orphaned_classic_lb", ["AWS::ElasticLoadBalancing::LoadBalancer"], "classic load balancer identity and target configuration"; "complete target health and DNS/service reference closure over 30 days"),
    check!("balancing.nonprod_off_hours_lb", ["AWS::ElasticLoadBalancingV2::LoadBalancer", "AWS::ElasticLoadBalancing::LoadBalancer"], "load balancer identity and tags"; "owner-approved nonproduction schedule and complete 30-day runtime/billing evidence"),
    check!("cloudwatch.old_debug_retention", ["AWS::Logs::LogGroup"], "log group identity, debug environment tag, retained bytes and last-event window"; "debug environment classification, retention controls, and complete log-group activity window"),
    check!("cloudwatch.duplicate_ingestion", ["AWS::Logs::LogGroup"], "log group identity and destination linkage"; "primary destination, source linkage, and intentional replication evidence"),
    check!("containers.idle_eks_node_group", ["AWS::EKS::Nodegroup"], "node group identity, desired capacity and complete pod-placement evidence"; "complete 30-day non-system pod placement on desired nodes"),
    check!("containers.low_requested_cpu", ["AWS::Kubernetes::Pod"], "pod identity, positive CPU request and complete 30-day CPU telemetry"; "complete 30-day p95 CPU use and request evidence"),
    check!("containers.extended_support_premium", ["AWS::EKS::Cluster"], "cluster version, billed extended-support hours and exact regional quote"; "exact billed support hours and matching premium quote for the billing period"),
    check!("containers.idle_fargate_profile", ["AWS::EKS::FargateProfile"], "Fargate profile identity, complete workload/dependency scope and protection"; "matched workload age and complete dependency scope"),
    check!("containers.expired_preview_environment", ["AWS::CloudFormation::Stack"], "stack identity, expiry, ownership and reference closure"; "complete stack state, owner inventory, and reference closure"),
    check!("ec2.stale_launch_template_resources", ["AWS::EC2::LaunchTemplate"], "launch template identity, versions, deployment references and protection"; "complete ASG/instance reference closure and version age"),
    check!("ec2.underused_instance_storage", ["AWS::EC2::Instance"], "instance identity, complete guest telemetry windows and protection"; "complete contiguous 30-day guest storage telemetry"),
    check!("lambda.idle_provisioned_concurrency", ["AWS::Lambda::Function"], "function identity, provisioned concurrency, invocation window and matching quote"; "complete invocation window, required concurrency floor, and exact quote"),
    check!("lambda.excess_provisioned_concurrency", ["AWS::Lambda::Function"], "function identity, provisioned concurrency, peak demand and matching quote"; "complete peak concurrency, deployed identity, and exact quote"),
    check!("lambda.low_measured_memory", ["AWS::Lambda::Function"], "function identity, configured memory and complete 30-day p99 memory usage"; "complete 30-day Lambda memory samples"),
    check!("lambda.overallocated_ephemeral_storage", ["AWS::Lambda::Function"], "function identity, configured ephemeral storage and complete 30-day p99 usage"; "complete 30-day Lambda ephemeral-storage samples"),
    check!("s3.empty_inventory_destination", ["AWS::S3::Bucket"], "bucket inventory configuration, complete object listing and retention state"; "complete configuration history and 90-day destination inventory"),
    check!("s3.unconsumed_analytics_exports", ["AWS::S3::Bucket"], "export manifests, complete access logs, consumer inventory and retention"; "complete 90-day export, access and registered-consumer history"),
    check!("s3.early_deletion_fees", ["AWS::S3::Bucket"], "object lifecycle dates, storage class and exact CUR charge"; "complete lifecycle and billed-charge evidence within lookback"),
    check!("cloudwatch.dormant_dashboards", ["AWS::CloudWatch::Dashboard"], "dashboard identity"; "complete 90-day dashboard-view audit and owner exemption state"),
    check!("cloudwatch.unused_metric_streams", ["AWS::CloudWatch::MetricStream"], "metric stream state"; "metric stream delivery and complete destination consumer evidence"),
    check!("containers.unattached_persistent_volume", ["AWS::EC2::Volume"], "EC2 volume identity and attachments"; "Kubernetes ownership and duration of the unattached state, plus exact billed storage and quote"),
    check!("containers.empty_eks_cluster", ["AWS::EKS::Cluster"], "EKS cluster state"; "complete Kubernetes node/workload history and separately metered cluster-hours with a quote"),
    check!("dynamodb.idle_provisioned_table", ["AWS::DynamoDB::Table"], "table billing mode and provisioned capacity"; "complete 30-day consumed read and write capacity metrics"),
    check!("dynamodb.unused_secondary_index", ["AWS::DynamoDB::Table"], "secondary index definitions"; "complete index-level reads, writes and application references"),
    check!("dynamodb.excess_read_units", ["AWS::DynamoDB::Table"], "provisioned read capacity"; "complete 30-day consumed read capacity p95"),
    check!("dynamodb.excess_write_units", ["AWS::DynamoDB::Table"], "provisioned write capacity"; "complete 30-day consumed write capacity p95"),
    check!("dynamodb.stale_global_replica", ["AWS::DynamoDB::GlobalTable", "AWS::DynamoDB::Table"], "replica configuration"; "complete regional traffic and owner/DR policy"),
    check!("dynamodb.unconsumed_stream_retention", ["AWS::DynamoDB::Table"], "stream configuration"; "complete 30-day stream consumer history"),
    check!("ebs.gp2_to_gp3_delta", ["AWS::EC2::Volume"], "volume type, size and capacity"; "compatible gp3 performance scenario and matched baseline/alternative quotes"),
    check!("ebs.io1_to_io2_delta", ["AWS::EC2::Volume"], "volume type, size and IOPS"; "compatible io2 performance scenario and matched baseline/alternative quotes"),
    check!("ebs.stopped_instance_retention", ["AWS::EC2::Volume"], "volume identity, complete EC2 stopped-instance attachment mapping, billed GiB-month, and protection state"; "DescribeInstances/DescribeVolumes attachment mapping, stopped-state duration, CUR billed quantity, and retention/protection evidence"),
    check!("ebs.unclaimed_kubernetes_disk", ["AWS::EC2::Volume"], "volume identity, backing PV, complete Kubernetes PV/PVC/pod reference closure, billed GiB-month, and protection state"; "complete cluster and EC2 volume scope, PV/PVC/pod references for the 90-day window, CUR billed quantity, and retention/protection evidence"),
    check!("ec2.oversized_memory", ["AWS::EC2::Instance"], "instance configuration"; "complete 30-day guest memory p95 and compatible smaller-instance quote"),
    check!("ec2.legacy_generation_price_gap", ["AWS::EC2::Instance"], "instance identity/type, compatible performance evidence, measured billed hours, and exact same-region old/current generation quotes"; "complete EC2 inventory and compatibility evidence, measured billed hours, and matched regional offers"),
    check!("ec2.burstable_credit_premium", ["AWS::EC2::Instance"], "instance identity/type, complete 30-day CPU-credit balance and surplus-credit charges, and approved alternative quote"; "authoritative subject- and period-bound CPU-credit balance/charge ledger for a complete 30-day window and matched alternative pricing"),
    check!("ec2.underused_accelerator", ["AWS::EC2::Instance"], "instance configuration"; "complete 30-day accelerator utilization and compatibility evidence"),
    check!("ec2.off_hours_nonproduction_runtime", ["AWS::EC2::Instance"], "instance identity and tags"; "owner-approved stop schedule and complete 30-day runtime history"),
    check!("ec2.unmatched_reserved_instance", ["AWS::EC2::Instance"], "instance and reservation attributes"; "complete 30-day eligible instance-hour matching, not just CUR charges"),
    check!("ml.unattached_notebook_storage", ["AWS::SageMaker::NotebookInstance"], "notebook identity and storage"; "duration of unattached storage and exact billed GiB-month and quote"),
    check!("ml.expired_training_artifact", ["AWS::SageMaker::TrainingJobArtifact"], "artifact identity and retention policy"; "observed artifact age, active job/consumer evidence and exact billed byte-month and quote"),
    check!("ml.gpu_inference_headroom", ["AWS::EC2::Instance", "AWS::SageMaker::Endpoint"], "inference configuration"; "complete GPU utilization (peak and minimum) and matched instance/endpoint billing evidence"),
    check!("ml.idle_async_endpoint", ["AWS::SageMaker::Endpoint"], "async endpoint configuration"; "complete async invocation window, metered endpoint-hours and retention protection"),
    check!("ml.unused_inference_component", ["AWS::SageMaker::InferenceComponent"], "inference component configuration"; "complete endpoint assignments and 30-day invocation history"),
    check!("ml.overprovisioned_vector_capacity", ["AWS::OpenSearch::Index"], "provisioned vector capacity"; "complete 30-day vector usage in the matching capacity unit"),
    check!("network.unassociated_elastic_ip", ["AWS::EC2::EIP"], "address and association state"; "24-hour association coverage, protection and bound public IP pricing"),
    check!("network.nat_without_route_references", ["AWS::EC2::NatGateway"], "NAT and route tables"; "24-hour dependency/observation evidence, protection and bound NAT pricing"),
    check!("network.unreferenced_endpoint_service", ["AWS::EC2::VPCEndpoint"], "endpoint configuration"; "complete endpoint consumer references, protection and bound endpoint pricing"),
    check!("network.disabled_region_retained_address_charge", ["AWS::EC2::EIP"], "public address identity"; "declared account region policy and bound public address charge evidence"),
    check!("network.cross_zone_nat_bytes", ["AWS::EC2::NatGateway"], "NAT identity and topology"; "complete 30-day attributable flow logs, AZ mapping and approved same-AZ alternative"),
    check!("other.unused_mq_broker", ["AWS::AmazonMQ::Broker"], "broker configuration"; "complete 30-day broker connections/messages and dependency/owner evidence"),
    check!("other.idle_documentdb_cluster", ["AWS::DocDB::DBCluster"], "cluster configuration"; "complete 30-day cluster connections/operations and standby evidence"),
    check!("other.idle_memorydb_cluster", ["AWS::MemoryDB::Cluster"], "cluster configuration"; "complete 30-day MemoryDB command history and standby evidence"),
    check!("other.unused_route53_health_check", ["AWS::Route53::HealthCheck"], "health check and DNS configuration"; "complete DNS record, alarm and endpoint reference history, exclusion state and bound monthly cost"),
    check!("rds.unmatched_reserved_db", ["AWS::RDS::DBInstance", "AWS::RDS::DBCluster"], "DB and reservation attributes"; "complete 30-day eligible DB instance-hour matching, not just CUR charges"),
    check!("rds.stopped_retained_capacity", ["AWS::RDS::DBInstance", "AWS::RDS::DBCluster"], "DB lifecycle state and allocated storage"; "continuous stopped-state history and retention protection"),
    check!("rds.overprovisioned_proxy_capacity", ["AWS::RDS::DBProxy"], "RDS proxy configuration and target identity"; "complete 30-day proxy connection-demand samples and failover headroom policy"),
    check!("rds.idle_aurora_cluster", ["AWS::RDS::DBCluster"], "Aurora cluster and member identities"; "complete 30-day cluster queries/connections and standby-role evidence, with cluster/member cost deduplication"),
    check!("rds.extended_support_premium", ["AWS::RDS::DBInstance"], "RDS instance engine/version and observed support interval"; "support schedule, exact regional hourly offers and observed running hours"),
    check!("rds.previous_generation_price_delta", ["AWS::RDS::DBInstance"], "RDS instance class and observed generation"; "compatible equal-performance benchmark and exact previous/current regional offers"),
    check!("s3.abandoned_multipart_bytes", ["AWS::S3::Bucket"], "bucket identity"; "complete multipart uploads, part bytes, age and active ownership"),
    check!("s3.incomplete_multipart_policy_gap", ["AWS::S3::Bucket"], "bucket lifecycle rules"; "complete multipart upload listings and initiation times"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn unique(checks: &[Check]) -> bool {
        let mut ids = BTreeSet::new();
        checks.iter().all(|check| ids.insert(check.id))
    }

    #[test]
    fn rejects_duplicate_check_ids() {
        assert!(unique(CHECKS));
        let first = CHECKS.first().expect("registered check");
        assert!(!unique(&[
            *first,
            Check {
                kinds: &["different kind"],
                ..*first
            }
        ]));
    }

    fn check(id: &str) -> &'static Check {
        CHECKS
            .iter()
            .find(|check| check.id == id)
            .expect("registered check")
    }

    #[test]
    fn newly_published_ebs_and_ec2_checks_fail_closed() {
        let expected = [
            (
                "ebs.stopped_instance_retention",
                "AWS::EC2::Volume",
                "volume identity, complete EC2 stopped-instance attachment mapping, billed GiB-month, and protection state",
                "DescribeInstances/DescribeVolumes attachment mapping, stopped-state duration, CUR billed quantity, and retention/protection evidence",
            ),
            (
                "ebs.unclaimed_kubernetes_disk",
                "AWS::EC2::Volume",
                "volume identity, backing PV, complete Kubernetes PV/PVC/pod reference closure, billed GiB-month, and protection state",
                "complete cluster and EC2 volume scope, PV/PVC/pod references for the 90-day window, CUR billed quantity, and retention/protection evidence",
            ),
            (
                "ec2.legacy_generation_price_gap",
                "AWS::EC2::Instance",
                "instance identity/type, compatible performance evidence, measured billed hours, and exact same-region old/current generation quotes",
                "complete EC2 inventory and compatibility evidence, measured billed hours, and matched regional offers",
            ),
            (
                "ec2.burstable_credit_premium",
                "AWS::EC2::Instance",
                "instance identity/type, complete 30-day CPU-credit balance and surplus-credit charges, and approved alternative quote",
                "authoritative subject- and period-bound CPU-credit balance/charge ledger for a complete 30-day window and matched alternative pricing",
            ),
        ];
        for (id, kind, available, missing) in expected {
            let check = check(id);
            assert_eq!(check.kinds, &[kind]);
            assert_eq!(check.required_evidence, format!("{available}; {missing}"));
            assert!(matches!(check.runner, Runner::Unavailable(actual) if actual == missing));
        }
    }

    #[test]
    fn registered_resource_kinds_match_policy_eligibility() {
        assert_eq!(
            check("balancing.nonprod_off_hours_lb").kinds,
            &[
                "AWS::ElasticLoadBalancingV2::LoadBalancer",
                "AWS::ElasticLoadBalancing::LoadBalancer"
            ]
        );
        assert_eq!(
            check("balancing.orphaned_classic_lb").kinds,
            &["AWS::ElasticLoadBalancing::LoadBalancer"]
        );
        for id in [
            "rds.extended_support_premium",
            "rds.previous_generation_price_delta",
        ] {
            assert_eq!(check(id).kinds, &["AWS::RDS::DBInstance"]);
        }
        for id in [
            "lambda.low_measured_memory",
            "lambda.overallocated_ephemeral_storage",
        ] {
            assert_eq!(check(id).kinds, &["AWS::Lambda::Function"]);
        }
    }
}
