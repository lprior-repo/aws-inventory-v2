use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "accessanalyzer" => {
        "GetAnalyzer" => "AWS::AccessAnalyzer::Analyzer",
        "ListAnalyzers" => "AWS::AccessAnalyzer::Analyzer",
        "ListArchiveRules" => "AWS::AccessAnalyzer::ArchiveRule",
        "GetArchiveRule" => "AWS::AccessAnalyzer::ArchiveRule",
    },
    "account-access" => {
        "ListApplications" => "AWS::ApiOnly::AccountAccessApplication",
    },
    "account" => {
        "GetAccountInformation" => "AWS::ApiOnly::AccountAccountInformation",
        "GetGovCloudAccountInformation" => "AWS::ApiOnly::AccountGovCloudAccount",
        "ListRegions" => "AWS::ApiOnly::AccountRegion",
    },
    "acm-pca" => {
        "DescribeCertificateAuthority" => "AWS::ACMPCA::CertificateAuthority",
        "ListCertificateAuthorities" => "AWS::ACMPCA::CertificateAuthority",
    },
    "acm" => {
        "DescribeCertificate" => "AWS::CertificateManager::Certificate",
        "ListAcmeDomainValidations" => "AWS::ApiOnly::ACMAcmeDomainValidation",
        "ListAcmeEndpoints" => "AWS::ApiOnly::ACMAcmeEndpoint",
        "ListAcmeExternalAccountBindings" => "AWS::ApiOnly::ACMAcmeExternalAccountBinding",
        "ListCertificates" => "AWS::CertificateManager::Certificate",
    },
    "agent-registry-control" => {
        "ListRegistries" => "AWS::ApiOnly::AgentRegistryRegistry",
        "GetPublisher" => "AWS::ApiOnly::AgentRegistryControlPublisher",
        "ListPublisherAssociations" => "AWS::ApiOnly::AgentRegistryControlPublisherAssociation",
        "ListPublishers" => "AWS::ApiOnly::AgentRegistryControlPublisher",
    },
    "aiops" => {
        "GetInvestigationGroup" => "AWS::AIOps::InvestigationGroup",
        "ListInvestigationGroups" => "AWS::AIOps::InvestigationGroup",
    },
    "amp" => {
        "DescribeScraper" => "AWS::APS::Scraper",
        "DescribeWorkspace" => "AWS::APS::Workspace",
        "ListScrapers" => "AWS::APS::Scraper",
        "ListWorkspaces" => "AWS::APS::Workspace",
    },
];
