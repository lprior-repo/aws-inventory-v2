use super::{reviewed, transfer_plans_1, transfer_plans_2};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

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
                DenyReason::Mutating,
                &[
                    "CreateAccess",
                    "CreateAgreement",
                    "CreateConnector",
                    "CreateProfile",
                    "CreateServer",
                    "CreateUser",
                    "CreateWebApp",
                    "CreateWorkflow",
                    "DeleteAccess",
                    "DeleteAgreement",
                    "DeleteCertificate",
                    "DeleteConnector",
                    "DeleteHostKey",
                    "DeleteProfile",
                    "DeleteServer",
                    "DeleteSshPublicKey",
                    "DeleteUser",
                    "DeleteWebApp",
                    "DeleteWebAppCustomization",
                    "DeleteWorkflow",
                    "ImportCertificate",
                    "ImportHostKey",
                    "ImportSshPublicKey",
                    "SendWorkflowStepState",
                    "StartDirectoryListing",
                    "StartFileTransfer",
                    "StartRemoteDelete",
                    "StartRemoteMove",
                    "StartServer",
                    "StopServer",
                    "TagResource",
                    "UntagResource",
                    "UpdateAccess",
                    "UpdateAgreement",
                    "UpdateCertificate",
                    "UpdateConnector",
                    "UpdateHostKey",
                    "UpdateProfile",
                    "UpdateServer",
                    "UpdateUser",
                    "UpdateWebApp",
                    "UpdateWebAppCustomization",
                ],
            ),
            (
                DenyReason::ReferenceData,
                &["DescribeSecurityPolicy", "ListSecurityPolicies"],
            ),
            (DenyReason::Content, &["DescribeWebAppCustomization"]),
        ],
        &[
            (
                "Missing executable inventory binding for ServerId, ExternalId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeAccess"],
            ),
            (
                "Missing executable inventory binding for ExecutionId, WorkflowId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeExecution"],
            ),
            (
                "Missing executable inventory binding for ServerId, HostKeyId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeHostKey"],
            ),
            (
                "Missing executable inventory binding for ServerId, UserName: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["DescribeUser", "TestIdentityProvider"],
            ),
            (
                "Missing executable inventory binding for ServerId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ListAccesses"],
            ),
            (
                "Missing executable inventory binding for WorkflowId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ListExecutions"],
            ),
            (
                "Missing executable inventory binding for ConnectorId, TransferId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ListFileTransferResults"],
            ),
            (
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                &["ListTagsForResource"],
            ),
            (
                "Missing executable inventory binding for ConnectorId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["TestConnection"],
            ),
        ],
    )
}
