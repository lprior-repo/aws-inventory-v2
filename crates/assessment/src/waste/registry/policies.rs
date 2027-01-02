use super::{
    Check, Runner, containers, databases, ebs, empty_eks, kinds, network, snapshots, storage,
};
use crate::waste;

macro_rules! check {
    ($id:expr, $kinds:expr, $required:expr, $runner:expr) => {
        Check {
            id: $id,
            kinds: $kinds,
            required_evidence: $required,
            runner: $runner,
        }
    };
    ($id:expr, $kinds:expr, $available:literal; $missing:literal) => {
        check!(
            $id,
            $kinds,
            concat!($available, "; ", $missing),
            Runner::Unavailable($missing)
        )
    };
}

const fn report_order<const N: usize>(entries: [(usize, Check); N]) -> [Check; N] {
    let mut ordered = [entries[0].1; N];
    let mut occupied = [false; N];
    let mut remaining = entries.as_slice();
    while let Some((&(slot, check), rest)) = remaining.split_first() {
        let ([taken, ..], [destination, ..]) =
            (occupied.split_at_mut(slot).1, ordered.split_at_mut(slot).1)
        else {
            break;
        };
        assert!(!*taken, "duplicate waste report position");
        *taken = true;
        *destination = check;
        remaining = rest;
    }
    assert!(remaining.is_empty(), "invalid waste report position");
    ordered
}

macro_rules! snapshot_policies {
    ($($module:ident::$policy:ident { $($slot:literal $variant:ident => $args:tt),+ $(,)? })+) => {
        $(impl waste::$module::$policy {
            const fn snapshot_check(self) -> Check {
                match self {
                    $(Self::$variant => check!$args,)+
                }
            }
        })+

        pub const CHECKS: &[Check] = &report_order([
            $($(($slot, waste::$module::$policy::$variant.snapshot_check()),)+)+
        ]);
    };
}

