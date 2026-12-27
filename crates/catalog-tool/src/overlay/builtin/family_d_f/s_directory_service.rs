use super::support::{inventory_rows, kkey, next_token, page, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "directory-service",
        inventory_rows! {
            "DescribeDirectories" => listed("DirectoryDescriptions", kkey(&["DirectoryId"]),
                next_token(), &["DirectoryId", "Name", "Type", "Stage", "ShortName"])
                .exclude(&["DirectoryDescriptions.ShareNotes", "DirectoryDescriptions.RadiusSettings.SharedSecret", "DirectoryDescriptions.OwnerDirectoryDescription.RadiusSettings.SharedSecret"]),
            "DescribeSnapshots" => listed("Snapshots", kkey(&["SnapshotId"]), next_token(),
                &["SnapshotId", "DirectoryId", "Type", "Name", "Status"]),
            "DescribeTrusts" => listed("Trusts", kkey(&["TrustId"]), next_token(),
                &["TrustId", "DirectoryId", "RemoteDomainName", "TrustType", "TrustState", "StateLastUpdatedDateTime", "TrustStateReason"]),
            "ListADAssessments" => listed("Assessments", kkey(&["AssessmentId"]), next_token(),
                &["AssessmentId", "DirectoryId", "DnsName", "Status", "ReportType"]),
            "ListLogSubscriptions" => listed("LogSubscriptions", kkey(&["DirectoryId", "LogGroupName"]),
                next_token(), &["DirectoryId", "LogGroupName"]),
            "DescribeEventTopics" => listed("EventTopics", kkey(&["DirectoryId", "TopicName"]), page(),
                &["DirectoryId", "TopicName", "TopicArn", "Status"]),
        }?,
        &[super::s_directory_service_decisions_1::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    AcceptSharedDirectory, AddIpRoutes, AddRegion, AddTagsToResource, CancelSchemaExtension,
    ConnectDirectory, CreateAlias, CreateComputer, CreateConditionalForwarder, CreateDirectory,
    CreateHybridAD, CreateLogSubscription, CreateMicrosoftAD, CreateSnapshot, CreateTrust,
    DeleteADAssessment, DeleteConditionalForwarder, DeleteDirectory, DeleteLogSubscription,
    DeleteSnapshot, DeleteTrust, DeregisterCertificate, DeregisterEventTopic, DescribeADAssessment,
    DescribeCAEnrollmentPolicy, DescribeCertificate, DescribeClientAuthenticationSettings,
    DescribeConditionalForwarders, DescribeDirectoryDataAccess, DescribeDomainControllers,
    DescribeHybridADUpdate, DescribeLDAPSSettings, DescribeRegions, DescribeSettings,
    DescribeSharedDirectories, DescribeUpdateDirectory, DisableCAEnrollmentPolicy,
    DisableClientAuthentication, DisableDirectoryDataAccess, DisableLDAPS, DisableRadius,
    DisableSso, EnableCAEnrollmentPolicy, EnableClientAuthentication, EnableDirectoryDataAccess,
    EnableLDAPS, EnableRadius, EnableSso, GetSnapshotLimits, ListCertificates, ListIpRoutes,
    ListSchemaExtensions, ListTagsForResource, RegisterCertificate, RegisterEventTopic,
    RejectSharedDirectory, RemoveIpRoutes, RemoveRegion, RemoveTagsFromResource, ResetUserPassword,
    RestoreFromSnapshot, ShareDirectory, StartSchemaExtension, UnshareDirectory,
    UpdateConditionalForwarder, UpdateDirectorySetup, UpdateHybridAD,
    UpdateNumberOfDomainControllers, UpdateRadius, UpdateSettings, UpdateTrust, VerifyTrust,
}
