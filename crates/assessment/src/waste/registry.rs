use super::{wec207, wml04};
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::ResourceKey, record::Record};
use std::num::NonZeroU64;

mod ebs;
mod snapshots;

mod kinds {
    pub(super) const API_ONLY_EC2_IMAGE: &str = "AWS::ApiOnly::Ec2Image";
    pub(super) const API_ONLY_EC2_SNAPSHOT_LOCK: &str = "AWS::ApiOnly::Ec2SnapshotLock";
    pub(super) const BACKUP_RECOVERY_POINT: &str = "AWS::Backup::RecoveryPoint";
    pub(super) const CLOUDFORMATION_STACK: &str = "AWS::CloudFormation::Stack";
    pub(super) const DYNAMODB_TABLE: &str = "AWS::DynamoDB::Table";
    pub(super) const EC2_CAPACITY_RESERVATION: &str = "AWS::EC2::CapacityReservation";
    pub(super) const EC2_EIP: &str = "AWS::EC2::EIP";
    pub(super) const EC2_IMAGE: &str = "AWS::EC2::Image";
    pub(super) const EC2_NAT_GATEWAY: &str = "AWS::EC2::NatGateway";
    pub(super) const EC2_SNAPSHOT: &str = "AWS::EC2::Snapshot";
    pub(super) const EC2_VOLUME: &str = "AWS::EC2::Volume";
    pub(super) const EC2_VPC_ENDPOINT: &str = "AWS::EC2::VPCEndpoint";
    pub(super) const ECS_SERVICE: &str = "AWS::ECS::Service";
    pub(super) const EKS_CLUSTER: &str = "AWS::EKS::Cluster";
    pub(super) const LOAD_BALANCER_CLASSIC: &str = "AWS::ElasticLoadBalancing::LoadBalancer";
    pub(super) const LOAD_BALANCER_V2: &str = "AWS::ElasticLoadBalancingV2::LoadBalancer";
    pub(super) const LAMBDA_FUNCTION: &str = "AWS::Lambda::Function";
    pub(super) const LOGS_LOG_GROUP: &str = "AWS::Logs::LogGroup";
    pub(super) const RDS_DB_CLUSTER: &str = "AWS::RDS::DBCluster";
    pub(super) const RDS_DB_INSTANCE: &str = "AWS::RDS::DBInstance";
    pub(super) const RDS_DB_PROXY: &str = "AWS::RDS::DBProxy";
    pub(super) const RDS_DB_SNAPSHOT: &str = "AWS::RDS::DBSnapshot";
    pub(super) const S3_BUCKET: &str = "AWS::S3::Bucket";
    pub(super) const SAGEMAKER_ENDPOINT: &str = "AWS::SageMaker::Endpoint";
    pub(super) const SAGEMAKER_NOTEBOOK_INSTANCE: &str = "AWS::SageMaker::NotebookInstance";
    pub(super) const LOAD_BALANCERS: &[&str] = &[LOAD_BALANCER_V2, LOAD_BALANCER_CLASSIC];
    pub(super) const RDS_DB_INSTANCE_OR_CLUSTER: &[&str] = &[RDS_DB_INSTANCE, RDS_DB_CLUSTER];
}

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
    ($id:literal, $kinds:expr, $required:expr, $runner:expr) => {
        Check {
            id: $id,
            kinds: $kinds,
            required_evidence: $required,
            runner: $runner,
        }
    };
    ($id:literal, $kinds:expr, $available:literal; $missing:literal) => {
        check!(
            $id,
            $kinds,
            concat!($available, "; ", $missing),
            Runner::Unavailable($missing)
        )
    };
}

impl wec207::CheckId {
    const fn snapshot_check(self) -> Check {
        match self {
            Self::OffHoursNonprodRuntime => {
                check!("ec2.off_hours_nonproduction_runtime", &[super::EC2_INSTANCE], "instance identity and tags"; "owner-approved stop schedule and complete 30-day runtime history")
            }
            Self::UnmatchedReservedInstance => {
                check!("ec2.unmatched_reserved_instance", &[super::EC2_INSTANCE], "instance and reservation attributes"; "complete 30-day eligible instance-hour matching, not just CUR charges")
            }
        }
    }
}

impl wml04::CheckId {
    const fn snapshot_check(self) -> Check {
        match self {
            Self::GpuInferenceHeadroom => {
                check!("ml.gpu_inference_headroom", &[super::EC2_INSTANCE, kinds::SAGEMAKER_ENDPOINT], "inference configuration"; "complete GPU utilization (peak and minimum) and matched instance/endpoint billing evidence")
            }
            Self::IdleAsyncEndpoint => {
                check!("ml.idle_async_endpoint", &[kinds::SAGEMAKER_ENDPOINT], "async endpoint configuration"; "complete async invocation window, metered endpoint-hours and retention protection")
            }
        }
    }
}

