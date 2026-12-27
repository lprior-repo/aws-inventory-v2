use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "transfer",
        super::rows::compiled_all(&[super::transfer_plans_1::ROWS, super::transfer_plans_2::ROWS])?,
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
