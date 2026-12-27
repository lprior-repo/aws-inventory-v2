use super::super::policy::{Id, Input, Resource};

pub(super) const RESOURCES: &[Resource] = &[
    inventory!(Region "GetInstances", "instances", Id::Arn("arn"), Page,
        &[
            "arn", "name", "resourceType", "blueprintId", "blueprintName", "bundleId",
            "ipAddressType", "username", "sshKeyName",
        ], tags: "tags"),
    inventory!(Region "GetDisks", "disks", Id::Arn("arn"), Page,
        &["arn", "name", "resourceType", "state", "attachmentState", "autoMountStatus"], tags: "tags"),
    inventory!(Region "GetDiskSnapshots", "diskSnapshots", Id::Arn("arn"), Page,
        &[
            "arn", "name", "resourceType", "state", "fromDiskName", "fromDiskArn",
            "fromInstanceName", "fromInstanceArn",
        ], tags: "tags"),
    inventory!(Region "GetInstanceSnapshots", "instanceSnapshots", Id::Arn("arn"), Page,
        &[
            "arn", "name", "resourceType", "state", "fromInstanceName", "fromInstanceArn",
            "fromBlueprintId", "fromBundleId",
        ], tags: "tags"),
    inventory!(Region "GetLoadBalancers", "loadBalancers", Id::Arn("arn"), Page,
        &["arn", "name", "resourceType", "dnsName", "state", "ipAddressType", "tlsPolicyName"], tags: "tags"),
    inventory!(Region "GetRelationalDatabaseSnapshots", "relationalDatabaseSnapshots", Id::Arn("arn"), Page,
        &[
            "arn", "name", "resourceType", "state", "fromRelationalDatabaseName",
            "fromRelationalDatabaseArn", "fromRelationalDatabaseBundleId",
            "fromRelationalDatabaseBlueprintId",
        ], tags: "tags"),
    inventory!(Region "GetStaticIps", "staticIps", Id::Arn("arn"), Page,
        &["arn", "name", "resourceType"]),
    inventory!(Account "GetDomains", "domains", Id::Arn("arn"), Page,
        &["arn", "name", "resourceType"], tags: "tags"),
    inventory!(Region "GetDistributions", "distributions", Id::Arn("arn"), Page,
        &[
            "arn", "name", "resourceType", "status", "domainName", "bundleId", "certificateName",
            "ipAddressType",
        ], tags: "tags"),
    inventory!(Region "GetBuckets", "buckets", Id::Arn("arn"), Page,
        &["arn", "resourceType", "bundleId", "name"], tags: "tags"),
    Resource {
        fixed: &[Input::Boolean("includeCertificateDetails", false)],
        ..inventory!(Region "GetCertificates", "certificates", Id::Arn("certificateArn"), Page,
            &["certificateArn", "certificateName", "domainName"], tags: "tags")
    },
    inventory!(Region "GetAlarms", "alarms", Id::Arn("arn"), Page,
        &["arn", "name", "resourceType", "metricName", "state"], tags: "tags"),
    Resource {
        bindings: &[("diskName", "GetDisks", "name")],
        ..inventory!(Region "GetDisk", "disk", Id::Arn("arn"), None,
            &["arn", "name", "resourceType", "state", "attachmentState", "autoMountStatus"], tags: "tags")
    },
    Resource {
        bindings: &[("diskSnapshotName", "GetDiskSnapshots", "name")],
        ..inventory!(Region "GetDiskSnapshot", "diskSnapshot", Id::Arn("arn"), None,
            &[
                "arn", "name", "resourceType", "state", "fromDiskName", "fromDiskArn",
                "fromInstanceName", "fromInstanceArn",
            ], tags: "tags")
    },
    Resource {
        bindings: &[("domainName", "GetDomains", "name")],
        ..inventory!(Account "GetDomain", "domain", Id::Arn("arn"), None,
            &["arn", "name", "resourceType"], tags: "tags")
    },
    Resource {
        bindings: &[("instanceName", "GetInstances", "name")],
        ..inventory!(Region "GetInstance", "instance", Id::Arn("arn"), None,
            &[
                "arn", "name", "resourceType", "blueprintId", "blueprintName", "bundleId",
                "ipAddressType", "username", "sshKeyName",
            ], tags: "tags")
    },
    Resource {
        bindings: &[("instanceSnapshotName", "GetInstanceSnapshots", "name")],
        ..inventory!(Region "GetInstanceSnapshot", "instanceSnapshot", Id::Arn("arn"), None,
            &[
                "arn", "name", "resourceType", "state", "fromInstanceName", "fromInstanceArn",
                "fromBlueprintId", "fromBundleId",
            ], tags: "tags")
    },
    Resource {
        bindings: &[("loadBalancerName", "GetLoadBalancers", "name")],
        ..inventory!(Region "GetLoadBalancer", "loadBalancer", Id::Arn("arn"), None,
            &["arn", "name", "resourceType", "dnsName", "state", "ipAddressType", "tlsPolicyName"], tags: "tags")
    },
    Resource {
        bindings: &[(
            "relationalDatabaseSnapshotName",
            "GetRelationalDatabaseSnapshots",
            "name",
        )],
        ..inventory!(Region "GetRelationalDatabaseSnapshot", "relationalDatabaseSnapshot", Id::Arn("arn"), None,
            &[
                "arn", "name", "resourceType", "state", "fromRelationalDatabaseName",
                "fromRelationalDatabaseArn", "fromRelationalDatabaseBundleId",
                "fromRelationalDatabaseBlueprintId",
            ], tags: "tags")
    },
    Resource {
        bindings: &[("staticIpName", "GetStaticIps", "name")],
        ..inventory!(Region "GetStaticIp", "staticIp", Id::Arn("arn"), None,
            &["arn", "name", "resourceType"])
    },
    inventory!(Region "GetContainerServices", "containerServices", Id::Arn("arn"), None,
        &["containerServiceName", "state", "power", "scale", "url", "createdAt"], tags: "tags"),
    Resource {
        bindings: &[(
            "serviceName",
            "GetContainerServices",
            "containerServiceName",
        )],
        ..inventory!(Region "GetContainerServiceDeployments", "deployments", Id::Correlated(&["serviceName"], &["version"]), None,
            &["version", "state", "createdAt"])
    },
];
