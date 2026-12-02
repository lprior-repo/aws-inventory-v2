use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "securityhub" => {
        "ListEnabledProductsForImport" => "AWS::SecurityHub::ProductSubscription",
        "DescribeHub" => "AWS::SecurityHub::Hub",
        "GetInsights" => "AWS::SecurityHub::Insight",
        "ListAggregatorsV2" => "AWS::ApiOnly::SecurityHubAggregator",
        "ListConnectors" => "AWS::ApiOnly::SecurityHubConnector",
        "ListConnectorsV2" => "AWS::ApiOnly::SecurityHubConnector",
        "ListAutomationRulesV2" => "AWS::ApiOnly::SecurityHubAutomationRuleV2",
        "ListExportJobsV2" => "AWS::ApiOnly::SecurityHubExportJob",
        "ListFreeTrialStatusesV2" => "AWS::ApiOnly::SecurityHubAccountFreeTrialStatus",
        "ListInvitations" => "AWS::ApiOnly::SecurityHubInvitation",
        "ListOrganizationAdminAccounts" => "AWS::ApiOnly::SecurityHubOrganizationAdministrator",
    },
    "securitylake" => {
        "ListSubscribers" => "AWS::SecurityLake::Subscriber",
    },
    "serverlessapplicationrepository" => {
        "ListApplications" => "AWS::ApiOnly::ServerlessApplication",
    },
    "service-catalog" => {
        "ListPortfolios" => "AWS::ServiceCatalog::Portfolio",
        "ListTagOptions" => "AWS::ServiceCatalog::TagOption",
        "ListServiceActions" => "AWS::ServiceCatalog::ServiceAction",
        "ListProvisionedProductPlans" => "AWS::ApiOnly::ServiceCatalogProvisionedProductPlan",
    },
    "service-catalog-appregistry" => {
        "ListApplications" => "AWS::ServiceCatalogAppRegistry::Application",
        "ListAttributeGroups" => "AWS::ServiceCatalogAppRegistry::AttributeGroup",
    },
    "service-quotas" => {
        "ListRequestedServiceQuotaChangeHistory" => "AWS::ApiOnly::ServiceQuotaChangeRequest",
    },
];