#[rustfmt::skip]
pub const CHECKS: &[Check] = &[
    check!("backup.old_manual_db_snapshot", &[kinds::RDS_DB_SNAPSHOT], "SnapshotType, SnapshotCreateTime, exact snapshot ARN and explicit inventory:waste-protection tag", Runner::Snapshot(snapshots::manual)),
    check!("backup.unreferenced_ebs_snapshot", &[kinds::EC2_SNAPSHOT], "StartTime, exact SnapshotId, complete owned snapshot/AMI/volume/lock inventory and explicit inventory:waste-protection tag", Runner::Snapshot(ebs::unreferenced)),
    check!("backup.unneeded_warm_tier", &[kinds::BACKUP_RECOVERY_POINT], "recovery point storage tier"; "bound warm-tier billed quantity and offer, observation window and protection"),
    check!("backup.legal_hold_cleanup_excluded", &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity"; "legal-hold membership and cleanup eligibility for the recovery point"),
    check!("balancing.zero_requests_window", kinds::LOAD_BALANCERS, "load balancer identity and type"; "complete 30-day load balancer request metrics"),
    check!("balancing.zero_connections_window", kinds::LOAD_BALANCERS, "load balancer identity and type"; "complete 30-day load balancer new and active connection metrics"),
    check!("balancing.orphaned_classic_lb", &[kinds::LOAD_BALANCER_CLASSIC], "classic load balancer identity and target configuration"; "complete target health and DNS/service reference closure over 30 days"),
    check!("balancing.nonprod_off_hours_lb", kinds::LOAD_BALANCERS, "load balancer identity and tags"; "owner-approved nonproduction schedule and complete 30-day runtime/billing evidence"),
    check!("cloudwatch.old_debug_retention", &[kinds::LOGS_LOG_GROUP], "log group identity, debug environment tag, retained bytes and last-event window"; "debug environment classification, retention controls, and complete log-group activity window"),
    check!("cloudwatch.duplicate_ingestion", &[kinds::LOGS_LOG_GROUP], "log group identity and destination linkage"; "primary destination, source linkage, and intentional replication evidence"),
    check!("containers.idle_eks_node_group", &["AWS::EKS::Nodegroup"], "node group identity, desired capacity and complete pod-placement evidence"; "complete 30-day non-system pod placement on desired nodes"),
    check!("containers.low_requested_cpu", &["AWS::Kubernetes::Pod"], "pod identity, positive CPU request and complete 30-day CPU telemetry"; "complete 30-day p95 CPU use and request evidence"),
    check!("containers.extended_support_premium", &[kinds::EKS_CLUSTER], "cluster version, billed extended-support hours and exact regional quote"; "exact billed support hours and matching premium quote for the billing period"),
    check!("containers.idle_fargate_profile", &["AWS::EKS::FargateProfile"], "Fargate profile identity, complete workload/dependency scope and protection"; "matched workload age and complete dependency scope"),
    check!("containers.expired_preview_environment", &[kinds::CLOUDFORMATION_STACK], "stack identity, expiry, ownership and reference closure"; "complete stack state, owner inventory, and reference closure"),
    check!("ec2.stale_launch_template_resources", &["AWS::EC2::LaunchTemplate"], "launch template identity, versions, deployment references and protection"; "complete ASG/instance reference closure and version age"),
    check!("ec2.underused_instance_storage", &[super::EC2_INSTANCE], "instance identity, complete guest telemetry windows and protection"; "complete contiguous 30-day guest storage telemetry"),
    check!("lambda.idle_provisioned_concurrency", &[kinds::LAMBDA_FUNCTION], "function identity, provisioned concurrency, invocation window and matching quote"; "complete invocation window, required concurrency floor, and exact quote"),
    check!("lambda.excess_provisioned_concurrency", &[kinds::LAMBDA_FUNCTION], "function identity, provisioned concurrency, peak demand and matching quote"; "complete peak concurrency, deployed identity, and exact quote"),
    check!("lambda.low_measured_memory", &[kinds::LAMBDA_FUNCTION], "function identity, configured memory and complete 30-day p99 memory usage"; "complete 30-day Lambda memory samples"),
    check!("lambda.overallocated_ephemeral_storage", &[kinds::LAMBDA_FUNCTION], "function identity, configured ephemeral storage and complete 30-day p99 usage"; "complete 30-day Lambda ephemeral-storage samples"),
    check!("s3.empty_inventory_destination", &[kinds::S3_BUCKET], "bucket inventory configuration, complete object listing and retention state"; "complete configuration history and 90-day destination inventory"),
    check!("s3.unconsumed_analytics_exports", &[kinds::S3_BUCKET], "export manifests, complete access logs, consumer inventory and retention"; "complete 90-day export, access and registered-consumer history"),
    check!("s3.early_deletion_fees", &[kinds::S3_BUCKET], "object lifecycle dates, storage class and exact CUR charge"; "complete lifecycle and billed-charge evidence within lookback"),
    check!("cloudwatch.dormant_dashboards", &["AWS::CloudWatch::Dashboard"], "dashboard identity"; "complete 90-day dashboard-view audit and owner exemption state"),
    check!("cloudwatch.unused_metric_streams", &["AWS::CloudWatch::MetricStream"], "metric stream state"; "metric stream delivery and complete destination consumer evidence"),
    check!("containers.unattached_persistent_volume", &[kinds::EC2_VOLUME], "EC2 volume identity and attachments"; "Kubernetes ownership and duration of the unattached state, plus exact billed storage and quote"),
    check!("containers.empty_eks_cluster", &[kinds::EKS_CLUSTER], "EKS cluster state"; "complete Kubernetes node/workload history and separately metered cluster-hours with a quote"),
    check!("dynamodb.idle_provisioned_table", &[kinds::DYNAMODB_TABLE], "table billing mode and provisioned capacity"; "complete 30-day consumed read and write capacity metrics"),
    check!("dynamodb.unused_secondary_index", &[kinds::DYNAMODB_TABLE], "secondary index definitions"; "complete index-level reads, writes and application references"),
    check!("dynamodb.excess_read_units", &[kinds::DYNAMODB_TABLE], "provisioned read capacity"; "complete 30-day consumed read capacity p95"),
    check!("dynamodb.excess_write_units", &[kinds::DYNAMODB_TABLE], "provisioned write capacity"; "complete 30-day consumed write capacity p95"),
    check!("dynamodb.stale_global_replica", &["AWS::DynamoDB::GlobalTable", kinds::DYNAMODB_TABLE], "replica configuration"; "complete regional traffic and owner/DR policy"),
    check!("dynamodb.unconsumed_stream_retention", &[kinds::DYNAMODB_TABLE], "stream configuration"; "complete 30-day stream consumer history"),
    check!("ebs.gp2_to_gp3_delta", &[kinds::EC2_VOLUME], "volume type, size and capacity"; "compatible gp3 performance scenario and matched baseline/alternative quotes"),
    check!("ebs.io1_to_io2_delta", &[kinds::EC2_VOLUME], "volume type, size and IOPS"; "compatible io2 performance scenario and matched baseline/alternative quotes"),
    check!("ebs.stopped_instance_retention", &[kinds::EC2_VOLUME], "volume identity, complete EC2 stopped-instance attachment mapping, billed GiB-month, and protection state"; "DescribeInstances/DescribeVolumes attachment mapping, stopped-state duration, CUR billed quantity, and retention/protection evidence"),
    check!("ebs.unclaimed_kubernetes_disk", &[kinds::EC2_VOLUME], "volume identity, backing PV, complete Kubernetes PV/PVC/pod reference closure, billed GiB-month, and protection state"; "complete cluster and EC2 volume scope, PV/PVC/pod references for the 90-day window, CUR billed quantity, and retention/protection evidence"),
    check!("ec2.oversized_memory", &[super::EC2_INSTANCE], "instance configuration"; "complete 30-day guest memory p95 and compatible smaller-instance quote"),
    check!("ec2.legacy_generation_price_gap", &[super::EC2_INSTANCE], "instance identity/type, compatible performance evidence, measured billed hours, and exact same-region old/current generation quotes"; "complete EC2 inventory and compatibility evidence, measured billed hours, and matched regional offers"),
    check!("ec2.burstable_credit_premium", &[super::EC2_INSTANCE], "instance identity/type, complete 30-day CPU-credit balance and surplus-credit charges, and approved alternative quote"; "authoritative subject- and period-bound CPU-credit balance/charge ledger for a complete 30-day window and matched alternative pricing"),
    check!("ec2.underused_accelerator", &[super::EC2_INSTANCE], "instance configuration"; "complete 30-day accelerator utilization and compatibility evidence"),
    wec207::CheckId::OffHoursNonprodRuntime.snapshot_check(),
    wec207::CheckId::UnmatchedReservedInstance.snapshot_check(),
    check!("ml.unattached_notebook_storage", &[kinds::SAGEMAKER_NOTEBOOK_INSTANCE], "notebook identity and storage"; "duration of unattached storage and exact billed GiB-month and quote"),
    check!("ml.expired_training_artifact", &["AWS::SageMaker::TrainingJobArtifact"], "artifact identity and retention policy"; "observed artifact age, active job/consumer evidence and exact billed byte-month and quote"),
    wml04::CheckId::GpuInferenceHeadroom.snapshot_check(),
    wml04::CheckId::IdleAsyncEndpoint.snapshot_check(),
    check!("ml.unused_inference_component", &["AWS::SageMaker::InferenceComponent"], "inference component configuration"; "complete endpoint assignments and 30-day invocation history"),
    check!("ml.overprovisioned_vector_capacity", &["AWS::OpenSearch::Index"], "provisioned vector capacity"; "complete 30-day vector usage in the matching capacity unit"),
    check!("network.unassociated_elastic_ip", &[kinds::EC2_EIP], "address and association state"; "24-hour association coverage, protection and bound public IP pricing"),
    check!("network.nat_without_route_references", &[kinds::EC2_NAT_GATEWAY], "NAT and route tables"; "24-hour dependency/observation evidence, protection and bound NAT pricing"),
    check!("network.unreferenced_endpoint_service", &[kinds::EC2_VPC_ENDPOINT], "endpoint configuration"; "complete endpoint consumer references, protection and bound endpoint pricing"),
    check!("network.disabled_region_retained_address_charge", &[kinds::EC2_EIP], "public address identity"; "declared account region policy and bound public address charge evidence"),
    check!("network.cross_zone_nat_bytes", &[kinds::EC2_NAT_GATEWAY], "NAT identity and topology"; "complete 30-day attributable flow logs, AZ mapping and approved same-AZ alternative"),
    check!("other.unused_mq_broker", &["AWS::AmazonMQ::Broker"], "broker configuration"; "complete 30-day broker connections/messages and dependency/owner evidence"),
    check!("other.idle_documentdb_cluster", &["AWS::DocDB::DBCluster"], "cluster configuration"; "complete 30-day cluster connections/operations and standby evidence"),
    check!("other.idle_memorydb_cluster", &["AWS::MemoryDB::Cluster"], "cluster configuration"; "complete 30-day MemoryDB command history and standby evidence"),
    check!("other.unused_route53_health_check", &["AWS::Route53::HealthCheck"], "health check and DNS configuration"; "complete DNS record, alarm and endpoint reference history, exclusion state and bound monthly cost"),
    check!("rds.unmatched_reserved_db", kinds::RDS_DB_INSTANCE_OR_CLUSTER, "DB and reservation attributes"; "complete 30-day eligible DB instance-hour matching, not just CUR charges"),
    check!("rds.stopped_retained_capacity", kinds::RDS_DB_INSTANCE_OR_CLUSTER, "DB lifecycle state and allocated storage"; "continuous stopped-state history and retention protection"),
    check!("rds.overprovisioned_proxy_capacity", &[kinds::RDS_DB_PROXY], "RDS proxy configuration and target identity"; "complete 30-day proxy connection-demand samples and failover headroom policy"),
    check!("rds.idle_aurora_cluster", &[kinds::RDS_DB_CLUSTER], "Aurora cluster and member identities"; "complete 30-day cluster queries/connections and standby-role evidence, with cluster/member cost deduplication"),
    check!("rds.extended_support_premium", &[kinds::RDS_DB_INSTANCE], "RDS instance engine/version and observed support interval"; "support schedule, exact regional hourly offers and observed running hours"),
    check!("rds.previous_generation_price_delta", &[kinds::RDS_DB_INSTANCE], "RDS instance class and observed generation"; "compatible equal-performance benchmark and exact previous/current regional offers"),
    check!("s3.abandoned_multipart_bytes", &[kinds::S3_BUCKET], "bucket identity"; "complete multipart uploads, part bytes, age and active ownership"),
    check!("s3.incomplete_multipart_policy_gap", &[kinds::S3_BUCKET], "bucket lifecycle rules"; "complete multipart upload listings and initiation times"),
    check!("backup.duplicate_policy_schedules", &["AWS::Backup::BackupPlan"], "backup plan identity"; "schedule cadence, retention, vault and complete resource selections of every plan"),
    check!("backup.expired_ami_archive", &[kinds::EC2_IMAGE], "image identity and creation time"; "archive expiry and complete launch-template, instance and retention references"),
    check!("backup.expired_recovery_point", &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity"; "retention expiry, legal-hold and Vault Lock state"),
    check!("backup.orphaned_cluster_snapshot", &["AWS::RDS::DBClusterSnapshot"], "cluster snapshot identity"; "complete source-cluster and restore references, retention and bound snapshot charge"),
    check!("backup.redundant_cross_region_copy", &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity and region"; "source lineage of each copy, retention and disaster-recovery policy"),
    check!("backup.stale_ami_backing_chain", &[kinds::EC2_IMAGE], "image identity and backing snapshots"; "complete launch-template and instance references and exact billed snapshot bytes"),
    check!("backup.temporary_migration_backup", &[kinds::EC2_SNAPSHOT, kinds::EC2_IMAGE], "backup identity and tags"; "owner-declared migration completion marker, expiry and retention state"),
    check!("backup.vault_lock_cleanup_excluded", &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity"; "vault lock mode and retention for the recovery point"),
    check!("balancing.duplicate_overlapping_lb_footprint", kinds::LOAD_BALANCERS, "load balancer identity and configuration"; "complete listener and target sets, DNS ownership and availability role of each pair"),
    check!("balancing.empty_listener_set", kinds::LOAD_BALANCERS, "load balancer identity"; "complete listener and rule inventory with health-check and shared-listener state"),
    check!("balancing.lb_no_targets", &[kinds::LOAD_BALANCER_V2], "load balancer identity"; "complete target registration and health over 30 days and failover role"),
    check!("balancing.unattached_target_group", &["AWS::ElasticLoadBalancingV2::TargetGroup"], "target group identity"; "complete listener, rule and Auto Scaling group references"),
    check!("balancing.unreferenced_shared_listener", &["AWS::ElasticLoadBalancingV2::Listener"], "listener identity"; "complete rule, target and service references and health-check use"),
    check!("balancing.unused_capacity_reservation", &[kinds::LOAD_BALANCER_V2], "load balancer identity"; "reserved capacity units, exact billed hours and attached target count"),
    check!("cloudwatch.infinite_log_retention", &[kinds::LOGS_LOG_GROUP], "log group identity and retention setting"; "audit and mandated-retention classification and exact billed storage"),
    check!("cloudwatch.orphaned_paid_alarms", &["AWS::CloudWatch::Alarm"], "alarm identity"; "complete target-resource closure, indirect dependencies and notification requirement"),
    check!("cloudwatch.stale_billed_log_storage", &[kinds::LOGS_LOG_GROUP], "log group identity and stored bytes"; "complete 90-day incoming-byte metrics, required archive state and exact billed storage"),
    check!("cloudwatch.unused_custom_metrics", &["AWS::CloudWatch::Metric"], "metric identity"; "complete 90-day metric reads and alarm, dashboard and SLO references"),
    check!("containers.empty_ecs_capacity_provider", &["AWS::ECS::CapacityProvider"], "capacity provider identity"; "complete 30-day instance count, service references and standby schedule"),
    check!("containers.excess_desired_minimum", &[kinds::ECS_SERVICE], "service identity and desired count"; "complete 30-day task activity, schedule and deployment, failover and scaling floors"),
    check!("containers.low_requested_memory", &["AWS::ECS::TaskDefinition"], "task definition memory request"; "complete 30-day memory use p95 and out-of-memory history"),
    check!("containers.orphaned_fargate_tasks", &["AWS::ECS::Task"], "task identity and state"; "stopped duration, billed ephemeral storage and task-owned data use"),
    check!("containers.underutilized_ecs_cpu", &[kinds::ECS_SERVICE], "service identity and task definition"; "complete 30-day CPU use p95 against the reservation and latency headroom"),
    check!("containers.underutilized_ecs_memory", &[kinds::ECS_SERVICE], "service identity and task definition"; "complete 30-day memory use p95 against the reservation and out-of-memory headroom"),
    check!("containers.unreferenced_ecr_layer_bytes", &["AWS::ECR::Repository"], "repository identity"; "complete manifest, tag and layer listing with unique unreferenced bytes"),
    check!("containers.unscheduled_reserved_capacity", &[kinds::ECS_SERVICE], "service identity"; "reserved task units, complete 30-day scheduled task count and standby role"),
    check!("dynamodb.autoscaling_minimum_premium", &[kinds::DYNAMODB_TABLE], "provisioned read capacity"; "autoscaling minimum, complete 30-day consumed capacity p95 and required floor"),
    check!("dynamodb.provisioned_vs_on_demand", &[kinds::DYNAMODB_TABLE], "table billing mode and provisioned capacity"; "complete request trace and matched provisioned and on-demand quotes for the same period"),
    check!("ebs.detached_stale_provisioned_iops", &[kinds::EC2_VOLUME], "volume type, IOPS and attachment state"; "detached duration, restore or staging use and exact billed IOPS-month"),
    check!("ebs.excess_gp3_iops", &[kinds::EC2_VOLUME], "volume type and provisioned IOPS"; "complete daily 30-day IOPS series and required performance floor"),
    check!("ebs.excess_gp3_throughput", &[kinds::EC2_VOLUME], "volume type and provisioned throughput"; "complete daily 30-day throughput series and burst or latency headroom"),
    check!("ebs.legacy_magnetic_rate_gap", &[kinds::EC2_VOLUME], "volume type and size"; "compatible target type evidence and matched regional quotes"),
    check!("ebs.oversized_filesystem_guest", &[kinds::EC2_VOLUME], "volume size and attachments"; "complete 30-day guest filesystem use and filesystem floor"),
    check!("ebs.unattached_volume", &[kinds::EC2_VOLUME], "volume identity, size and attachment state"; "unattached duration, pending attachment and recovery use, and exact billed GiB-month"),
    check!("ebs.underused_io2_iops", &[kinds::EC2_VOLUME], "volume type and provisioned IOPS"; "complete daily 30-day IOPS series and latency objective"),
    check!("ebs.unmounted_provisioned_capacity", &[kinds::EC2_VOLUME], "volume identity and attachments"; "complete 30-day guest mount state and raw-device use"),
    check!("ec2.expiring_reserved_capacity", &[kinds::EC2_CAPACITY_RESERVATION], "reservation identity and end date"; "eligible workload forecast and renewal plan"),
    check!("ec2.idle_dedicated_host", &["AWS::EC2::Host"], "host identity"; "complete 30-day instance placement, billed host-hours and compliance or recovery role"),
    check!("ec2.low_peak_cpu_memory_headroom", &[super::EC2_INSTANCE], "instance configuration"; "complete 30-day CPU and guest memory p95 and a compatible target instance type"),
    check!("ec2.overprovisioned_asg_floor", &["AWS::AutoScaling::AutoScalingGroup"], "group minimum and desired capacity"; "complete 30-day demand, scheduled actions and failover floor"),
    check!("ec2.stopped_attached_charges", &[super::EC2_INSTANCE], "instance state and attached volumes"; "stopped duration, complete attachment inventory and exact billed attached resources"),
    check!("ec2.unscoped_savings_plan_coverage", &[super::EC2_INSTANCE], "instance identity and type"; "savings plan scope and complete 30-day covered and eligible instance-hours"),
    check!("ec2.unused_capacity_reservation", &[kinds::EC2_CAPACITY_RESERVATION], "reservation identity and instance count"; "complete 30-day reserved and consumed instance-hours and failover or schedule purpose"),
    check!("lambda.architecture_price_delta", &[kinds::LAMBDA_FUNCTION], "function architecture and memory"; "equal-workload duration on both architectures, compatibility and matched quotes"),
    check!("lambda.expired_test_aliases", &["AWS::Lambda::Alias"], "alias identity"; "complete 90-day alias invocations, event sources and test ownership"),
    check!("lambda.high_retry_spend", &[kinds::LAMBDA_FUNCTION], "function identity"; "complete retry, error and dead-letter metrics and billed duration for the same window"),
    check!("lambda.recursive_invocation_cost_signal", &[kinds::LAMBDA_FUNCTION], "function identity"; "correlated invocation traces with chain depth and intentional fan-out state"),
    check!("lambda.unreferenced_published_version", &["AWS::Lambda::Version"], "version identity"; "complete alias, event-source and API references"),
    check!("lambda.unused_function_hygiene", &[kinds::LAMBDA_FUNCTION], "function identity"; "complete 90-day invocations and trigger, alias and schedule references"),
    check!("ml.idle_sagemaker_endpoint", &[kinds::SAGEMAKER_ENDPOINT], "endpoint identity"; "complete 30-day invocations, billed endpoint-hours and failover or schedule role"),
    check!("ml.inactive_notebook", &[kinds::SAGEMAKER_NOTEBOOK_INSTANCE], "notebook identity and state"; "last activity, retention state and billed instance-hours or storage"),
    check!("ml.oversized_inference_minimum", &[kinds::SAGEMAKER_ENDPOINT], "endpoint identity and variants"; "complete 30-day concurrency p95, replica-hours and configured service floor"),
    check!("ml.unused_bedrock_provisioned_throughput", &["AWS::Bedrock::ProvisionedThroughput"], "provisioned throughput identity"; "complete 30-day model invocations, billed unit-hours and reserved purpose"),
    check!("network.empty_transit_gateway", &["AWS::EC2::TransitGateway"], "transit gateway identity"; "complete attachment and route inventory, 30-day bytes and shared or recovery role"),
    check!("network.endpoint_zero_traffic", &[kinds::EC2_VPC_ENDPOINT], "endpoint configuration"; "complete 30-day endpoint requests and bytes, private DNS use and billed endpoint-hours"),
    check!("network.nat_zero_traffic", &[kinds::EC2_NAT_GATEWAY], "NAT gateway identity and state"; "complete 30-day processed bytes and connections, routes and availability role"),
    check!("network.orphaned_interface_endpoint", &[kinds::EC2_VPC_ENDPOINT], "endpoint configuration"; "complete route, DNS and consumer references and billed endpoint-hours"),
    check!("network.unassociated_ipam_allocation_cost", &["AWS::EC2::IPAMPool"], "address pool identity"; "complete allocation-to-resource mapping, billed days and reserved or pending state"),
    check!("network.unattached_firewall_endpoint_charge", &["AWS::NetworkFirewall::Firewall"], "firewall identity"; "complete route-table references, billed endpoint-hours and inspection or failover role"),
    check!("network.unreferenced_resolver_endpoint", &["AWS::Route53Resolver::ResolverEndpoint"], "resolver endpoint identity"; "complete rule and VPC associations and billed endpoint-hours"),
    check!("network.unused_accelerator", &["AWS::GlobalAccelerator::Accelerator"], "accelerator identity"; "complete daily 30-day flow and byte series for every listener and endpoint group"),
    check!("network.unused_private_hosted_zone", &["AWS::Route53::HostedZone"], "hosted zone identity"; "complete VPC associations, 90-day query logs and shared or recovery role"),
    check!("network.vpn_sustained_idle", &["AWS::EC2::VPNConnection"], "VPN connection identity"; "complete 30-day tunnel state and bytes and failover role"),
    check!("other.empty_kinesis_stream", &["AWS::Kinesis::Stream"], "stream identity"; "complete 30-day records, bytes and consumer history"),
    check!("other.expired_sandbox_stack", &[kinds::CLOUDFORMATION_STACK], "stack identity and tags"; "owner-declared expiry, complete stack resources and retention or legal hold"),
    check!("other.idle_elasticache_cluster", &["AWS::ElastiCache::CacheCluster"], "cluster configuration"; "complete 30-day command history, cluster-hours and standby role"),
    check!("other.idle_opensearch_domain", &["AWS::OpenSearchService::Domain"], "domain configuration"; "complete 30-day request history, domain-hours and index retention"),
    check!("other.idle_redshift_cluster", &["AWS::Redshift::Cluster"], "cluster configuration"; "complete 30-day query and connection history, cluster-hours and recovery role"),
    check!("other.idle_workspace", &["AWS::WorkSpaces::Workspace"], "workspace identity"; "complete daily 30-day connection metrics, assignment and billed workspace-hours"),
    check!("other.stale_codepipeline", &["AWS::CodePipeline::Pipeline"], "pipeline identity"; "complete 90-day executions, source connections and release role"),
    check!("other.stale_fsx_capacity", &["AWS::FSx::FileSystem"], "file system identity and allocated capacity"; "complete 30-day used capacity, replicas and performance floor"),
    check!("other.unused_directory_service", &["AWS::DirectoryService::ADConnector", "AWS::DirectoryService::MicrosoftAD", "AWS::DirectoryService::SimpleAD"], "directory identity"; "complete dependent WorkSpaces, application and shared-identity inventory"),
    check!("other.unused_dms_instance", &["AWS::DMS::ReplicationInstance"], "replication instance identity"; "complete 30-day task and byte history, billed instance-hours and standby role"),
    check!("other.unused_efs_throughput", &["AWS::EFS::FileSystem"], "file system throughput mode"; "complete 30-day used throughput p95, mount consumers and required minimum"),
    check!("rds.excess_throughput", &[kinds::RDS_DB_INSTANCE], "DB instance storage configuration"; "complete 30-day throughput p95 and replication headroom"),
    check!("rds.expired_temporary_clone", &[kinds::RDS_DB_CLUSTER, kinds::RDS_DB_INSTANCE], "DB identity and tags"; "owner-declared clone expiry, lineage, child references and retention"),
    check!("rds.idle_reader", &[kinds::RDS_DB_INSTANCE], "DB instance identity"; "reader role, complete 30-day connections and failover purpose"),
    check!("rds.low_cpu_memory_headroom", &[kinds::RDS_DB_INSTANCE], "DB instance class"; "complete 30-day CPU and memory p95 and failover or read role"),
    check!("rds.oversized_serverless_minimum", &[kinds::RDS_DB_CLUSTER], "serverless capacity range"; "complete 30-day capacity series, billed ACU-hours and required floor"),
    check!("rds.provisioned_iops_headroom", &[kinds::RDS_DB_INSTANCE], "DB instance provisioned IOPS"; "complete 30-day IOPS p95 and required latency or IOPS floor"),
    check!("rds.underused_storage", &[kinds::RDS_DB_INSTANCE], "DB instance allocated storage"; "complete 30-day used storage, autoscaling minimum and backup retention"),
    check!("rds.unused_proxy", &[kinds::RDS_DB_PROXY], "RDS proxy identity"; "complete 30-day client and backend connections and target references"),
    check!("rds.zero_connection_instance", &[kinds::RDS_DB_INSTANCE], "DB instance identity and state"; "complete 30-day connections and read, standby or recovery role"),
    check!("s3.archive_retrieval_break_even", &[kinds::S3_BUCKET], "bucket identity"; "complete storage, retrieval and minimum-duration quantities with matched quotes"),
    check!("s3.cold_ia_objects", &[kinds::S3_BUCKET], "bucket identity"; "complete object inventory, access logs and matched storage and retrieval quotes"),
    check!("s3.cold_standard_objects", &[kinds::S3_BUCKET], "bucket identity"; "complete object inventory with access age and minimum-duration constraints"),
    check!("s3.duplicate_replica_tier_premium", &[kinds::S3_BUCKET], "bucket identity and replication rules"; "replica pair identity, unique bytes, account ownership and recovery policy"),
    check!("s3.expired_delete_markers", &[kinds::S3_BUCKET], "bucket identity and lifecycle rules"; "complete object-version and delete-marker listing"),
    check!("s3.small_object_transition_overhead", &[kinds::S3_BUCKET], "bucket lifecycle rules"; "complete object sizes and count, billed minimum size and matched storage quotes"),
    check!("s3.stale_noncurrent_versions", &[kinds::S3_BUCKET], "bucket identity and lifecycle rules"; "complete noncurrent version ages and bytes and object-lock or legal-hold state"),
    check!("s3.temporary_export_expiry", &[kinds::S3_BUCKET], "bucket identity"; "owner-declared prefix expiry, prefix bytes and complete access logs"),
    check!("s3.unbounded_version_accumulation", &[kinds::S3_BUCKET], "bucket identity and versioning"; "complete version counts for three consecutive calendar months"),
    check!("s3.unused_replication_destination", &[kinds::S3_BUCKET], "bucket identity and replication rules"; "complete 90-day destination access logs, consumers and disaster-recovery requirement"),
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

    #[test]
    fn registry_pins_all_160_checks() {
        const EXPECTED: &[(&str, &str, &str)] = &[
            (
                "backup.old_manual_db_snapshot",
                "AWS::RDS::DBSnapshot",
                "SnapshotType, SnapshotCreateTime, exact snapshot ARN and explicit inventory:waste-protection tag",
            ),
            (
                "backup.unreferenced_ebs_snapshot",
                "AWS::EC2::Snapshot",
                "StartTime, exact SnapshotId, complete owned snapshot/AMI/volume/lock inventory and explicit inventory:waste-protection tag",
            ),
            (
                "backup.unneeded_warm_tier",
                "AWS::Backup::RecoveryPoint",
                "recovery point storage tier; bound warm-tier billed quantity and offer, observation window and protection",
            ),
            (
                "backup.legal_hold_cleanup_excluded",
                "AWS::Backup::RecoveryPoint",
                "recovery point identity; legal-hold membership and cleanup eligibility for the recovery point",
            ),
            (
                "balancing.zero_requests_window",
                "AWS::ElasticLoadBalancingV2::LoadBalancer, AWS::ElasticLoadBalancing::LoadBalancer",
                "load balancer identity and type; complete 30-day load balancer request metrics",
            ),
            (
                "balancing.zero_connections_window",
                "AWS::ElasticLoadBalancingV2::LoadBalancer, AWS::ElasticLoadBalancing::LoadBalancer",
                "load balancer identity and type; complete 30-day load balancer new and active connection metrics",
            ),
            (
                "balancing.orphaned_classic_lb",
                "AWS::ElasticLoadBalancing::LoadBalancer",
                "classic load balancer identity and target configuration; complete target health and DNS/service reference closure over 30 days",
            ),
            (
                "balancing.nonprod_off_hours_lb",
                "AWS::ElasticLoadBalancingV2::LoadBalancer, AWS::ElasticLoadBalancing::LoadBalancer",
                "load balancer identity and tags; owner-approved nonproduction schedule and complete 30-day runtime/billing evidence",
            ),
            (
                "cloudwatch.old_debug_retention",
                "AWS::Logs::LogGroup",
                "log group identity, debug environment tag, retained bytes and last-event window; debug environment classification, retention controls, and complete log-group activity window",
            ),
            (
                "cloudwatch.duplicate_ingestion",
                "AWS::Logs::LogGroup",
                "log group identity and destination linkage; primary destination, source linkage, and intentional replication evidence",
            ),
            (
                "containers.idle_eks_node_group",
                "AWS::EKS::Nodegroup",
                "node group identity, desired capacity and complete pod-placement evidence; complete 30-day non-system pod placement on desired nodes",
            ),
            (
                "containers.low_requested_cpu",
                "AWS::Kubernetes::Pod",
                "pod identity, positive CPU request and complete 30-day CPU telemetry; complete 30-day p95 CPU use and request evidence",
            ),
            (
                "containers.extended_support_premium",
                "AWS::EKS::Cluster",
                "cluster version, billed extended-support hours and exact regional quote; exact billed support hours and matching premium quote for the billing period",
            ),
            (
                "containers.idle_fargate_profile",
                "AWS::EKS::FargateProfile",
                "Fargate profile identity, complete workload/dependency scope and protection; matched workload age and complete dependency scope",
            ),
            (
                "containers.expired_preview_environment",
                "AWS::CloudFormation::Stack",
                "stack identity, expiry, ownership and reference closure; complete stack state, owner inventory, and reference closure",
            ),
            (
                "ec2.stale_launch_template_resources",
                "AWS::EC2::LaunchTemplate",
                "launch template identity, versions, deployment references and protection; complete ASG/instance reference closure and version age",
            ),
            (
                "ec2.underused_instance_storage",
                "AWS::EC2::Instance",
                "instance identity, complete guest telemetry windows and protection; complete contiguous 30-day guest storage telemetry",
            ),
            (
                "lambda.idle_provisioned_concurrency",
                "AWS::Lambda::Function",
                "function identity, provisioned concurrency, invocation window and matching quote; complete invocation window, required concurrency floor, and exact quote",
            ),
            (
                "lambda.excess_provisioned_concurrency",
                "AWS::Lambda::Function",
                "function identity, provisioned concurrency, peak demand and matching quote; complete peak concurrency, deployed identity, and exact quote",
            ),
            (
                "lambda.low_measured_memory",
                "AWS::Lambda::Function",
                "function identity, configured memory and complete 30-day p99 memory usage; complete 30-day Lambda memory samples",
            ),
            (
                "lambda.overallocated_ephemeral_storage",
                "AWS::Lambda::Function",
                "function identity, configured ephemeral storage and complete 30-day p99 usage; complete 30-day Lambda ephemeral-storage samples",
            ),
            (
                "s3.empty_inventory_destination",
                "AWS::S3::Bucket",
                "bucket inventory configuration, complete object listing and retention state; complete configuration history and 90-day destination inventory",
            ),
            (
                "s3.unconsumed_analytics_exports",
                "AWS::S3::Bucket",
                "export manifests, complete access logs, consumer inventory and retention; complete 90-day export, access and registered-consumer history",
            ),
            (
                "s3.early_deletion_fees",
                "AWS::S3::Bucket",
                "object lifecycle dates, storage class and exact CUR charge; complete lifecycle and billed-charge evidence within lookback",
            ),
            (
                "cloudwatch.dormant_dashboards",
                "AWS::CloudWatch::Dashboard",
                "dashboard identity; complete 90-day dashboard-view audit and owner exemption state",
            ),
            (
                "cloudwatch.unused_metric_streams",
                "AWS::CloudWatch::MetricStream",
                "metric stream state; metric stream delivery and complete destination consumer evidence",
            ),
            (
                "containers.unattached_persistent_volume",
                "AWS::EC2::Volume",
                "EC2 volume identity and attachments; Kubernetes ownership and duration of the unattached state, plus exact billed storage and quote",
            ),
            (
                "containers.empty_eks_cluster",
                "AWS::EKS::Cluster",
                "EKS cluster state; complete Kubernetes node/workload history and separately metered cluster-hours with a quote",
            ),
            (
                "dynamodb.idle_provisioned_table",
                "AWS::DynamoDB::Table",
                "table billing mode and provisioned capacity; complete 30-day consumed read and write capacity metrics",
            ),
            (
                "dynamodb.unused_secondary_index",
                "AWS::DynamoDB::Table",
                "secondary index definitions; complete index-level reads, writes and application references",
            ),
            (
                "dynamodb.excess_read_units",
                "AWS::DynamoDB::Table",
                "provisioned read capacity; complete 30-day consumed read capacity p95",
            ),
            (
                "dynamodb.excess_write_units",
                "AWS::DynamoDB::Table",
                "provisioned write capacity; complete 30-day consumed write capacity p95",
            ),
            (
                "dynamodb.stale_global_replica",
                "AWS::DynamoDB::GlobalTable, AWS::DynamoDB::Table",
                "replica configuration; complete regional traffic and owner/DR policy",
            ),
            (
                "dynamodb.unconsumed_stream_retention",
                "AWS::DynamoDB::Table",
                "stream configuration; complete 30-day stream consumer history",
            ),
            (
                "ebs.gp2_to_gp3_delta",
                "AWS::EC2::Volume",
                "volume type, size and capacity; compatible gp3 performance scenario and matched baseline/alternative quotes",
            ),
            (
                "ebs.io1_to_io2_delta",
                "AWS::EC2::Volume",
                "volume type, size and IOPS; compatible io2 performance scenario and matched baseline/alternative quotes",
            ),
            (
                "ebs.stopped_instance_retention",
                "AWS::EC2::Volume",
                "volume identity, complete EC2 stopped-instance attachment mapping, billed GiB-month, and protection state; DescribeInstances/DescribeVolumes attachment mapping, stopped-state duration, CUR billed quantity, and retention/protection evidence",
            ),
            (
                "ebs.unclaimed_kubernetes_disk",
                "AWS::EC2::Volume",
                "volume identity, backing PV, complete Kubernetes PV/PVC/pod reference closure, billed GiB-month, and protection state; complete cluster and EC2 volume scope, PV/PVC/pod references for the 90-day window, CUR billed quantity, and retention/protection evidence",
            ),
            (
                "ec2.oversized_memory",
                "AWS::EC2::Instance",
                "instance configuration; complete 30-day guest memory p95 and compatible smaller-instance quote",
            ),
            (
                "ec2.legacy_generation_price_gap",
                "AWS::EC2::Instance",
                "instance identity/type, compatible performance evidence, measured billed hours, and exact same-region old/current generation quotes; complete EC2 inventory and compatibility evidence, measured billed hours, and matched regional offers",
            ),
            (
                "ec2.burstable_credit_premium",
                "AWS::EC2::Instance",
                "instance identity/type, complete 30-day CPU-credit balance and surplus-credit charges, and approved alternative quote; authoritative subject- and period-bound CPU-credit balance/charge ledger for a complete 30-day window and matched alternative pricing",
            ),
            (
                "ec2.underused_accelerator",
                "AWS::EC2::Instance",
                "instance configuration; complete 30-day accelerator utilization and compatibility evidence",
            ),
            (
                "ec2.off_hours_nonproduction_runtime",
                "AWS::EC2::Instance",
                "instance identity and tags; owner-approved stop schedule and complete 30-day runtime history",
            ),
            (
                "ec2.unmatched_reserved_instance",
                "AWS::EC2::Instance",
                "instance and reservation attributes; complete 30-day eligible instance-hour matching, not just CUR charges",
            ),
            (
                "ml.unattached_notebook_storage",
                "AWS::SageMaker::NotebookInstance",
                "notebook identity and storage; duration of unattached storage and exact billed GiB-month and quote",
            ),
            (
                "ml.expired_training_artifact",
                "AWS::SageMaker::TrainingJobArtifact",
                "artifact identity and retention policy; observed artifact age, active job/consumer evidence and exact billed byte-month and quote",
            ),
            (
                "ml.gpu_inference_headroom",
                "AWS::EC2::Instance, AWS::SageMaker::Endpoint",
                "inference configuration; complete GPU utilization (peak and minimum) and matched instance/endpoint billing evidence",
            ),
            (
                "ml.idle_async_endpoint",
                "AWS::SageMaker::Endpoint",
                "async endpoint configuration; complete async invocation window, metered endpoint-hours and retention protection",
            ),
            (
                "ml.unused_inference_component",
                "AWS::SageMaker::InferenceComponent",
                "inference component configuration; complete endpoint assignments and 30-day invocation history",
            ),
            (
                "ml.overprovisioned_vector_capacity",
                "AWS::OpenSearch::Index",
                "provisioned vector capacity; complete 30-day vector usage in the matching capacity unit",
            ),
            (
                "network.unassociated_elastic_ip",
                "AWS::EC2::EIP",
                "address and association state; 24-hour association coverage, protection and bound public IP pricing",
            ),
            (
                "network.nat_without_route_references",
                "AWS::EC2::NatGateway",
                "NAT and route tables; 24-hour dependency/observation evidence, protection and bound NAT pricing",
            ),
            (
                "network.unreferenced_endpoint_service",
                "AWS::EC2::VPCEndpoint",
                "endpoint configuration; complete endpoint consumer references, protection and bound endpoint pricing",
            ),
            (
                "network.disabled_region_retained_address_charge",
                "AWS::EC2::EIP",
                "public address identity; declared account region policy and bound public address charge evidence",
            ),
            (
                "network.cross_zone_nat_bytes",
                "AWS::EC2::NatGateway",
                "NAT identity and topology; complete 30-day attributable flow logs, AZ mapping and approved same-AZ alternative",
            ),
            (
                "other.unused_mq_broker",
                "AWS::AmazonMQ::Broker",
                "broker configuration; complete 30-day broker connections/messages and dependency/owner evidence",
            ),
            (
                "other.idle_documentdb_cluster",
                "AWS::DocDB::DBCluster",
                "cluster configuration; complete 30-day cluster connections/operations and standby evidence",
            ),
            (
                "other.idle_memorydb_cluster",
                "AWS::MemoryDB::Cluster",
                "cluster configuration; complete 30-day MemoryDB command history and standby evidence",
            ),
            (
                "other.unused_route53_health_check",
                "AWS::Route53::HealthCheck",
                "health check and DNS configuration; complete DNS record, alarm and endpoint reference history, exclusion state and bound monthly cost",
            ),
            (
                "rds.unmatched_reserved_db",
                "AWS::RDS::DBInstance, AWS::RDS::DBCluster",
                "DB and reservation attributes; complete 30-day eligible DB instance-hour matching, not just CUR charges",
            ),
            (
                "rds.stopped_retained_capacity",
                "AWS::RDS::DBInstance, AWS::RDS::DBCluster",
                "DB lifecycle state and allocated storage; continuous stopped-state history and retention protection",
            ),
            (
                "rds.overprovisioned_proxy_capacity",
                "AWS::RDS::DBProxy",
                "RDS proxy configuration and target identity; complete 30-day proxy connection-demand samples and failover headroom policy",
            ),
            (
                "rds.idle_aurora_cluster",
                "AWS::RDS::DBCluster",
                "Aurora cluster and member identities; complete 30-day cluster queries/connections and standby-role evidence, with cluster/member cost deduplication",
            ),
            (
                "rds.extended_support_premium",
                "AWS::RDS::DBInstance",
                "RDS instance engine/version and observed support interval; support schedule, exact regional hourly offers and observed running hours",
            ),
            (
                "rds.previous_generation_price_delta",
                "AWS::RDS::DBInstance",
                "RDS instance class and observed generation; compatible equal-performance benchmark and exact previous/current regional offers",
            ),
            (
                "s3.abandoned_multipart_bytes",
                "AWS::S3::Bucket",
                "bucket identity; complete multipart uploads, part bytes, age and active ownership",
            ),
            (
                "s3.incomplete_multipart_policy_gap",
                "AWS::S3::Bucket",
                "bucket lifecycle rules; complete multipart upload listings and initiation times",
            ),
            (
                "backup.duplicate_policy_schedules",
                "AWS::Backup::BackupPlan",
                "backup plan identity; schedule cadence, retention, vault and complete resource selections of every plan",
            ),
            (
                "backup.expired_ami_archive",
                "AWS::EC2::Image",
                "image identity and creation time; archive expiry and complete launch-template, instance and retention references",
            ),
            (
                "backup.expired_recovery_point",
                "AWS::Backup::RecoveryPoint",
                "recovery point identity; retention expiry, legal-hold and Vault Lock state",
            ),
            (
                "backup.orphaned_cluster_snapshot",
                "AWS::RDS::DBClusterSnapshot",
                "cluster snapshot identity; complete source-cluster and restore references, retention and bound snapshot charge",
            ),
            (
                "backup.redundant_cross_region_copy",
                "AWS::Backup::RecoveryPoint",
                "recovery point identity and region; source lineage of each copy, retention and disaster-recovery policy",
            ),
            (
                "backup.stale_ami_backing_chain",
                "AWS::EC2::Image",
                "image identity and backing snapshots; complete launch-template and instance references and exact billed snapshot bytes",
            ),
            (
                "backup.temporary_migration_backup",
                "AWS::EC2::Snapshot, AWS::EC2::Image",
                "backup identity and tags; owner-declared migration completion marker, expiry and retention state",
            ),
            (
                "backup.vault_lock_cleanup_excluded",
                "AWS::Backup::RecoveryPoint",
                "recovery point identity; vault lock mode and retention for the recovery point",
            ),
            (
                "balancing.duplicate_overlapping_lb_footprint",
                "AWS::ElasticLoadBalancingV2::LoadBalancer, AWS::ElasticLoadBalancing::LoadBalancer",
                "load balancer identity and configuration; complete listener and target sets, DNS ownership and availability role of each pair",
            ),
            (
                "balancing.empty_listener_set",
                "AWS::ElasticLoadBalancingV2::LoadBalancer, AWS::ElasticLoadBalancing::LoadBalancer",
                "load balancer identity; complete listener and rule inventory with health-check and shared-listener state",
            ),
            (
                "balancing.lb_no_targets",
                "AWS::ElasticLoadBalancingV2::LoadBalancer",
                "load balancer identity; complete target registration and health over 30 days and failover role",
            ),
            (
                "balancing.unattached_target_group",
                "AWS::ElasticLoadBalancingV2::TargetGroup",
                "target group identity; complete listener, rule and Auto Scaling group references",
            ),
            (
                "balancing.unreferenced_shared_listener",
                "AWS::ElasticLoadBalancingV2::Listener",
                "listener identity; complete rule, target and service references and health-check use",
            ),
            (
                "balancing.unused_capacity_reservation",
                "AWS::ElasticLoadBalancingV2::LoadBalancer",
                "load balancer identity; reserved capacity units, exact billed hours and attached target count",
            ),
            (
                "cloudwatch.infinite_log_retention",
                "AWS::Logs::LogGroup",
                "log group identity and retention setting; audit and mandated-retention classification and exact billed storage",
            ),
            (
                "cloudwatch.orphaned_paid_alarms",
                "AWS::CloudWatch::Alarm",
                "alarm identity; complete target-resource closure, indirect dependencies and notification requirement",
            ),
            (
                "cloudwatch.stale_billed_log_storage",
                "AWS::Logs::LogGroup",
                "log group identity and stored bytes; complete 90-day incoming-byte metrics, required archive state and exact billed storage",
            ),
            (
                "cloudwatch.unused_custom_metrics",
                "AWS::CloudWatch::Metric",
                "metric identity; complete 90-day metric reads and alarm, dashboard and SLO references",
            ),
            (
                "containers.empty_ecs_capacity_provider",
                "AWS::ECS::CapacityProvider",
                "capacity provider identity; complete 30-day instance count, service references and standby schedule",
            ),
            (
                "containers.excess_desired_minimum",
                "AWS::ECS::Service",
                "service identity and desired count; complete 30-day task activity, schedule and deployment, failover and scaling floors",
            ),
            (
                "containers.low_requested_memory",
                "AWS::ECS::TaskDefinition",
                "task definition memory request; complete 30-day memory use p95 and out-of-memory history",
            ),
            (
                "containers.orphaned_fargate_tasks",
                "AWS::ECS::Task",
                "task identity and state; stopped duration, billed ephemeral storage and task-owned data use",
            ),
            (
                "containers.underutilized_ecs_cpu",
                "AWS::ECS::Service",
                "service identity and task definition; complete 30-day CPU use p95 against the reservation and latency headroom",
            ),
            (
                "containers.underutilized_ecs_memory",
                "AWS::ECS::Service",
                "service identity and task definition; complete 30-day memory use p95 against the reservation and out-of-memory headroom",
            ),
            (
                "containers.unreferenced_ecr_layer_bytes",
                "AWS::ECR::Repository",
                "repository identity; complete manifest, tag and layer listing with unique unreferenced bytes",
            ),
            (
                "containers.unscheduled_reserved_capacity",
                "AWS::ECS::Service",
                "service identity; reserved task units, complete 30-day scheduled task count and standby role",
            ),
            (
                "dynamodb.autoscaling_minimum_premium",
                "AWS::DynamoDB::Table",
                "provisioned read capacity; autoscaling minimum, complete 30-day consumed capacity p95 and required floor",
            ),
            (
                "dynamodb.provisioned_vs_on_demand",
                "AWS::DynamoDB::Table",
                "table billing mode and provisioned capacity; complete request trace and matched provisioned and on-demand quotes for the same period",
            ),
            (
                "ebs.detached_stale_provisioned_iops",
                "AWS::EC2::Volume",
                "volume type, IOPS and attachment state; detached duration, restore or staging use and exact billed IOPS-month",
            ),
            (
                "ebs.excess_gp3_iops",
                "AWS::EC2::Volume",
                "volume type and provisioned IOPS; complete daily 30-day IOPS series and required performance floor",
            ),
            (
                "ebs.excess_gp3_throughput",
                "AWS::EC2::Volume",
                "volume type and provisioned throughput; complete daily 30-day throughput series and burst or latency headroom",
            ),
            (
                "ebs.legacy_magnetic_rate_gap",
                "AWS::EC2::Volume",
                "volume type and size; compatible target type evidence and matched regional quotes",
            ),
            (
                "ebs.oversized_filesystem_guest",
                "AWS::EC2::Volume",
                "volume size and attachments; complete 30-day guest filesystem use and filesystem floor",
            ),
            (
                "ebs.unattached_volume",
                "AWS::EC2::Volume",
                "volume identity, size and attachment state; unattached duration, pending attachment and recovery use, and exact billed GiB-month",
            ),
            (
                "ebs.underused_io2_iops",
                "AWS::EC2::Volume",
                "volume type and provisioned IOPS; complete daily 30-day IOPS series and latency objective",
            ),
            (
                "ebs.unmounted_provisioned_capacity",
                "AWS::EC2::Volume",
                "volume identity and attachments; complete 30-day guest mount state and raw-device use",
            ),
            (
                "ec2.expiring_reserved_capacity",
                "AWS::EC2::CapacityReservation",
                "reservation identity and end date; eligible workload forecast and renewal plan",
            ),
            (
                "ec2.idle_dedicated_host",
                "AWS::EC2::Host",
                "host identity; complete 30-day instance placement, billed host-hours and compliance or recovery role",
            ),
            (
                "ec2.low_peak_cpu_memory_headroom",
                "AWS::EC2::Instance",
                "instance configuration; complete 30-day CPU and guest memory p95 and a compatible target instance type",
            ),
            (
                "ec2.overprovisioned_asg_floor",
                "AWS::AutoScaling::AutoScalingGroup",
                "group minimum and desired capacity; complete 30-day demand, scheduled actions and failover floor",
            ),
            (
                "ec2.stopped_attached_charges",
                "AWS::EC2::Instance",
                "instance state and attached volumes; stopped duration, complete attachment inventory and exact billed attached resources",
            ),
            (
                "ec2.unscoped_savings_plan_coverage",
                "AWS::EC2::Instance",
                "instance identity and type; savings plan scope and complete 30-day covered and eligible instance-hours",
            ),
            (
                "ec2.unused_capacity_reservation",
                "AWS::EC2::CapacityReservation",
                "reservation identity and instance count; complete 30-day reserved and consumed instance-hours and failover or schedule purpose",
            ),
            (
                "lambda.architecture_price_delta",
                "AWS::Lambda::Function",
                "function architecture and memory; equal-workload duration on both architectures, compatibility and matched quotes",
            ),
            (
                "lambda.expired_test_aliases",
                "AWS::Lambda::Alias",
                "alias identity; complete 90-day alias invocations, event sources and test ownership",
            ),
            (
                "lambda.high_retry_spend",
                "AWS::Lambda::Function",
                "function identity; complete retry, error and dead-letter metrics and billed duration for the same window",
            ),
            (
                "lambda.recursive_invocation_cost_signal",
                "AWS::Lambda::Function",
                "function identity; correlated invocation traces with chain depth and intentional fan-out state",
            ),
            (
                "lambda.unreferenced_published_version",
                "AWS::Lambda::Version",
                "version identity; complete alias, event-source and API references",
            ),
            (
                "lambda.unused_function_hygiene",
                "AWS::Lambda::Function",
                "function identity; complete 90-day invocations and trigger, alias and schedule references",
            ),
            (
                "ml.idle_sagemaker_endpoint",
                "AWS::SageMaker::Endpoint",
                "endpoint identity; complete 30-day invocations, billed endpoint-hours and failover or schedule role",
            ),
            (
                "ml.inactive_notebook",
                "AWS::SageMaker::NotebookInstance",
                "notebook identity and state; last activity, retention state and billed instance-hours or storage",
            ),
            (
                "ml.oversized_inference_minimum",
                "AWS::SageMaker::Endpoint",
                "endpoint identity and variants; complete 30-day concurrency p95, replica-hours and configured service floor",
            ),
            (
                "ml.unused_bedrock_provisioned_throughput",
                "AWS::Bedrock::ProvisionedThroughput",
                "provisioned throughput identity; complete 30-day model invocations, billed unit-hours and reserved purpose",
            ),
            (
                "network.empty_transit_gateway",
                "AWS::EC2::TransitGateway",
                "transit gateway identity; complete attachment and route inventory, 30-day bytes and shared or recovery role",
            ),
            (
                "network.endpoint_zero_traffic",
                "AWS::EC2::VPCEndpoint",
                "endpoint configuration; complete 30-day endpoint requests and bytes, private DNS use and billed endpoint-hours",
            ),
            (
                "network.nat_zero_traffic",
                "AWS::EC2::NatGateway",
                "NAT gateway identity and state; complete 30-day processed bytes and connections, routes and availability role",
            ),
            (
                "network.orphaned_interface_endpoint",
                "AWS::EC2::VPCEndpoint",
                "endpoint configuration; complete route, DNS and consumer references and billed endpoint-hours",
            ),
            (
                "network.unassociated_ipam_allocation_cost",
                "AWS::EC2::IPAMPool",
                "address pool identity; complete allocation-to-resource mapping, billed days and reserved or pending state",
            ),
            (
                "network.unattached_firewall_endpoint_charge",
                "AWS::NetworkFirewall::Firewall",
                "firewall identity; complete route-table references, billed endpoint-hours and inspection or failover role",
            ),
            (
                "network.unreferenced_resolver_endpoint",
                "AWS::Route53Resolver::ResolverEndpoint",
                "resolver endpoint identity; complete rule and VPC associations and billed endpoint-hours",
            ),
            (
                "network.unused_accelerator",
                "AWS::GlobalAccelerator::Accelerator",
                "accelerator identity; complete daily 30-day flow and byte series for every listener and endpoint group",
            ),
            (
                "network.unused_private_hosted_zone",
                "AWS::Route53::HostedZone",
                "hosted zone identity; complete VPC associations, 90-day query logs and shared or recovery role",
            ),
            (
                "network.vpn_sustained_idle",
                "AWS::EC2::VPNConnection",
                "VPN connection identity; complete 30-day tunnel state and bytes and failover role",
            ),
            (
                "other.empty_kinesis_stream",
                "AWS::Kinesis::Stream",
                "stream identity; complete 30-day records, bytes and consumer history",
            ),
            (
                "other.expired_sandbox_stack",
                "AWS::CloudFormation::Stack",
                "stack identity and tags; owner-declared expiry, complete stack resources and retention or legal hold",
            ),
            (
                "other.idle_elasticache_cluster",
                "AWS::ElastiCache::CacheCluster",
                "cluster configuration; complete 30-day command history, cluster-hours and standby role",
            ),
            (
                "other.idle_opensearch_domain",
                "AWS::OpenSearchService::Domain",
                "domain configuration; complete 30-day request history, domain-hours and index retention",
            ),
            (
                "other.idle_redshift_cluster",
                "AWS::Redshift::Cluster",
                "cluster configuration; complete 30-day query and connection history, cluster-hours and recovery role",
            ),
            (
                "other.idle_workspace",
                "AWS::WorkSpaces::Workspace",
                "workspace identity; complete daily 30-day connection metrics, assignment and billed workspace-hours",
            ),
            (
                "other.stale_codepipeline",
                "AWS::CodePipeline::Pipeline",
                "pipeline identity; complete 90-day executions, source connections and release role",
            ),
            (
                "other.stale_fsx_capacity",
                "AWS::FSx::FileSystem",
                "file system identity and allocated capacity; complete 30-day used capacity, replicas and performance floor",
            ),
            (
                "other.unused_directory_service",
                "AWS::DirectoryService::ADConnector, AWS::DirectoryService::MicrosoftAD, AWS::DirectoryService::SimpleAD",
                "directory identity; complete dependent WorkSpaces, application and shared-identity inventory",
            ),
            (
                "other.unused_dms_instance",
                "AWS::DMS::ReplicationInstance",
                "replication instance identity; complete 30-day task and byte history, billed instance-hours and standby role",
            ),
            (
                "other.unused_efs_throughput",
                "AWS::EFS::FileSystem",
                "file system throughput mode; complete 30-day used throughput p95, mount consumers and required minimum",
            ),
            (
                "rds.excess_throughput",
                "AWS::RDS::DBInstance",
                "DB instance storage configuration; complete 30-day throughput p95 and replication headroom",
            ),
            (
                "rds.expired_temporary_clone",
                "AWS::RDS::DBCluster, AWS::RDS::DBInstance",
                "DB identity and tags; owner-declared clone expiry, lineage, child references and retention",
            ),
            (
                "rds.idle_reader",
                "AWS::RDS::DBInstance",
                "DB instance identity; reader role, complete 30-day connections and failover purpose",
            ),
            (
                "rds.low_cpu_memory_headroom",
                "AWS::RDS::DBInstance",
                "DB instance class; complete 30-day CPU and memory p95 and failover or read role",
            ),
            (
                "rds.oversized_serverless_minimum",
                "AWS::RDS::DBCluster",
                "serverless capacity range; complete 30-day capacity series, billed ACU-hours and required floor",
            ),
            (
                "rds.provisioned_iops_headroom",
                "AWS::RDS::DBInstance",
                "DB instance provisioned IOPS; complete 30-day IOPS p95 and required latency or IOPS floor",
            ),
            (
                "rds.underused_storage",
                "AWS::RDS::DBInstance",
                "DB instance allocated storage; complete 30-day used storage, autoscaling minimum and backup retention",
            ),
            (
                "rds.unused_proxy",
                "AWS::RDS::DBProxy",
                "RDS proxy identity; complete 30-day client and backend connections and target references",
            ),
            (
                "rds.zero_connection_instance",
                "AWS::RDS::DBInstance",
                "DB instance identity and state; complete 30-day connections and read, standby or recovery role",
            ),
            (
                "s3.archive_retrieval_break_even",
                "AWS::S3::Bucket",
                "bucket identity; complete storage, retrieval and minimum-duration quantities with matched quotes",
            ),
            (
                "s3.cold_ia_objects",
                "AWS::S3::Bucket",
                "bucket identity; complete object inventory, access logs and matched storage and retrieval quotes",
            ),
            (
                "s3.cold_standard_objects",
                "AWS::S3::Bucket",
                "bucket identity; complete object inventory with access age and minimum-duration constraints",
            ),
            (
                "s3.duplicate_replica_tier_premium",
                "AWS::S3::Bucket",
                "bucket identity and replication rules; replica pair identity, unique bytes, account ownership and recovery policy",
            ),
            (
                "s3.expired_delete_markers",
                "AWS::S3::Bucket",
                "bucket identity and lifecycle rules; complete object-version and delete-marker listing",
            ),
            (
                "s3.small_object_transition_overhead",
                "AWS::S3::Bucket",
                "bucket lifecycle rules; complete object sizes and count, billed minimum size and matched storage quotes",
            ),
            (
                "s3.stale_noncurrent_versions",
                "AWS::S3::Bucket",
                "bucket identity and lifecycle rules; complete noncurrent version ages and bytes and object-lock or legal-hold state",
            ),
            (
                "s3.temporary_export_expiry",
                "AWS::S3::Bucket",
                "bucket identity; owner-declared prefix expiry, prefix bytes and complete access logs",
            ),
            (
                "s3.unbounded_version_accumulation",
                "AWS::S3::Bucket",
                "bucket identity and versioning; complete version counts for three consecutive calendar months",
            ),
            (
                "s3.unused_replication_destination",
                "AWS::S3::Bucket",
                "bucket identity and replication rules; complete 90-day destination access logs, consumers and disaster-recovery requirement",
            ),
        ];
        assert_eq!(EXPECTED.len(), 160);
        assert_eq!(CHECKS.len(), 160);
        let mut snapshot_count = 0usize;
        let mut unavailable_count = 0usize;
        for (actual, (expected_id, expected_kinds, expected_evidence)) in
            CHECKS.iter().zip(EXPECTED)
        {
            assert_eq!(actual.id, *expected_id);
            assert!(!actual.kinds.is_empty());
            assert_eq!(actual.kinds.join(", "), *expected_kinds);
            assert_eq!(actual.required_evidence, *expected_evidence);
            assert!(!actual.required_evidence.is_empty());
            match actual.runner {
                Runner::Snapshot(_) => {
                    snapshot_count += 1;
                    assert!(!actual.required_evidence.contains("; "));
                }
                Runner::Unavailable(missing) => {
                    unavailable_count += 1;
                    assert!(!missing.is_empty());
                    let suffix = format!("; {missing}");
                    assert!(actual.required_evidence.ends_with(&suffix));
                    assert!(actual.required_evidence.len() > suffix.len());
                }
            }
        }
        assert_eq!(snapshot_count, 2);
        assert_eq!(unavailable_count, 158);
        assert_eq!(
            CHECKS
                .iter()
                .map(|check| check.id)
                .collect::<BTreeSet<_>>()
                .len(),
            160
        );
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
