use super::super::exclude_members;
use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AllocateStaticIp, AttachCertificateToDistribution, AttachDisk,
        AttachInstancesToLoadBalancer, AttachLoadBalancerTlsCertificate, AttachStaticIp,
        CloseInstancePublicPorts, CopySnapshot, CreateBucket, CreateBucketAccessKey,
        CreateCertificate, CreateCloudFormationStack, CreateContactMethod, CreateContainerService,
        CreateContainerServiceDeployment, CreateContainerServiceRegistryLogin, CreateDisk,
        CreateDiskFromSnapshot, CreateDiskSnapshot, CreateDistribution, CreateDomain,
        CreateDomainEntry, CreateGUISessionAccessDetails, CreateInstanceSnapshot, CreateInstances,
        CreateInstancesFromSnapshot, CreateKeyPair, CreateLoadBalancer,
        CreateLoadBalancerTlsCertificate, CreateRelationalDatabase,
        CreateRelationalDatabaseFromSnapshot, CreateRelationalDatabaseSnapshot, CreateSubdomain,
        DeleteAlarm, DeleteAutoSnapshot, DeleteBucket, DeleteBucketAccessKey, DeleteCertificate,
        DeleteContactMethod, DeleteContainerImage, DeleteContainerService, DeleteDisk,
        DeleteDiskSnapshot, DeleteDistribution, DeleteDomain, DeleteDomainEntry, DeleteInstance,
        DeleteInstanceSnapshot, DeleteKeyPair, DeleteKnownHostKeys, DeleteLoadBalancer,
        DeleteLoadBalancerTlsCertificate, DeleteRelationalDatabase,
        DeleteRelationalDatabaseSnapshot, DeleteSubdomain, DetachCertificateFromDistribution,
        DetachDisk, DetachInstancesFromLoadBalancer, DetachStaticIp, DisableAddOn, EnableAddOn,
        ExportSnapshot, ImportKeyPair, PutAlarm, PutInstancePublicPorts, RebootInstance,
        RebootRelationalDatabase, RegisterContainerImage, ReleaseStaticIp, ResetDistributionCache,
        SendContactMethodVerification, SetIpAddressType, SetResourceAccessForBucket,
        SetupInstanceHttps, StartGUISession, StartInstance, StartRelationalDatabase, StopGUISession,
        StopInstance, StopRelationalDatabase, TagResource, UntagResource, UpdateBucket,
        UpdateBucketBundle, UpdateContainerService, UpdateDistribution, UpdateDistributionBundle,
        UpdateDomainEntry, UpdateInstanceMetadataOptions, UpdateLoadBalancerAttribute,
        UpdateRelationalDatabase, UpdateRelationalDatabaseParameters, UpdateSubdomainAssociation,
    ],
    context("subdomainName") => [CheckSubdomainAvailability],
    deny(DenyReason::Secret) => [
        DownloadDefaultKeyPair, GetBucketAccessKeys, GetInstanceAccessDetails,
        GetRelationalDatabase, GetRelationalDatabaseMasterUserPassword, GetRelationalDatabases,
    ],
    summary => [
        GetActiveNames, GetBlueprints, GetBucketBundles, GetBundles, GetCloudFormationStackRecords,
        GetContactMethods, GetContainerAPIMetadata, GetContainerServicePowers,
        GetDistributionBundles, GetDistributionLatestCacheReset, GetExportSnapshotRecords,
        GetKeyPairs, GetLoadBalancerTlsPolicies, GetOperations, GetProfile, GetRegions,
        GetRelationalDatabaseBlueprints, GetRelationalDatabaseBundles, GetSubdomains, IsVpcPeered,
        PeerVpc, UnpeerVpc,
    ],
    context("resourceName") => [GetAutoSnapshots, GetOperationsForResource, GetSetupHistory],
    context("bucketName, metricName, startTime, endTime, period, statistics, unit") => [
        GetBucketMetricData,
    ],
    context("serviceName") => [GetContainerImages],
    deny(DenyReason::Content) => [GetContainerLog, GetRelationalDatabaseLogEvents],
    context("serviceName, metricName, startTime, endTime, period, statistics") => [
        GetContainerServiceMetricData,
    ],
    context("resourceName, startTime, endTime") => [GetCostEstimate],
    context("distributionName, metricName, startTime, endTime, period, unit, statistics") => [
        GetDistributionMetricData,
    ],
    context("instanceName") => [GetInstancePortStates, GetInstanceState],
    context("instanceName, metricName, period, startTime, endTime, unit, statistics") => [
        GetInstanceMetricData,
    ],
    context("keyPairName") => [GetKeyPair],
    context("loadBalancerName") => [GetLoadBalancerTlsCertificates],
    context("loadBalancerName, metricName, period, startTime, endTime, unit, statistics") => [
        GetLoadBalancerMetricData,
    ],
    context("operationId") => [GetOperation],
    context("relationalDatabaseName") => [
        GetRelationalDatabaseEvents, GetRelationalDatabaseLogStreams,
        GetRelationalDatabaseParameters,
    ],
    context("relationalDatabaseName, metricName, period, startTime, endTime, unit, statistics") => [
        GetRelationalDatabaseMetricData,
    ],
    context("portInfo, instanceName") => [OpenInstancePublicPorts],
    context("alarmName, state") => [TestAlarm],
};

#[path = "lightsail_resources.rs"]
mod resources;
use resources::RESOURCES;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("lightsail", GROUPS, RESOURCES)?;
    exclude_members(
        &mut service,
        "GetContainerServices",
        &[
            "containerServices.currentDeployment.containers",
            "containerServices.nextDeployment.containers",
        ],
    )?;
    exclude_members(
        &mut service,
        "GetContainerServiceDeployments",
        &["deployments.containers"],
    )?;
    Ok(service)
}
