use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "accessanalyzer",
        "GetAnalyzer",
        "AWS::AccessAnalyzer::Analyzer",
    ),
    operation(
        "accessanalyzer",
        "ListAnalyzers",
        "AWS::AccessAnalyzer::Analyzer",
    ),
    operation(
        "accessanalyzer",
        "ListArchiveRules",
        "AWS::AccessAnalyzer::ArchiveRule",
    ),
    operation(
        "accessanalyzer",
        "GetArchiveRule",
        "AWS::AccessAnalyzer::ArchiveRule",
    ),
    operation(
        "account-access",
        "ListApplications",
        "AWS::ApiOnly::AccountAccessApplication",
    ),
    operation(
        "account",
        "GetAccountInformation",
        "AWS::ApiOnly::AccountAccountInformation",
    ),
    operation(
        "account",
        "GetGovCloudAccountInformation",
        "AWS::ApiOnly::AccountGovCloudAccount",
    ),
    operation("account", "ListRegions", "AWS::ApiOnly::AccountRegion"),
    operation(
        "acm-pca",
        "DescribeCertificateAuthority",
        "AWS::ACMPCA::CertificateAuthority",
    ),
    operation(
        "acm-pca",
        "ListCertificateAuthorities",
        "AWS::ACMPCA::CertificateAuthority",
    ),
    operation(
        "acm",
        "DescribeCertificate",
        "AWS::CertificateManager::Certificate",
    ),
    operation(
        "acm",
        "ListAcmeDomainValidations",
        "AWS::ApiOnly::ACMAcmeDomainValidation",
    ),
    operation("acm", "ListAcmeEndpoints", "AWS::ApiOnly::ACMAcmeEndpoint"),
    operation(
        "acm",
        "ListAcmeExternalAccountBindings",
        "AWS::ApiOnly::ACMAcmeExternalAccountBinding",
    ),
    operation(
        "acm",
        "ListCertificates",
        "AWS::CertificateManager::Certificate",
    ),
    operation(
        "agent-registry-control",
        "ListRegistries",
        "AWS::ApiOnly::AgentRegistryRegistry",
    ),
    operation(
        "agent-registry-control",
        "GetPublisher",
        "AWS::ApiOnly::AgentRegistryControlPublisher",
    ),
    operation(
        "agent-registry-control",
        "ListPublisherAssociations",
        "AWS::ApiOnly::AgentRegistryControlPublisherAssociation",
    ),
    operation(
        "agent-registry-control",
        "ListPublishers",
        "AWS::ApiOnly::AgentRegistryControlPublisher",
    ),
    operation(
        "aiops",
        "GetInvestigationGroup",
        "AWS::AIOps::InvestigationGroup",
    ),
    operation(
        "aiops",
        "ListInvestigationGroups",
        "AWS::AIOps::InvestigationGroup",
    ),
    operation("amp", "DescribeScraper", "AWS::APS::Scraper"),
    operation("amp", "DescribeWorkspace", "AWS::APS::Workspace"),
    operation("amp", "ListScrapers", "AWS::APS::Scraper"),
    operation("amp", "ListWorkspaces", "AWS::APS::Workspace"),
];
