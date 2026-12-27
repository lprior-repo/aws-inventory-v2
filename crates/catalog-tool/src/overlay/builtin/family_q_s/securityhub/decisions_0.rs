service_decisions! {
    defer {
        DescribeOrganizationConfiguration => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AutoEnable, MemberAccountLimitReached, AutoEnableStandards, OrganizationConfiguration. Pinned request/ownership contract: Returns information about the way your organization is configured in Security Hub CSPM. Only the Security Hub CSPM administrator account can invoke this operation.",
        DescribeSecurityHubV2 => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members HubV2Arn, SubscribedAt, Features. Pinned request/ownership contract: Returns details about the service resource in your account.",
    }
    deny {
        Mutating => [
            AcceptAdministratorInvitation, AcceptInvitation, BatchDeleteAutomationRules,
            BatchDisableStandards, BatchEnableStandards, BatchImportFindings,
            BatchUpdateAutomationRules, BatchUpdateFindings, BatchUpdateFindingsV2,
            BatchUpdateStandardsControlAssociations, CancelExportJobV2, CreateActionTarget,
            CreateAggregatorV2, CreateAutomationRule, CreateAutomationRuleV2,
            CreateConfigurationPolicy, CreateConnector, CreateConnectorV2, CreateFindingAggregator,
            CreateInsight, CreateMembers, CreateTicketV2, DeclineInvitations, DeleteActionTarget,
            DeleteAggregatorV2, DeleteAutomationRuleV2, DeleteConfigurationPolicy, DeleteConnector,
            DeleteConnectorV2, DeleteFindingAggregator, DeleteInsight, DeleteInvitations,
            DeleteMembers, DisableImportFindingsForProduct, DisableOrganizationAdminAccount,
            DisableSecurityHub, DisableSecurityHubFeatureV2, DisableSecurityHubV2,
            DisassociateFromAdministratorAccount, DisassociateFromMasterAccount,
            DisassociateMembers, EnableImportFindingsForProduct, EnableOrganizationAdminAccount,
            EnableSecurityHub, EnableSecurityHubFeatureV2,
        ],
        ReferenceData => [DescribeProducts, DescribeProductsV2, DescribeStandards],
    }
}
