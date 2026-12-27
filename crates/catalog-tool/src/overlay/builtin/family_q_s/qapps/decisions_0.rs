service_decisions! {
    defer {}
    deny {
        Mutating => [
            AssociateLibraryItemReview, AssociateQAppWithUser, BatchCreateCategory,
            BatchDeleteCategory, BatchUpdateCategory, CreateLibraryItem, CreatePresignedUrl,
            CreateQApp, DeleteLibraryItem, DeleteQApp, DisassociateLibraryItemReview,
            DisassociateQAppFromUser, ExportQAppSessionData, ImportDocument, StartQAppSession,
            StopQAppSession, TagResource, UntagResource, UpdateLibraryItem,
            UpdateLibraryItemMetadata, UpdateQApp, UpdateQAppPermissions, UpdateQAppSession,
            UpdateQAppSessionMetadata,
        ],
    }
}
