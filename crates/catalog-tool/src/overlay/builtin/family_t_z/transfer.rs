use super::{Policy, reviewed, transfer_plans_1, transfer_plans_2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "transfer",
        transfer_plans_1::plans()?
            .into_iter()
            .chain(transfer_plans_2::plans()?)
            .collect(),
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
