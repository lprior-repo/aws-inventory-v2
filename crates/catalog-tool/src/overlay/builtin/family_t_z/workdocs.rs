reviewed_service! {
    "workdocs", &[];
    Mutating => "AbortDocumentVersionUpload AddResourcePermissions CreateComment CreateCustomMetadata CreateFolder CreateLabels CreateNotificationSubscription CreateUser DeleteComment DeleteCustomMetadata DeleteDocument DeleteDocumentVersion DeleteFolder DeleteFolderContents DeleteLabels DeleteNotificationSubscription DeleteUser InitiateDocumentVersionUpload RemoveAllResourcePermissions RemoveResourcePermission RestoreDocumentVersions UpdateDocument UpdateDocumentVersion UpdateFolder UpdateUser";
    Content => "DescribeActivities DescribeComments DescribeDocumentVersions DescribeFolderContents GetDocument GetDocumentPath GetDocumentVersion GetFolderPath GetResources SearchResources";
    Custom("Administrative calls require an organization ID or user authentication token; this API has no account organization enumeration root.") => "ActivateUser DeactivateUser DescribeGroups DescribeNotificationSubscriptions DescribeResourcePermissions DescribeRootFolders DescribeUsers GetCurrentUser GetFolder";
}
