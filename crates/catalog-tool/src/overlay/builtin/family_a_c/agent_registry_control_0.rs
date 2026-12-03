use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateRegistry",
            &["name"],
            "Creates a new registry, a catalog that organizes registry records and defines their discovery authorization and record approval behavior. Creation is asynchronous: the registry begins in the CREATING status and becomes usable…",
        ),
        reviewed_missing_binding(
            "CreateRegistryRecord",
            &["registryId", "name", "recordType", "descriptors"],
            "Creates a registry record within a registry. A registry record describes a discoverable resource, such as an MCP server, an agent, an agent skill, or a custom resource. Creation is asynchronous: the record is returned with the…",
        ),
        reviewed_missing_binding(
            "DeleteRegistry",
            &["registryId"],
            "Deletes a registry. Deletion is asynchronous: the registry transitions to the DELETING status and is removed along with its registry records.",
        ),
        (
            "DeleteRegistryRecord",
            deferred_missing_binding(&["registryId", "recordId"], "Deletes a registry record"),
        ),
        ("GetRegistry", denied(DenyReason::Content)),
        (
            "GetPublisher",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("publisherArn")?,
                    Binding::From {
                        operation: name("ListPublishers")?,
                        path: path("publisherArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("publisherArn")?],
                exclude_response_members: vec![path("domainChallenge.recordValue")?],
                ..super::regional_arn("$", "publisherArn", None)?
            },
        ),
        reviewed_missing_binding(
            "GetRegistryRecord",
            &["registryId", "recordId"],
            "Retrieves the details of a registry record",
        ),
        (
            "ListRegistries",
            OperationOverlay {
                queryable: vec![path("registryArn")?],
                ..super::regional_arn(
                    "registries",
                    "registryArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListPublishers",
            OperationOverlay {
                queryable: vec![path("publisherArn")?],
                ..super::regional_arn("items", "publisherArn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListPublisherAssociations",
            OperationOverlay {
                queryable: vec![path("recordArn")?],
                ..read(
                    "items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Selected(path("recordArn")?),
                        IdentityField::Selected(path("publisher")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        reviewed_missing_binding(
            "ListRegistryRecords",
            &["registryId"],
            "Lists the registry records within a registry, with optional filtering by name, status, and record type",
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Lists the tags associated with the specified Amazon Web Services Agent Registry resource. Returns the current tag key-value pairs on the resource.",
        ),
        reviewed_missing_binding(
            "SubmitRegistryRecordForApproval",
            &["registryId", "recordId"],
            "Submits a DRAFT registry record for approval, moving it into the registry's approval workflow. Depending on the registry's approval configuration, the record is either auto-approved or set to PENDING_APPROVAL for a curator to…",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "tags"],
            "Adds or overwrites one or more tags for the specified Amazon Web Services Agent Registry resource. Tags are key-value pairs that you can use to categorize and manage Amazon Web Services resources. If a tag with the same key…",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "tagKeys"],
            "Removes one or more tags from the specified Amazon Web Services Agent Registry resource. The operation removes only the tags whose keys you supply; other tags on the resource remain unchanged.",
        ),
        reviewed_missing_binding(
            "UpdateRegistry",
            &["registryId"],
            "Updates an existing registry. This operation uses PATCH semantics: specify only the fields you want to change, and omit the rest to leave them unchanged. Updates are applied asynchronously and the registry transitions to the…",
        ),
        reviewed_missing_binding(
            "UpdateRegistryRecord",
            &["registryId", "recordId"],
            "Updates a registry record. The update is asynchronous: the record is returned with the UPDATING status while it is processed. Fields that use update wrappers follow PATCH semantics: omit the field to leave it unchanged.",
        ),
        reviewed_missing_binding(
            "UpdateRegistryRecordStatus",
            &["registryId", "recordId", "status", "statusReason"],
            "Updates the status of a registry record as part of the registry's curation workflow, for example to approve or reject a record that is pending approval, or to deprecate an approved record so that it is no longer discoverable",
        ),
    ])
}
