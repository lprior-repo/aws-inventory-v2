use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "servicediscovery" => {
        "ListServices" => "AWS::ServiceDiscovery::Service",
        "ListOperations" => "AWS::ApiOnly::ServiceDiscoveryOperation",
    },
    "ses" => {
        "ListConfigurationSets" => "AWS::SES::ConfigurationSet",
        "ListIdentities" => "AWS::SES::EmailIdentity",
        "ListReceiptRuleSets" => "AWS::SES::ReceiptRuleSet",
        "ListTemplates" => "AWS::SES::Template",
        "ListReceiptFilters" => "AWS::SES::ReceiptFilter",
        "ListCustomVerificationEmailTemplates" => "AWS::ApiOnly::SESCustomVerificationEmailTemplate",
    },
    "sesv2" => {
        "ListConfigurationSets" => "AWS::SES::ConfigurationSet",
        "ListContactLists" => "AWS::SES::ContactList",
        "ListDedicatedIpPools" => "AWS::SES::DedicatedIpPool",
        "ListEmailIdentities" => "AWS::SES::EmailIdentity",
        "ListEmailTemplates" => "AWS::SES::Template",
        "ListMultiRegionEndpoints" => "AWS::SES::MultiRegionEndpoint",
        "ListTenants" => "AWS::SES::Tenant",
        "GetDedicatedIps" => "AWS::ApiOnly::SESDedicatedIp",
        "ListExportJobs" => "AWS::ApiOnly::SESExportJob",
        "ListImportJobs" => "AWS::ApiOnly::SESImportJob",
        "ListReputationEntities" => "AWS::ApiOnly::SESReputationEntity",
        "ListCustomVerificationEmailTemplates" => "AWS::ApiOnly::SESCustomVerificationEmailTemplate",
    },
];
