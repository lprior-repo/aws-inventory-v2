use super::policy;
use crate::overlay::{
    Identity, IdentityField, MemberPath, NameError, OperationOverlay, OverlayClass,
};

reviewed_service! {
    "guardduty", vec![
        regional!(ListDetectors => "DetectorIds", key("$"), policy::NEXT)?,
        regional!(ListMalwareProtectionPlans => "MalwareProtectionPlans", key(
            "MalwareProtectionPlanId"
        ), policy::NEXT)?,
        regional!(ListCustomDetectionRuleAssociations => "RuleAssociations", key(
            "AssociationId", "Arn", "RuleId", "Mode", "CreatedAt", "UpdatedAt", "ExpiresAt"
        ), policy::NEXT)?,
        regional!(ListCustomDetectionRules => "Rules", arn(
            "Arn", "RuleId", "Name", "Severity", "DataSource", "Tactic", "Technique", "Service",
            "Language", "CreatedAt", "UpdatedAt"
        ), policy::NEXT)?,
        ("ListFilters", detector_child("FilterNames", "$")?),
        (
            "ListPublishingDestinations",
            detector_child("Destinations", "DestinationId")?,
        ),
        ("ListIPSets", inherited_sets()),
        ("ListThreatIntelSets", inherited_sets()),
        ("ListThreatEntitySets", inherited_sets()),
        ("ListTrustedEntitySets", inherited_sets()),
    ];
    defer "Custom detection rules and their account-owned associations are callable inventory. DescribeMalwareScans and ListMalwareScans return scan history; ListCoverage reports heterogeneous-resource coverage, not owned resources. ListCustomDetectionRuleOrgConfigurations is organization-level configuration, not an account resource. ListFindings and ListInvestigations are security content; ListInvitations, ListMembers and ListOrganizationAdminAccounts are account relationships. Threat/IP/entity set ownership must not be inferred from a member detector." => [
        DescribeMalwareScans DescribeOrganizationConfiguration DescribePublishingDestination
        GetAdministratorAccount GetCoverageStatistics GetCustomDetectionRule
        GetCustomDetectionRuleAssociation GetCustomDetectionRuleOrgConfiguration GetDetector GetFilter
        GetFindingsStatistics GetIPSet GetInvitationsCount GetMalwareProtectionPlan GetMalwareScan
        GetMalwareScanSettings GetMasterAccount GetMemberDetectors GetMembers GetOrganizationStatistics
        GetRemainingFreeTrialDays GetThreatEntitySet GetThreatIntelSet GetTrustedEntitySet
        GetUsageStatistics ListCoverage ListCustomDetectionRuleOrgConfigurations ListFindings
        ListInvestigations ListInvitations ListMalwareScans ListMembers ListOrganizationAdminAccounts
        ListTagsForResource
    ];
    Mutating => [
        AcceptAdministratorInvitation AcceptInvitation ArchiveFindings
        CreateCustomDetectionRuleAssociation CreateCustomDetectionRuleOrgConfiguration CreateDetector
        CreateFilter CreateIPSet CreateInvestigation CreateMalwareProtectionPlan CreateMembers
        CreatePublishingDestination CreateSampleFindings CreateThreatEntitySet CreateThreatIntelSet
        CreateTrustedEntitySet DeclineInvitations DeleteCustomDetectionRuleAssociation
        DeleteCustomDetectionRuleOrgConfiguration DeleteDetector DeleteFilter DeleteIPSet
        DeleteInvitations DeleteMalwareProtectionPlan DeleteMembers DeletePublishingDestination
        DeleteThreatEntitySet DeleteThreatIntelSet DeleteTrustedEntitySet
        DisableOrganizationAdminAccount DisassociateFromAdministratorAccount
        DisassociateFromMasterAccount DisassociateMembers EnableOrganizationAdminAccount InviteMembers
        SendObjectMalwareScan StartMalwareScan StartMonitoringMembers StopMonitoringMembers TagResource
        UnarchiveFindings UntagResource UpdateCustomDetectionRuleAssociation
        UpdateCustomDetectionRuleOrgConfiguration UpdateDetector UpdateFilter UpdateFindingsFeedback
        UpdateIPSet UpdateMalwareProtectionPlan UpdateMalwareScanSettings UpdateMemberDetectors
        UpdateOrganizationConfiguration UpdatePublishingDestination UpdateThreatEntitySet
        UpdateThreatIntelSet UpdateTrustedEntitySet
    ];
    Content => [GetFindings GetInvestigation ListInvestigationRecords];
}

fn detector_child(items: &str, id: &str) -> Result<OperationOverlay, NameError> {
    let identity = Identity::CorrelatedKey(vec![
        IdentityField::Request(MemberPath::new("DetectorId")?),
        IdentityField::Selected(MemberPath::selected(id)?),
    ]);
    policy::bound_listing(
        items,
        identity,
        policy::NEXT,
        "DetectorId",
        "ListDetectors",
        "$",
        &[id],
    )
}

fn inherited_sets() -> OperationOverlay {
    OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("Pinned ListIPSets/ListThreatIntelSets/ListThreatEntitySets/ListTrustedEntitySets return administrator-owned IDs when called by a member. Responses contain no owner account or owning detector. GetAdministratorAccount does not provide the administrator detector ID and includes an invitation validation value. The member DetectorId cannot establish canonical set ownership; no local-account ARN or owned-resource row may be synthesized from these inherited references.".to_owned()),
        ..super::super::empty()
    }
}
