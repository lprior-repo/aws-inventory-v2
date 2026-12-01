use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DeprecateWhatsAppFlow",
            "Required selectors id, flowId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Deprecates a published WhatsApp Flow, marking it as no longer recommended for use. The Flow must be in PUBLISHED status. This is an irreversible operation.",
        ),
        (
            "GetLinkedWhatsAppBusinessAccount",
            "Required selectors id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members account. Pinned purpose: Get the details of your linked WhatsApp Business Account.",
        ),
        (
            "GetLinkedWhatsAppBusinessAccountPhoneNumber",
            "Required selectors id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members phoneNumber, linkedWhatsAppBusinessAccountId, callSettings. Pinned purpose: Retrieve the WABA account id and phone number details of a WhatsApp business account phone number.",
        ),
        (
            "GetWhatsAppBusinessPublicKey",
            "Required selectors originationPhoneNumberId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members businessPublicKey, businessPublicKeySignatureStatus. Pinned purpose: Retrieves the business public key for a phone number and its signature status.",
        ),
        (
            "GetWhatsAppCallPermission",
            "Required selectors originationPhoneNumberId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members permission, actions. Pinned purpose: Retrieves the current calling permission for a WhatsApp end user, along with the calling actions the business is allowed to take with that user. Provide the destination phone number or the business-scoped user ID to identify the end user.",
        ),
        (
            "GetWhatsAppFlow",
            "Required selectors id, flowId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members flowId, flowName, flowStatus, categories, validationErrors, jsonVersion, dataApiVersion, endpointUri, preview, whatsAppBusinessAccount, application, healthStatus. Pinned purpose: Retrieves the metadata and status of a WhatsApp Flow, including validation errors, preview information, and health status.",
        ),
        (
            "GetWhatsAppFlowPreview",
            "Required selectors id, flowId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members flowId, preview. Pinned purpose: Generates a web preview URL for testing a WhatsApp Flow before publishing. Preview URLs expire in 30 days and can be shared with stakeholders for review.",
        ),
        (
            "GetWhatsAppMessageMedia",
            "Required selectors mediaId, originationPhoneNumberId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members mimeType, fileSize. Pinned purpose: Get a media file from the WhatsApp service. On successful completion the media file is retrieved from Meta and stored in the specified Amazon S3 bucket. Use either destinationS3File or destinationS3PresignedUrl for the destination. If both are used t",
        ),
        (
            "GetWhatsAppMessageTemplate",
            "Required selectors id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members template. Pinned purpose: Retrieves a specific WhatsApp message template.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: List all tags associated with a resource, such as a phone number or WABA.",
        ),
        (
            "ListWhatsAppFlowAssets",
            "Required selectors id, flowId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members flowAssets, nextToken. Pinned purpose: Lists the assets (Flow JSON definition) of a WhatsApp Flow with presigned download URLs. Download URLs are generated by Meta and expire after a short period.",
        ),
        (
            "ListWhatsAppFlows",
            "Required selectors id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members flows, nextToken. Pinned purpose: Lists all WhatsApp Flows for a WhatsApp Business Account. Returns summary information including Flow ID, name, status, and categories.",
        ),
        (
            "ListWhatsAppMessageTemplates",
            "Required selectors id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members templates, nextToken. Pinned purpose: Lists WhatsApp message templates for a specific WhatsApp Business Account.",
        ),
        (
            "ListWhatsAppTemplateLibrary",
            "Required selectors id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members metaLibraryTemplates, nextToken. Pinned purpose: Lists templates available in Meta's template library for WhatsApp messaging.",
        ),
        (
            "PostWhatsAppMessageMedia",
            "Required selectors originationPhoneNumberId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members mediaId. Pinned purpose: Upload a media file to the WhatsApp service. Only the specified originationPhoneNumberId has the permissions to send the media file when using SendWhatsAppMessage . You must use either sourceS3File or sourceS3PresignedUrl for the source. If both or n",
        ),
        (
            "PublishWhatsAppFlow",
            "Required selectors id, flowId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Publishes a WhatsApp Flow, making it available for use in template messages. The Flow must be in DRAFT status with valid Flow JSON that passes Meta's validation. This is an irreversible operation.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AssociateWhatsAppBusinessAccount",
            "CreateWhatsAppDataset",
            "CreateWhatsAppFlow",
            "CreateWhatsAppMessageTemplate",
            "CreateWhatsAppMessageTemplateFromLibrary",
            "CreateWhatsAppMessageTemplateMedia",
            "DeleteWhatsAppFlow",
            "DeleteWhatsAppMessageMedia",
            "DeleteWhatsAppMessageTemplate",
            "DisassociateWhatsAppBusinessAccount",
            "PutWhatsAppBusinessAccountEventDestinations",
            "PutWhatsAppBusinessPublicKey",
            "SendWhatsAppCallEvent",
            "SendWhatsAppConversionEvent",
            "SendWhatsAppMessage",
            "TagResource",
            "UntagResource",
            "UpdateLinkedWhatsAppBusinessAccountPhoneNumber",
            "UpdateWhatsAppFlow",
            "UpdateWhatsAppFlowAssets",
            "UpdateWhatsAppMessageTemplate",
        ],
    )],
};