snapshot_policies! {
    wbackup01::CheckId {
          0 OldManualDbSnapshot => ("backup.old_manual_db_snapshot", &[kinds::RDS_DB_SNAPSHOT], "SnapshotType, SnapshotCreateTime, exact snapshot ARN and explicit inventory:waste-protection tag", Runner::Snapshot(snapshots::manual)),
          1 UnreferencedEbsSnapshot => ("backup.unreferenced_ebs_snapshot", &[kinds::EC2_SNAPSHOT], "StartTime, exact SnapshotId, complete owned snapshot/AMI/volume/lock inventory and explicit inventory:waste-protection tag", Runner::Snapshot(ebs::unreferenced)),
    }
    wbackup02::CheckId {
         69 ExpiredRecoveryPoint => ("backup.expired_recovery_point", &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity, status and CalculatedLifecycle DeleteAt (not checked: retention expiry, legal-hold and Vault Lock state)", Runner::Snapshot(storage::expired_recovery_point)),
         71 RedundantCrossRegionCopy => ("backup.redundant_cross_region_copy", &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity and region"; "source lineage of each copy, retention and disaster-recovery policy"),
    }
    wbackup03::CheckId {
         72 StaleAmiBackingChain => ("backup.stale_ami_backing_chain", &[kinds::EC2_IMAGE], "image identity and backing snapshots"; "complete launch-template and instance references and exact billed snapshot bytes"),
         67 DuplicatePolicySchedules => ("backup.duplicate_policy_schedules", &["AWS::Backup::BackupPlan"], "backup plan identity"; "schedule cadence, retention, vault and complete resource selections of every plan"),
    }
    wbackup04::CheckId {
          2 UnneededWarmTier => ("backup.unneeded_warm_tier", &[kinds::BACKUP_RECOVERY_POINT], "recovery point storage tier"; "bound warm-tier billed quantity and offer, observation window and protection"),
          3 LegalHoldExcludedCleanup => ("backup.legal_hold_cleanup_excluded", &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity"; "legal-hold membership and cleanup eligibility for the recovery point"),
    }
    wbackup05::CheckId {
         74 VaultLockExcludedCleanup => (Self::VaultLockExcludedCleanup.as_str(), &[kinds::BACKUP_RECOVERY_POINT], "recovery point identity"; "vault lock mode and retention for the recovery point"),
         70 OrphanedClusterSnapshot => (Self::OrphanedClusterSnapshot.as_str(), &["AWS::RDS::DBClusterSnapshot"], "cluster snapshot identity"; "complete source-cluster and restore references, retention and bound snapshot charge"),
    }
    wbackup06::CheckId {
         73 TemporaryMigrationBackup => (Self::TemporaryMigrationBackup.as_str(), &[kinds::EC2_SNAPSHOT, kinds::EC2_IMAGE], "backup identity and tags"; "owner-declared migration completion marker, expiry and retention state"),
         68 ExpiredAmiArchive => (Self::ExpiredAmiArchive.as_str(), &[kinds::EC2_IMAGE], "image identity and creation time"; "archive expiry and complete launch-template, instance and retention references"),
    }
    wbalancing01::CheckId {
         77 LoadBalancerNoTargets => (Self::LoadBalancerNoTargets.as_str(), &[kinds::LOAD_BALANCER_V2], "load balancer identity and target group LoadBalancerArns, target health is not collected (DescribeTargetHealth is deferred in the catalog)", Runner::Snapshot(network::lb_no_targets)),
         76 LoadBalancerEmptyListeners => (Self::LoadBalancerEmptyListeners.as_str(), &[kinds::LOAD_BALANCER_V2], "load balancer identity and Listeners, listener health and billed hour unknown", Runner::Snapshot(network::lb_empty_listeners)),
    }
    wbalancing02::CheckId {
          4 ZeroRequests => ("balancing.zero_requests_window", kinds::LOAD_BALANCERS, "load balancer identity and type"; "complete 30-day load balancer request metrics"),
          5 ZeroConnections => ("balancing.zero_connections_window", kinds::LOAD_BALANCERS, "load balancer identity and type"; "complete 30-day load balancer new and active connection metrics"),
    }
    wbalancing03::CheckId {
         78 UnattachedTargetGroup => (Self::UnattachedTargetGroup.as_str(), &["AWS::ElasticLoadBalancingV2::TargetGroup"], "target group identity and LoadBalancerArns, listener and billed hour unknown", Runner::Snapshot(network::unattached_target_group)),
         80 UnusedCapacityReservation => (Self::UnusedCapacityReservation.as_str(), &[kinds::LOAD_BALANCER_V2], "load balancer identity"; "reserved capacity units, exact billed hours and attached target count"),
    }
    wbalancing04::CheckId {
          6 OrphanedClassicLb => (Self::OrphanedClassicLb.as_str(), &[kinds::LOAD_BALANCER_CLASSIC], "classic load balancer identity and target configuration"; "complete target health and DNS/service reference closure over 30 days"),
          7 NonprodOffHoursLb => (Self::NonprodOffHoursLb.as_str(), kinds::LOAD_BALANCERS, "load balancer identity and tags"; "owner-approved nonproduction schedule and complete 30-day runtime/billing evidence"),
    }
    wbalancing05::CheckId {
         79 UnreferencedSharedListener => ("balancing.unreferenced_shared_listener", &["AWS::ElasticLoadBalancingV2::Listener"], "listener identity"; "complete rule, target and service references and health-check use"),
         75 DuplicateOverlappingLoadBalancer => ("balancing.duplicate_overlapping_lb_footprint", kinds::LOAD_BALANCERS, "load balancer identity and configuration"; "complete listener and target sets, DNS ownership and availability role of each pair"),
    }
    wcloudwatch01::CheckId {
         81 InfiniteLogRetention => (Self::InfiniteLogRetention.as_str(), &[kinds::LOGS_LOG_GROUP], "log group identity, retentionInDays and storedBytes, not checked: audit and mandated-retention classification and exact billed storage", Runner::Snapshot(containers::log_group_infinite_retention)),
         83 StaleBilledLogStorage => (Self::StaleBilledLogStorage.as_str(), &[kinds::LOGS_LOG_GROUP], "log group identity and stored bytes"; "complete 90-day incoming-byte metrics, required archive state and exact billed storage"),
    }
    wcloudwatch02::CheckId {
          8 OldDebugRetention => ("cloudwatch.old_debug_retention", &[kinds::LOGS_LOG_GROUP], "log group identity, debug environment tag, retained bytes and last-event window"; "debug environment classification, retention controls, and complete log-group activity window"),
          9 DuplicateIngestion => ("cloudwatch.duplicate_ingestion", &[kinds::LOGS_LOG_GROUP], "log group identity and destination linkage"; "primary destination, source linkage, and intentional replication evidence"),
    }
    wcloudwatch03::CheckId {
         84 UnusedCustomMetrics => ("cloudwatch.unused_custom_metrics", &["AWS::CloudWatch::Metric"], "metric identity"; "complete 90-day metric reads and alarm, dashboard and SLO references"),
         82 OrphanedPaidAlarms => ("cloudwatch.orphaned_paid_alarms", &["AWS::CloudWatch::Alarm"], "alarm identity"; "complete target-resource closure, indirect dependencies and notification requirement"),
    }
    wcloudwatch04::CheckId {
         24 DormantDashboard => ("cloudwatch.dormant_dashboards", &["AWS::CloudWatch::Dashboard"], "dashboard identity"; "complete 90-day dashboard-view audit and owner exemption state"),
         25 UnusedMetricStream => ("cloudwatch.unused_metric_streams", &["AWS::CloudWatch::MetricStream"], "metric stream state"; "metric stream delivery and complete destination consumer evidence"),
    }
    wcontainers01::CheckId {
         10 IdleEksNodeGroup => ("containers.idle_eks_node_group", &["AWS::EKS::Nodegroup"], "node group identity, desired capacity and complete pod-placement evidence"; "complete 30-day non-system pod placement on desired nodes"),
         11 LowRequestedCpu => ("containers.low_requested_cpu", &["AWS::Kubernetes::Pod"], "pod identity, positive CPU request and complete 30-day CPU telemetry"; "complete 30-day p95 CPU use and request evidence"),
    }
    wcontainers02::CheckId {
         87 LowRequestedMemory => ("containers.low_requested_memory", &["AWS::ECS::TaskDefinition"], "task definition memory request"; "complete 30-day memory use p95 and out-of-memory history"),
         92 UnscheduledReservedCapacity => ("containers.unscheduled_reserved_capacity", &[kinds::ECS_SERVICE], "service identity"; "reserved task units, complete 30-day scheduled task count and standby role"),
    }
    wcontainers03::CheckId {
         26 UnattachedVolume => ("containers.unattached_persistent_volume", &[kinds::EC2_VOLUME], "EC2 volume identity and attachments"; "Kubernetes ownership and duration of the unattached state, plus exact billed storage and quote"),
         27 EmptyCluster => ("containers.empty_eks_cluster", &[kinds::EKS_CLUSTER], "EKS cluster state", Runner::Snapshot(empty_eks::empty_cluster)),
    }
    wcontainers04::CheckId {
         12 ExtendedSupportPremium => (Self::ExtendedSupportPremium.as_str(), &[kinds::EKS_CLUSTER], "cluster version, billed extended-support hours and exact regional quote"; "exact billed support hours and matching premium quote for the billing period"),
         13 IdleFargateProfile => (Self::IdleFargateProfile.as_str(), &["AWS::EKS::FargateProfile"], "Fargate profile identity, complete workload/dependency scope and protection"; "matched workload age and complete dependency scope"),
    }
    wcontainers05::PolicyId {
         88 OrphanedFargateTask => (Self::OrphanedFargateTask.stable_id(), &["AWS::ECS::Task"], "task identity and state"; "stopped duration, billed ephemeral storage and task-owned data use"),
         89 UnderutilizedEcsCpu => (Self::UnderutilizedEcsCpu.stable_id(), &[kinds::ECS_SERVICE], "service identity and task definition"; "complete 30-day CPU use p95 against the reservation and latency headroom"),
    }
    wcontainers06::CheckId {
         90 UnderutilizedEcsMemory => (Self::UnderutilizedEcsMemory.as_str(), &[kinds::ECS_SERVICE], "service identity and task definition"; "complete 30-day memory use p95 against the reservation and out-of-memory headroom"),
         86 ExcessDesiredMinimum => (Self::ExcessDesiredMinimum.as_str(), &[kinds::ECS_SERVICE], "service identity and desired count"; "complete 30-day task activity, schedule and deployment, failover and scaling floors"),
    }
    wcontainers07::CheckId {
         85 EmptyEcsCapacityProvider => (Self::EmptyEcsCapacityProvider.as_str(), &["AWS::ECS::CapacityProvider"], "capacity provider identity"; "complete 30-day instance count, service references and standby schedule"),
         91 UnreferencedEcrLayerBytes => (Self::UnreferencedEcrLayerBytes.as_str(), &["AWS::ECR::Repository"], "repository identity"; "complete manifest, tag and layer listing with unique unreferenced bytes"),
    }
    wcontainers08::CheckId {
         14 ExpiredPreviewEnvironment => ("containers.expired_preview_environment", &[kinds::CLOUDFORMATION_STACK], "stack identity, expiry, ownership and reference closure"; "complete stack state, owner inventory, and reference closure"),
    }
    wdynamodb01::CheckId {
         28 IdleProvisionedTable => ("dynamodb.idle_provisioned_table", &[kinds::DYNAMODB_TABLE], "table billing mode and provisioned capacity"; "complete 30-day consumed read and write capacity metrics"),
         29 UnusedSecondaryIndex => ("dynamodb.unused_secondary_index", &[kinds::DYNAMODB_TABLE], "secondary index definitions"; "complete index-level reads, writes and application references"),
    }
    wdynamodb02::CheckId {
         30 ExcessReadUnits => ("dynamodb.excess_read_units", &[kinds::DYNAMODB_TABLE], "provisioned read capacity"; "complete 30-day consumed read capacity p95"),
         31 ExcessWriteUnits => ("dynamodb.excess_write_units", &[kinds::DYNAMODB_TABLE], "provisioned write capacity"; "complete 30-day consumed write capacity p95"),
    }
    wdynamodb03::CheckId {
         93 AutoscalingMinimumPremium => ("dynamodb.autoscaling_minimum_premium", &[kinds::DYNAMODB_TABLE], "provisioned read capacity"; "autoscaling minimum, complete 30-day consumed capacity p95 and required floor"),
         94 ProvisionedVsOnDemand => ("dynamodb.provisioned_vs_on_demand", &[kinds::DYNAMODB_TABLE], "table billing mode and provisioned capacity"; "complete request trace and matched provisioned and on-demand quotes for the same period"),
    }
    wdynamodb04::CheckId {
         32 StaleGlobalReplica => ("dynamodb.stale_global_replica", &["AWS::DynamoDB::GlobalTable", kinds::DYNAMODB_TABLE], "replica configuration"; "complete regional traffic and owner/DR policy"),
         33 UnconsumedStreamRetention => ("dynamodb.unconsumed_stream_retention", &[kinds::DYNAMODB_TABLE], "stream configuration"; "complete 30-day stream consumer history"),
    }
    webs01::CheckId {
        100 UnattachedVolume => (Self::UnattachedVolume.as_str(), &[kinds::EC2_VOLUME], "volume identity, size and attachment state (not checked: unattached duration, pending attachment and recovery use, and exact billed GiB-month)", Runner::Snapshot(storage::unattached_volume)),
         95 DetachedStaleIops => (Self::DetachedStaleIops.as_str(), &[kinds::EC2_VOLUME], "volume type, IOPS and attachment state"; "detached duration, restore or staging use and exact billed IOPS-month"),
    }
    webs02::CheckId {
         34 Gp2ToGp3Delta => ("ebs.gp2_to_gp3_delta", &[kinds::EC2_VOLUME], "volume type, size and capacity"; "compatible gp3 performance scenario and matched baseline/alternative quotes"),
         35 Io1ToIo2Delta => ("ebs.io1_to_io2_delta", &[kinds::EC2_VOLUME], "volume type, size and IOPS"; "compatible io2 performance scenario and matched baseline/alternative quotes"),
    }
    webs03::CheckId {
         97 ExcessGp3Throughput => ("ebs.excess_gp3_throughput", &[kinds::EC2_VOLUME], "volume type and provisioned throughput"; "complete daily 30-day throughput series and burst or latency headroom"),
         96 ExcessGp3Iops => ("ebs.excess_gp3_iops", &[kinds::EC2_VOLUME], "volume type and provisioned IOPS"; "complete daily 30-day IOPS series and required performance floor"),
    }
    webs04::CheckId {
        101 UnderusedIo2Iops => (Self::UnderusedIo2Iops.as_str(), &[kinds::EC2_VOLUME], "volume type and provisioned IOPS"; "complete daily 30-day IOPS series and latency objective"),
        102 UnmountedProvisionedCapacity => (Self::UnmountedProvisionedCapacity.as_str(), &[kinds::EC2_VOLUME], "volume identity and attachments"; "complete 30-day guest mount state and raw-device use"),
    }
    webs05::CheckId {
         36 StoppedInstanceRetention => ("ebs.stopped_instance_retention", &[kinds::EC2_VOLUME], "volume identity, complete EC2 stopped-instance attachment mapping, billed GiB-month, and protection state"; "DescribeInstances/DescribeVolumes attachment mapping, stopped-state duration, CUR billed quantity, and retention/protection evidence"),
         37 UnclaimedKubernetesDisk => ("ebs.unclaimed_kubernetes_disk", &[kinds::EC2_VOLUME], "volume identity, backing PV, complete Kubernetes PV/PVC/pod reference closure, billed GiB-month, and protection state"; "complete cluster and EC2 volume scope, PV/PVC/pod references for the 90-day window, CUR billed quantity, and retention/protection evidence"),
    }
    webs06::CheckId {
         98 LegacyMagneticRateGap => (Self::LegacyMagneticRateGap.as_str(), &[kinds::EC2_VOLUME], "volume type and size"; "compatible target type evidence and matched regional quotes"),
         99 OversizedFilesystem => (Self::OversizedFilesystem.as_str(), &[kinds::EC2_VOLUME], "volume size and attachments"; "complete 30-day guest filesystem use and filesystem floor"),
    }
    wec201::CheckId {
        107 StoppedWithAttachedCharges => ("ec2.stopped_attached_charges", &[waste::EC2_INSTANCE], "instance state and attached volumes"; "stopped duration, complete attachment inventory and exact billed attached resources"),
        105 LowPeakCpuMemoryHeadroom => ("ec2.low_peak_cpu_memory_headroom", &[waste::EC2_INSTANCE], "instance configuration"; "complete 30-day CPU and guest memory p95 and a compatible target instance type"),
    }
    wec202::CheckId {
         38 OversizedMemory => ("ec2.oversized_memory", &[waste::EC2_INSTANCE], "instance configuration"; "complete 30-day guest memory p95 and compatible smaller-instance quote"),
         41 UnderusedAccelerator => ("ec2.underused_accelerator", &[waste::EC2_INSTANCE], "instance configuration"; "complete 30-day accelerator utilization and compatibility evidence"),
    }
    wec203::CheckId {
         39 LegacyGenerationPriceGap => ("ec2.legacy_generation_price_gap", &[waste::EC2_INSTANCE], "instance identity/type, compatible performance evidence, measured billed hours, and exact same-region old/current generation quotes"; "complete EC2 inventory and compatibility evidence, measured billed hours, and matched regional offers"),
         40 BurstableCreditPremium => ("ec2.burstable_credit_premium", &[waste::EC2_INSTANCE], "instance identity/type, complete 30-day CPU-credit balance and surplus-credit charges, and approved alternative quote"; "authoritative subject- and period-bound CPU-credit balance/charge ledger for a complete 30-day window and matched alternative pricing"),
    }
    wec204::CheckId {
        103 ExpiringReservedCapacity => ("ec2.expiring_reserved_capacity", &[kinds::EC2_CAPACITY_RESERVATION], "reservation identity and end date"; "eligible workload forecast and renewal plan"),
        104 IdleDedicatedHost => ("ec2.idle_dedicated_host", &["AWS::EC2::Host"], "host identity"; "complete 30-day instance placement, billed host-hours and compliance or recovery role"),
    }
    wec205::PolicyId {
        109 UnusedCapacityReservation => ("ec2.unused_capacity_reservation", &[kinds::EC2_CAPACITY_RESERVATION], "reservation identity and instance count"; "complete 30-day reserved and consumed instance-hours and failover or schedule purpose"),
        106 OverprovisionedAsgFloor => ("ec2.overprovisioned_asg_floor", &["AWS::AutoScaling::AutoScalingGroup"], "group minimum and desired capacity"; "complete 30-day demand, scheduled actions and failover floor"),
    }
    wec206::Wec206Check {
         15 StaleLaunchTemplate => (Self::StaleLaunchTemplate.as_str(), &["AWS::EC2::LaunchTemplate"], "launch template identity, versions, deployment references and protection"; "complete ASG/instance reference closure and version age"),
         16 UnderusedInstanceStorage => (Self::UnderusedInstanceStorage.as_str(), &[waste::EC2_INSTANCE], "instance identity, complete guest telemetry windows and protection"; "complete contiguous 30-day guest storage telemetry"),
    }
    wec207::CheckId {
         42 OffHoursNonprodRuntime => ("ec2.off_hours_nonproduction_runtime", &[waste::EC2_INSTANCE], "instance identity and tags"; "owner-approved stop schedule and complete 30-day runtime history"),
         43 UnmatchedReservedInstance => ("ec2.unmatched_reserved_instance", &[waste::EC2_INSTANCE], "instance and reservation attributes"; "complete 30-day eligible instance-hour matching, not just CUR charges"),
    }
    wec208::CheckId {
        108 UnscopedSavingsPlanCoverage => ("ec2.unscoped_savings_plan_coverage", &[waste::EC2_INSTANCE], "instance identity and type"; "savings plan scope and complete 30-day covered and eligible instance-hours"),
    }
    wlambda01::CheckId {
         17 IdleProvisionedConcurrency => (Self::IdleProvisionedConcurrency.as_str(), &[kinds::LAMBDA_FUNCTION], "function identity, provisioned concurrency, invocation window and matching quote"; "complete invocation window, required concurrency floor, and exact quote"),
         18 ExcessProvisionedConcurrency => (Self::ExcessProvisionedConcurrency.as_str(), &[kinds::LAMBDA_FUNCTION], "function identity, provisioned concurrency, peak demand and matching quote"; "complete peak concurrency, deployed identity, and exact quote"),
    }
    wlambda02::CheckId {
        115 UnusedFunctionHygiene => ("lambda.unused_function_hygiene", &[kinds::LAMBDA_FUNCTION], "function identity"; "complete 90-day invocations and trigger, alias and schedule references"),
        114 UnreferencedPublishedVersion => ("lambda.unreferenced_published_version", &["AWS::Lambda::Version"], "version identity"; "complete alias, event-source and API references"),
    }
    wlambda03::CheckId {
         19 LowMeasuredMemory => (Self::LowMeasuredMemory.as_str(), &[kinds::LAMBDA_FUNCTION], "function identity, configured memory and complete 30-day p99 memory usage"; "complete 30-day Lambda memory samples"),
         20 OverallocatedEphemeralStorage => (Self::OverallocatedEphemeralStorage.as_str(), &[kinds::LAMBDA_FUNCTION], "function identity, configured ephemeral storage and complete 30-day p99 usage"; "complete 30-day Lambda ephemeral-storage samples"),
    }
    wlambda04::CheckId {
        112 HighRetrySpend => ("lambda.high_retry_spend", &[kinds::LAMBDA_FUNCTION], "function identity"; "complete retry, error and dead-letter metrics and billed duration for the same window"),
        113 RecursiveInvocationCost => ("lambda.recursive_invocation_cost_signal", &[kinds::LAMBDA_FUNCTION], "function identity"; "correlated invocation traces with chain depth and intentional fan-out state"),
    }
    wlambda05::CheckId {
        110 ArchPriceDelta => (Self::ArchPriceDelta.as_str(), &[kinds::LAMBDA_FUNCTION], "function architecture and memory"; "equal-workload duration on both architectures, compatibility and matched quotes"),
        111 ExpiredTestAlias => (Self::ExpiredTestAlias.as_str(), &["AWS::Lambda::Alias"], "alias identity"; "complete 90-day alias invocations, event sources and test ownership"),
    }
    wml01::CheckId {
        116 IdleEndpoint => (Self::IdleEndpoint.as_str(), &[kinds::SAGEMAKER_ENDPOINT], "endpoint identity"; "complete 30-day invocations, billed endpoint-hours and failover or schedule role"),
        118 OversizedInferenceMinimum => (Self::OversizedInferenceMinimum.as_str(), &[kinds::SAGEMAKER_ENDPOINT], "endpoint identity and variants"; "complete 30-day concurrency p95, replica-hours and configured service floor"),
    }
    wml02::CheckId {
        119 UnusedProvisionedBedrockThroughput => ("ml.unused_bedrock_provisioned_throughput", &["AWS::Bedrock::ProvisionedThroughput"], "provisioned throughput identity"; "complete 30-day model invocations, billed unit-hours and reserved purpose"),
        117 InactiveNotebook => ("ml.inactive_notebook", &[kinds::SAGEMAKER_NOTEBOOK_INSTANCE], "notebook identity and state"; "last activity, retention state and billed instance-hours or storage"),
    }
    wml03::CheckId {
         44 UnattachedNotebookStorage => ("ml.unattached_notebook_storage", &[kinds::SAGEMAKER_NOTEBOOK_INSTANCE], "notebook identity and storage"; "duration of unattached storage and exact billed GiB-month and quote"),
         45 ExpiredTrainingArtifact => ("ml.expired_training_artifact", &["AWS::SageMaker::TrainingJobArtifact"], "artifact identity and retention policy"; "observed artifact age, active job/consumer evidence and exact billed byte-month and quote"),
    }
    wml04::CheckId {
         46 GpuInferenceHeadroom => ("ml.gpu_inference_headroom", &[waste::EC2_INSTANCE, kinds::SAGEMAKER_ENDPOINT], "inference configuration"; "complete GPU utilization (peak and minimum) and matched instance/endpoint billing evidence"),
         47 IdleAsyncEndpoint => ("ml.idle_async_endpoint", &[kinds::SAGEMAKER_ENDPOINT], "async endpoint configuration"; "complete async invocation window, metered endpoint-hours and retention protection"),
    }
    wml05::CheckId {
         48 UnusedInferenceComponent => ("ml.unused_inference_component", &["AWS::SageMaker::InferenceComponent"], "inference component configuration"; "complete endpoint assignments and 30-day invocation history"),
         49 OverprovisionedVectorCapacity => ("ml.overprovisioned_vector_capacity", &["AWS::OpenSearch::Index"], "provisioned vector capacity"; "complete 30-day vector usage in the matching capacity unit"),
    }
    wnetwork01::CheckId {
         50 UnassociatedElasticIp => ("network.unassociated_elastic_ip", &[kinds::EC2_EIP], "address and association state"; "24-hour association coverage, protection and bound public IP pricing"),
         51 NatWithoutRouteReferences => ("network.nat_without_route_references", &[kinds::EC2_NAT_GATEWAY], "NAT gateway identity and route table NatGatewayId, 24-hour route coverage and billed hour unknown", Runner::Snapshot(network::nat_without_route_references)),
    }
    wnetwork02::CheckId {
        122 NatSustainedZeroTraffic => (Self::NatSustainedZeroTraffic.as_str(), &[kinds::EC2_NAT_GATEWAY], "NAT gateway identity and state"; "complete 30-day processed bytes and connections, routes and availability role"),
        121 EndpointSustainedZeroTraffic => (Self::EndpointSustainedZeroTraffic.as_str(), &[kinds::EC2_VPC_ENDPOINT], "endpoint configuration"; "complete 30-day endpoint requests and bytes, private DNS use and billed endpoint-hours"),
    }
    wnetwork03::PolicyId {
        120 EmptyTransitGateway => ("network.empty_transit_gateway", &["AWS::EC2::TransitGateway"], "transit gateway identity and attachment ResourceId, attachment and billed hour unknown", Runner::Snapshot(network::empty_transit_gateway)),
        129 VpnSustainedIdle => ("network.vpn_sustained_idle", &["AWS::EC2::VPNConnection"], "VPN connection identity"; "complete 30-day tunnel state and bytes and failover role"),
    }
    wnetwork04::CheckId {
        125 FirewallEndpoint => ("network.unattached_firewall_endpoint_charge", &["AWS::NetworkFirewall::Firewall"], "firewall identity"; "complete route-table references, billed endpoint-hours and inspection or failover role"),
        127 Accelerator => ("network.unused_accelerator", &["AWS::GlobalAccelerator::Accelerator"], "accelerator identity"; "complete daily 30-day flow and byte series for every listener and endpoint group"),
    }
    wnetwork05::PolicyId {
        124 UnassociatedIpamAllocationCost => (Self::UnassociatedIpamAllocationCost.as_str(), &["AWS::EC2::IPAMPool"], "address pool identity"; "complete allocation-to-resource mapping, billed days and reserved or pending state"),
        123 OrphanedInterfaceEndpoint => (Self::OrphanedInterfaceEndpoint.as_str(), &[kinds::EC2_VPC_ENDPOINT], "endpoint configuration"; "complete route, DNS and consumer references and billed endpoint-hours"),
    }
    wnetwork06::PolicyId {
        126 UnreferencedResolverEndpoint => (Self::UnreferencedResolverEndpoint.as_str(), &["AWS::Route53Resolver::ResolverEndpoint"], "resolver endpoint identity and rule ResolverEndpointId, rule and billed hour unknown", Runner::Snapshot(network::unreferenced_resolver_endpoint)),
        128 UnusedPrivateHostedZone => (Self::UnusedPrivateHostedZone.as_str(), &["AWS::Route53::HostedZone"], "hosted zone identity"; "complete VPC associations, 90-day query logs and shared or recovery role"),
    }
    wnetwork07::PolicyId {
         52 UnreferencedEndpoint => ("network.unreferenced_endpoint_service", &[kinds::EC2_VPC_ENDPOINT], "endpoint identity and route table GatewayId, consumer and billed hour unknown", Runner::Snapshot(network::unreferenced_endpoint)),
         53 DisabledRegionRetainedAddress => ("network.disabled_region_retained_address_charge", &[kinds::EC2_EIP], "public address identity"; "declared account region policy and bound public address charge evidence"),
    }
    wnetwork08::PolicyId {
         54 UnnecessaryCrossZoneNatBytes => ("network.cross_zone_nat_bytes", &[kinds::EC2_NAT_GATEWAY], "NAT identity and topology"; "complete 30-day attributable flow logs, AZ mapping and approved same-AZ alternative"),
    }
    wother01::CheckId {
        132 IdleElastiCacheCluster => ("other.idle_elasticache_cluster", &["AWS::ElastiCache::CacheCluster"], "cluster configuration"; "complete 30-day command history, cluster-hours and standby role"),
        134 IdleRedshiftCluster => ("other.idle_redshift_cluster", &["AWS::Redshift::Cluster"], "cluster configuration"; "complete 30-day query and connection history, cluster-hours and recovery role"),
    }
    wother02::CheckId {
        133 IdleOpenSearchDomain => (Self::IdleOpenSearchDomain.as_str(), &["AWS::OpenSearchService::Domain"], "domain configuration"; "complete 30-day request history, domain-hours and index retention"),
        140 UnusedEfsThroughput => (Self::UnusedEfsThroughput.as_str(), &["AWS::EFS::FileSystem"], "file system identity, throughput mode and provisioned throughput, complete mount-target inventory (not checked: complete 30-day used throughput p95, mount consumers and required minimum)", Runner::Snapshot(storage::unused_efs_throughput)),
    }
    wother03::CheckId {
        137 FsxStaleCapacity => ("other.stale_fsx_capacity", &["AWS::FSx::FileSystem"], "file system identity and allocated capacity"; "complete 30-day used capacity, replicas and performance floor"),
        130 KinesisEmptyStream => ("other.empty_kinesis_stream", &["AWS::Kinesis::Stream"], "stream identity"; "complete 30-day records, bytes and consumer history"),
    }
    wother04::CheckId {
        135 IdleWorkspace => ("other.idle_workspace", &["AWS::WorkSpaces::Workspace"], "workspace identity"; "complete daily 30-day connection metrics, assignment and billed workspace-hours"),
        138 UnusedDirectory => ("other.unused_directory_service", &["AWS::DirectoryService::ADConnector", "AWS::DirectoryService::MicrosoftAD", "AWS::DirectoryService::SimpleAD"], "directory identity"; "complete dependent WorkSpaces, application and shared-identity inventory"),
    }
    wother05::CheckId {
        139 UnusedDmsInstance => (Self::UnusedDmsInstance.as_str(), &["AWS::DMS::ReplicationInstance"], "replication instance identity"; "complete 30-day task and byte history, billed instance-hours and standby role"),
        136 StaleCodepipeline => (Self::StaleCodepipeline.as_str(), &["AWS::CodePipeline::Pipeline"], "pipeline identity"; "complete 90-day executions, source connections and release role"),
    }
    wother06::CheckId {
         55 UnusedMqBroker => ("other.unused_mq_broker", &["AWS::AmazonMQ::Broker"], "broker configuration"; "complete 30-day broker connections/messages and dependency/owner evidence"),
         56 IdleDocumentDbCluster => ("other.idle_documentdb_cluster", &["AWS::DocDB::DBCluster"], "cluster configuration"; "complete 30-day cluster connections/operations and standby evidence"),
    }
    wother07::CheckId {
         57 IdleMemoryDbCluster => ("other.idle_memorydb_cluster", &["AWS::MemoryDB::Cluster"], "cluster configuration"; "complete 30-day MemoryDB command history and standby evidence"),
         58 UnusedRoute53HealthCheck => ("other.unused_route53_health_check", &["AWS::Route53::HealthCheck"], "health check and DNS configuration"; "complete DNS record, alarm and endpoint reference history, exclusion state and bound monthly cost"),
    }
    wother08::CheckId {
        131 ExpiredSandboxStack => (Self::ExpiredSandboxStack.as_str(), &[kinds::CLOUDFORMATION_STACK], "stack identity and tags"; "owner-declared expiry, complete stack resources and retention or legal hold"),
    }
    wrds01::CheckId {
        149 ZeroConnectionInstance => (Self::ZeroConnectionInstance.as_str(), &[kinds::RDS_DB_INSTANCE], "DB instance identity and state"; "complete 30-day connections and read, standby or recovery role"),
        144 LowCpuMemoryHeadroom => (Self::LowCpuMemoryHeadroom.as_str(), &[kinds::RDS_DB_INSTANCE], "DB instance class"; "complete 30-day CPU and memory p95 and failover or read role"),
    }
    wrds02::CheckId {
        143 IdleReader => (Self::IdleReader.as_str(), &[kinds::RDS_DB_INSTANCE], "DB instance identity"; "reader role, complete 30-day connections and failover purpose"),
        148 UnusedProxy => (Self::UnusedProxy.as_str(), &[kinds::RDS_DB_PROXY], "RDS proxy identity"; "complete 30-day client and backend connections and target references"),
    }
    wrds03::CheckId {
         61 OverprovisionedProxyCapacity => (Self::OverprovisionedProxyCapacity.as_str(), &[kinds::RDS_DB_PROXY], "RDS proxy configuration and target identity"; "complete 30-day proxy connection-demand samples and failover headroom policy"),
         62 IdleAuroraCluster => (Self::IdleAuroraCluster.as_str(), &[kinds::RDS_DB_CLUSTER], "Aurora cluster and member identities; not checked: complete 30-day cluster queries/connections and standby-role evidence, with cluster/member cost deduplication", Runner::Snapshot(databases::empty_db_cluster)),
    }
    wrds04::CheckId {
        145 OversizedServerlessMinimum => (Self::OversizedServerlessMinimum.as_str(), &[kinds::RDS_DB_CLUSTER], "serverless capacity range"; "complete 30-day capacity series, billed ACU-hours and required floor"),
        146 ProvisionedIopsHeadroom => (Self::ProvisionedIopsHeadroom.as_str(), &[kinds::RDS_DB_INSTANCE], "DB instance provisioned IOPS"; "complete 30-day IOPS p95 and required latency or IOPS floor"),
    }
    wrds05::CheckId {
        141 ExcessThroughput => ("rds.excess_throughput", &[kinds::RDS_DB_INSTANCE], "DB instance storage configuration"; "complete 30-day throughput p95 and replication headroom"),
        147 UnderusedStorage => ("rds.underused_storage", &[kinds::RDS_DB_INSTANCE], "DB instance allocated storage"; "complete 30-day used storage, autoscaling minimum and backup retention"),
    }
    wrds06::CheckId {
         63 ExtendedSupportPremium => ("rds.extended_support_premium", &[kinds::RDS_DB_INSTANCE], "RDS instance engine/version and observed support interval"; "support schedule, exact regional hourly offers and observed running hours"),
         64 PreviousGenerationDelta => ("rds.previous_generation_price_delta", &[kinds::RDS_DB_INSTANCE], "RDS instance class and observed generation"; "compatible equal-performance benchmark and exact previous/current regional offers"),
    }
    wrds07::CheckId {
         59 UnmatchedReservedDb => ("rds.unmatched_reserved_db", kinds::RDS_DB_INSTANCE_OR_CLUSTER, "DB and reservation attributes"; "complete 30-day eligible DB instance-hour matching, not just CUR charges"),
         60 StoppedRetainedCapacity => ("rds.stopped_retained_capacity", kinds::RDS_DB_INSTANCE_OR_CLUSTER, "DB lifecycle state and allocated storage; not checked: continuous stopped-state history and retention protection", Runner::Snapshot(databases::stopped_retained_capacity)),
    }
    wrds08::CheckId {
        142 ExpiredTemporaryClone => (Self::ExpiredTemporaryClone.as_str(), &[kinds::RDS_DB_CLUSTER, kinds::RDS_DB_INSTANCE], "DB identity and tags"; "owner-declared clone expiry, lineage, child references and retention"),
    }
    ws301::CheckId {
         65 AbandonedMultipartBytes => ("s3.abandoned_multipart_bytes", &[kinds::S3_BUCKET], "bucket identity"; "complete multipart uploads, part bytes, age and active ownership"),
         66 IncompleteMultipartPolicyGap => ("s3.incomplete_multipart_policy_gap", &[kinds::S3_BUCKET], "bucket lifecycle rules"; "complete multipart upload listings and initiation times"),
    }
    ws302::CheckId {
        156 StaleNoncurrentVersions => ("s3.stale_noncurrent_versions", &[kinds::S3_BUCKET], "bucket identity and lifecycle rules"; "complete noncurrent version ages and bytes and object-lock or legal-hold state"),
        154 ExpiredDeleteMarkers => ("s3.expired_delete_markers", &[kinds::S3_BUCKET], "bucket identity and lifecycle rules"; "complete object-version and delete-marker listing"),
    }
    ws303::CheckId {
        158 S3VersionAccumulation => ("s3.unbounded_version_accumulation", &[kinds::S3_BUCKET], "bucket identity and versioning"; "complete version counts for three consecutive calendar months"),
        152 S3ColdStandardObjects => ("s3.cold_standard_objects", &[kinds::S3_BUCKET], "bucket identity"; "complete object inventory with access age and minimum-duration constraints"),
    }
    ws304::CheckId {
        151 ColdIaObjects => (Self::ColdIaObjects.as_str(), &[kinds::S3_BUCKET], "bucket identity"; "complete object inventory, access logs and matched storage and retrieval quotes"),
        150 ArchiveRetrievalBreakeven => (Self::ArchiveRetrievalBreakeven.as_str(), &[kinds::S3_BUCKET], "bucket identity"; "complete storage, retrieval and minimum-duration quantities with matched quotes"),
    }
    ws305::CheckId {
        155 SmallObjectTransitionOverhead => ("s3.small_object_transition_overhead", &[kinds::S3_BUCKET], "bucket lifecycle rules"; "complete object sizes and count, billed minimum size and matched storage quotes"),
        159 UnusedReplicationDestination => ("s3.unused_replication_destination", &[kinds::S3_BUCKET], "bucket identity and replication rules"; "complete 90-day destination access logs, consumers and disaster-recovery requirement"),
    }
    ws306::CheckId {
        153 DuplicateReplicaTierPremium => (Self::DuplicateReplicaTierPremium.as_str(), &[kinds::S3_BUCKET], "bucket identity and replication rules"; "replica pair identity, unique bytes, account ownership and recovery policy"),
        157 TemporaryExportExpiry => (Self::TemporaryExportExpiry.as_str(), &[kinds::S3_BUCKET], "bucket identity"; "owner-declared prefix expiry, prefix bytes and complete access logs"),
    }
    ws307::CheckId {
         21 EmptyInventoryDestination => (Self::EmptyInventoryDestination.as_str(), &[kinds::S3_BUCKET], "bucket inventory configuration, complete object listing and retention state"; "complete configuration history and 90-day destination inventory"),
         22 UnconsumedAnalyticsExports => (Self::UnconsumedAnalyticsExports.as_str(), &[kinds::S3_BUCKET], "export manifests, complete access logs, consumer inventory and retention"; "complete 90-day export, access and registered-consumer history"),
    }
    ws308::CheckId {
         23 EarlyDeletionFees => ("s3.early_deletion_fees", &[kinds::S3_BUCKET], "object lifecycle dates, storage class and exact CUR charge"; "complete lifecycle and billed-charge evidence within lookback"),
    }
}
