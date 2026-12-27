service_decisions! {
    defer {
        ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: List all tags associated with a resource, such as a phone number or WABA.",
    }
    deny {
        Mutating => [
            AssociateWhatsAppBusinessAccount, CreateWhatsAppDataset, CreateWhatsAppFlow,
            CreateWhatsAppMessageTemplate, CreateWhatsAppMessageTemplateFromLibrary,
            CreateWhatsAppMessageTemplateMedia, DeleteWhatsAppFlow, DeleteWhatsAppMessageMedia,
            DeleteWhatsAppMessageTemplate, DisassociateWhatsAppBusinessAccount,
            PutWhatsAppBusinessAccountEventDestinations, PutWhatsAppBusinessPublicKey,
            SendWhatsAppCallEvent, SendWhatsAppConversionEvent, SendWhatsAppMessage, TagResource,
            UntagResource, UpdateLinkedWhatsAppBusinessAccountPhoneNumber, UpdateWhatsAppFlow,
            UpdateWhatsAppFlowAssets, UpdateWhatsAppMessageTemplate,
        ],
    }
}
