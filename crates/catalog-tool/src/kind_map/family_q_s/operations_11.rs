use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "servicediscovery",
        "ListServices",
        "AWS::ServiceDiscovery::Service",
    ),
    operation(
        "servicediscovery",
        "ListOperations",
        "AWS::ApiOnly::ServiceDiscoveryOperation",
    ),
    operation("ses", "ListConfigurationSets", "AWS::SES::ConfigurationSet"),
    operation("ses", "ListIdentities", "AWS::SES::EmailIdentity"),
    operation("ses", "ListReceiptRuleSets", "AWS::SES::ReceiptRuleSet"),
    operation("ses", "ListTemplates", "AWS::SES::Template"),
    operation("ses", "ListReceiptFilters", "AWS::SES::ReceiptFilter"),
    operation(
        "ses",
        "ListCustomVerificationEmailTemplates",
        "AWS::ApiOnly::SESCustomVerificationEmailTemplate",
    ),
    operation(
        "sesv2",
        "ListConfigurationSets",
        "AWS::SES::ConfigurationSet",
    ),
    operation("sesv2", "ListContactLists", "AWS::SES::ContactList"),
    operation("sesv2", "ListDedicatedIpPools", "AWS::SES::DedicatedIpPool"),
    operation("sesv2", "ListEmailIdentities", "AWS::SES::EmailIdentity"),
    operation("sesv2", "ListEmailTemplates", "AWS::SES::Template"),
    operation(
        "sesv2",
        "ListMultiRegionEndpoints",
        "AWS::SES::MultiRegionEndpoint",
    ),
    operation("sesv2", "ListTenants", "AWS::SES::Tenant"),
    operation("sesv2", "GetDedicatedIps", "AWS::ApiOnly::SESDedicatedIp"),
    operation("sesv2", "ListExportJobs", "AWS::ApiOnly::SESExportJob"),
    operation("sesv2", "ListImportJobs", "AWS::ApiOnly::SESImportJob"),
    operation(
        "sesv2",
        "ListReputationEntities",
        "AWS::ApiOnly::SESReputationEntity",
    ),
    operation(
        "sesv2",
        "ListCustomVerificationEmailTemplates",
        "AWS::ApiOnly::SESCustomVerificationEmailTemplate",
    ),
];
