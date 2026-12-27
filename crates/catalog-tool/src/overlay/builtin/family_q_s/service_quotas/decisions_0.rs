service_decisions! {
    defer {
        GetAssociationForServiceQuotaTemplate => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members ServiceQuotaTemplateAssociationStatus. Pinned request/ownership contract: Retrieves the status of the association for the quota request template.",
        GetAutoManagementConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members OptInLevel, OptInType, NotificationArn, OptInStatus, ExclusionList. Pinned request/ownership contract: Retrieves information about your Service Quotas Automatic Management configuration. Automatic Management monitors your Service Quotas utilization and notifies you before you run out of your allocated quotas.",
        ListServiceQuotaIncreaseRequestsInTemplate => "Template rows include AwsRegion and global quota flag. A single local request scope cannot represent all template target Regions without per-item scope dispatch.",
    }
    deny {
        Mutating => [
            AssociateServiceQuotaTemplate, CreateSupportCase,
            DeleteServiceQuotaIncreaseRequestFromTemplate, DisassociateServiceQuotaTemplate,
            PutServiceQuotaIncreaseRequestIntoTemplate, RequestServiceQuotaIncrease,
            StartAutoManagement, StartQuotaUtilizationReport, StopAutoManagement, TagResource,
            UntagResource, UpdateAutoManagement,
        ],
        ReferenceData => [ListServices],
    }
}
