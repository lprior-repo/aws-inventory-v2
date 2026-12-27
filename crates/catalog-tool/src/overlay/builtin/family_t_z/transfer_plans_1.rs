use super::rows::{BindingSpec, NEXT, Row};

pub(super) const ROWS: &[Row] = plans! {
    DescribeAgreement => "Agreement", Arn("Arn"),
        &[
            "Arn", "AgreementId", "ServerId", "LocalProfileId", "PartnerProfileId", "Description",
            "Status", "BaseDirectory", "AccessRole", "PreserveFilename", "EnforceMessageSigning",
        ], tags: Some("Tags"),
        bindings: &[BindingSpec::same("AgreementId", "ListAgreements"), BindingSpec::same("ServerId", "ListAgreements")];
    DescribeCertificate => "Certificate", Arn("Arn"),
        &[
            "Arn", "CertificateId", "Usage", "Status", "Certificate", "CertificateChain", "Serial",
            "Type", "Description",
        ], tags: Some("Tags"), bindings: &[BindingSpec::same("CertificateId", "ListCertificates")];
    DescribeConnector => "Connector", Arn("Arn"),
        &[
            "Arn", "ConnectorId", "Url", "AccessRole", "LoggingRole", "SecurityPolicyName",
            "EgressType", "ErrorMessage", "Status", "IpAddressType",
        ], tags: Some("Tags"), bindings: &[BindingSpec::same("ConnectorId", "ListConnectors")];
    DescribeProfile => "Profile", Arn("Arn"), &["Arn", "ProfileId", "ProfileType", "As2Id"],
        tags: Some("Tags"), bindings: &[BindingSpec::same("ProfileId", "ListProfiles")];
    DescribeServer => "Server", Arn("Arn"),
        &[
            "Arn", "Certificate", "Domain", "EndpointType", "HostKeyFingerprint",
            "IdentityProviderType", "LoggingRole", "PostAuthenticationLoginBanner",
            "PreAuthenticationLoginBanner", "SecurityPolicyName", "ServerId", "State", "UserCount",
            "IpAddressType",
        ], tags: Some("Tags"), bindings: &[BindingSpec::same("ServerId", "ListServers")];
    DescribeWebApp => "WebApp", Arn("Arn"),
        &["Arn", "WebAppId", "AccessEndpoint", "WebAppEndpoint", "WebAppEndpointPolicy", "EndpointType"],
        tags: Some("Tags"), bindings: &[BindingSpec::same("WebAppId", "ListWebApps")];
    DescribeWorkflow => "Workflow", Arn("Arn"), &["Arn", "Description", "WorkflowId"], tags: Some("Tags"),
        bindings: &[BindingSpec::same("WorkflowId", "ListWorkflows")];
    ListAgreements => "Agreements", Arn("Arn"),
        &["Arn", "AgreementId", "Description", "Status", "ServerId", "LocalProfileId", "PartnerProfileId"],
        tokens: NEXT, page_size: Some(100), bindings: &[BindingSpec::same("ServerId", "ListServers")];
    ListCertificates => "Certificates", Arn("Arn"),
        &["Arn", "CertificateId", "Usage", "Status", "Type", "Description"], tokens: NEXT,
        page_size: Some(100);
    ListConnectors => "Connectors", Arn("Arn"), &["Arn", "ConnectorId", "Url"], tokens: NEXT,
        page_size: Some(100);
    ListHostKeys => "HostKeys", Arn("Arn"),
        &["Arn", "HostKeyId", "Fingerprint", "Description", "Type", "StorageType", "SecretId"],
        tokens: NEXT, bindings: &[BindingSpec::same("ServerId", "ListServers")];
};
