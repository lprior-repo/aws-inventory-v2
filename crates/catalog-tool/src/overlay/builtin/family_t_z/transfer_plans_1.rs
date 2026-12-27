use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "DescribeAgreement",
        "Agreement",
        "Arn",
        None,
        &[
            "Arn",
            "AgreementId",
            "ServerId",
            "LocalProfileId",
            "PartnerProfileId",
            "Description",
            "Status",
            "BaseDirectory",
            "AccessRole",
            "PreserveFilename",
            "EnforceMessageSigning",
        ],
    )
    .tags("Tags")
    .bind(&[
        BindingSpec::From("AgreementId", "ListAgreements", "AgreementId"),
        BindingSpec::From("ServerId", "ListAgreements", "ServerId"),
    ]),
    Row::arn(
        "DescribeCertificate",
        "Certificate",
        "Arn",
        None,
        &[
            "Arn",
            "CertificateId",
            "Usage",
            "Status",
            "Certificate",
            "CertificateChain",
            "Serial",
            "Type",
            "Description",
        ],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From(
        "CertificateId",
        "ListCertificates",
        "CertificateId",
    )]),
    Row::arn(
        "DescribeConnector",
        "Connector",
        "Arn",
        None,
        &[
            "Arn",
            "ConnectorId",
            "Url",
            "AccessRole",
            "LoggingRole",
            "SecurityPolicyName",
            "EgressType",
            "ErrorMessage",
            "Status",
            "IpAddressType",
        ],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From(
        "ConnectorId",
        "ListConnectors",
        "ConnectorId",
    )]),
    Row::arn(
        "DescribeProfile",
        "Profile",
        "Arn",
        None,
        &["Arn", "ProfileId", "ProfileType", "As2Id"],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From("ProfileId", "ListProfiles", "ProfileId")]),
    Row::arn(
        "DescribeServer",
        "Server",
        "Arn",
        None,
        &[
            "Arn",
            "Certificate",
            "Domain",
            "EndpointType",
            "HostKeyFingerprint",
            "IdentityProviderType",
            "LoggingRole",
            "PostAuthenticationLoginBanner",
            "PreAuthenticationLoginBanner",
            "SecurityPolicyName",
            "ServerId",
            "State",
            "UserCount",
            "IpAddressType",
        ],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From("ServerId", "ListServers", "ServerId")]),
    Row::arn(
        "DescribeWebApp",
        "WebApp",
        "Arn",
        None,
        &[
            "Arn",
            "WebAppId",
            "AccessEndpoint",
            "WebAppEndpoint",
            "WebAppEndpointPolicy",
            "EndpointType",
        ],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From("WebAppId", "ListWebApps", "WebAppId")]),
    Row::arn(
        "DescribeWorkflow",
        "Workflow",
        "Arn",
        None,
        &["Arn", "Description", "WorkflowId"],
    )
    .tags("Tags")
    .bind(&[BindingSpec::From(
        "WorkflowId",
        "ListWorkflows",
        "WorkflowId",
    )]),
    Row::arn(
        "ListAgreements",
        "Agreements",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Arn",
            "AgreementId",
            "Description",
            "Status",
            "ServerId",
            "LocalProfileId",
            "PartnerProfileId",
        ],
    )
    .bind(&[BindingSpec::From("ServerId", "ListServers", "ServerId")])
    .page(100),
    Row::arn(
        "ListCertificates",
        "Certificates",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Arn",
            "CertificateId",
            "Usage",
            "Status",
            "Type",
            "Description",
        ],
    )
    .page(100),
    Row::arn(
        "ListConnectors",
        "Connectors",
        "Arn",
        Some(("NextToken", "NextToken")),
        &["Arn", "ConnectorId", "Url"],
    )
    .page(100),
    Row::arn(
        "ListHostKeys",
        "HostKeys",
        "Arn",
        Some(("NextToken", "NextToken")),
        &[
            "Arn",
            "HostKeyId",
            "Fingerprint",
            "Description",
            "Type",
            "StorageType",
            "SecretId",
        ],
    )
    .bind(&[BindingSpec::From("ServerId", "ListServers", "ServerId")]),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
