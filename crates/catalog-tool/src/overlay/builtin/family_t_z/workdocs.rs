use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workdocs",
        Vec::new(),
        &[
            (
                "AbortDocumentVersionUpload AddResourcePermissions CreateComment CreateCustomMetadata CreateFolder CreateLabels CreateNotificationSubscription CreateUser DeleteComment DeleteCustomMetadata DeleteDocument DeleteDocumentVersion DeleteFolder DeleteFolderContents DeleteLabels DeleteNotificationSubscription DeleteUser InitiateDocumentVersionUpload RemoveAllResourcePermissions RemoveResourcePermission RestoreDocumentVersions UpdateDocument UpdateDocumentVersion UpdateFolder UpdateUser",
                Policy::Mutating,
            ),
            (
                "DescribeActivities DescribeComments DescribeDocumentVersions DescribeFolderContents GetDocument GetDocumentPath GetDocumentVersion GetFolderPath GetResources SearchResources",
                Policy::Content,
            ),
            (
                "ActivateUser DeactivateUser DescribeGroups DescribeNotificationSubscriptions DescribeResourcePermissions DescribeRootFolders DescribeUsers GetCurrentUser GetFolder",
                Policy::Custom(
                    "Administrative calls require an organization ID or user authentication token; this API has no account organization enumeration root.",
                ),
            ),
        ],
    )
}
