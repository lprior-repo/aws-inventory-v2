use super::{Policy, reviewed, transfer_plans_1, transfer_plans_2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "transfer",
        vec![
            ("DescribeAgreement", transfer_plans_1::describe_agreement()?),
            (
                "DescribeCertificate",
                transfer_plans_1::describe_certificate()?,
            ),
            ("DescribeConnector", transfer_plans_1::describe_connector()?),
            ("DescribeProfile", transfer_plans_1::describe_profile()?),
            ("DescribeServer", transfer_plans_1::describe_server()?),
            ("DescribeWebApp", transfer_plans_1::describe_web_app()?),
            ("DescribeWorkflow", transfer_plans_1::describe_workflow()?),
            ("ListAgreements", transfer_plans_1::list_agreements()?),
            ("ListCertificates", transfer_plans_1::list_certificates()?),
            ("ListConnectors", transfer_plans_1::list_connectors()?),
            ("ListHostKeys", transfer_plans_1::list_host_keys()?),
            ("ListProfiles", transfer_plans_2::list_profiles()?),
            ("ListServers", transfer_plans_2::list_servers()?),
            ("ListUsers", transfer_plans_2::list_users()?),
            ("ListWebApps", transfer_plans_2::list_web_apps()?),
            ("ListWorkflows", transfer_plans_2::list_workflows()?),
        ],
        &[
            (
                "CreateAccess CreateAgreement CreateConnector CreateProfile CreateServer CreateUser CreateWebApp CreateWorkflow DeleteAccess DeleteAgreement DeleteCertificate DeleteConnector DeleteHostKey DeleteProfile DeleteServer DeleteSshPublicKey DeleteUser DeleteWebApp DeleteWebAppCustomization DeleteWorkflow ImportCertificate ImportHostKey ImportSshPublicKey SendWorkflowStepState StartDirectoryListing StartFileTransfer StartRemoteDelete StartRemoteMove StartServer StopServer TagResource UntagResource UpdateAccess UpdateAgreement UpdateCertificate UpdateConnector UpdateHostKey UpdateProfile UpdateServer UpdateUser UpdateWebApp UpdateWebAppCustomization",
                Policy::Mutating,
            ),
            (
                "DescribeSecurityPolicy ListSecurityPolicies",
                Policy::ReferenceData,
            ),
            ("DescribeWebAppCustomization", Policy::Content),
            ("DescribeAccess", Policy::Missing("ServerId, ExternalId")),
            (
                "DescribeExecution",
                Policy::Missing("ExecutionId, WorkflowId"),
            ),
            ("DescribeHostKey", Policy::Missing("ServerId, HostKeyId")),
            (
                "DescribeUser TestIdentityProvider",
                Policy::Missing("ServerId, UserName"),
            ),
            ("ListAccesses", Policy::Missing("ServerId")),
            ("ListExecutions", Policy::Missing("WorkflowId")),
            (
                "ListFileTransferResults",
                Policy::Missing("ConnectorId, TransferId"),
            ),
            ("ListTagsForResource", Policy::TagOnly),
            ("TestConnection", Policy::Missing("ConnectorId")),
        ],
    )
}
