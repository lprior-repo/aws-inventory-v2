use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateRegistry",
            deferred_missing_binding(
                &["name"],
                "Creates a new registry, a catalog that organizes registry records and defines their discovery authorization and record approval behavior. Creation is asynchronous: the registry begins in the CREATING status and becomes usable…",
            ),
        ),
        (
            "CreateRegistryRecord",
            deferred_missing_binding(
                &["registryId", "name", "recordType", "descriptors"],
                "Creates a registry record within a registry. A registry record describes a discoverable resource, such as an MCP server, an agent, an agent skill, or a custom resource. Creation is asynchronous: the record is returned with the…",
            ),
        ),
        (
            "DeleteRegistry",
            deferred_missing_binding(
                &["registryId"],
                "Deletes a registry. Deletion is asynchronous: the registry transitions to the DELETING status and is removed along with its registry records.",
            ),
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
                ..read(
                    "$",
                    Identity::Arn(path("publisherArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetRegistryRecord",
            deferred_missing_binding(
                &["registryId", "recordId"],
                "Retrieves the details of a registry record",
            ),
        ),
        (
            "ListRegistries",
            OperationOverlay {
                queryable: vec![path("registryArn")?],
                ..read(
                    "registries",
                    Identity::Arn(path("registryArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPublishers",
            OperationOverlay {
                queryable: vec![path("publisherArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("publisherArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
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
        (
            "ListRegistryRecords",
            deferred_missing_binding(
                &["registryId"],
                "Lists the registry records within a registry, with optional filtering by name, status, and record type",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Lists the tags associated with the specified Amazon Web Services Agent Registry resource. Returns the current tag key-value pairs on the resource.",
            ),
        ),
        (
            "SubmitRegistryRecordForApproval",
            deferred_missing_binding(
                &["registryId", "recordId"],
                "Submits a DRAFT registry record for approval, moving it into the registry's approval workflow. Depending on the registry's approval configuration, the record is either auto-approved or set to PENDING_APPROVAL for a curator to…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Adds or overwrites one or more tags for the specified Amazon Web Services Agent Registry resource. Tags are key-value pairs that you can use to categorize and manage Amazon Web Services resources. If a tag with the same key…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes one or more tags from the specified Amazon Web Services Agent Registry resource. The operation removes only the tags whose keys you supply; other tags on the resource remain unchanged.",
            ),
        ),
        (
            "UpdateRegistry",
            deferred_missing_binding(
                &["registryId"],
                "Updates an existing registry. This operation uses PATCH semantics: specify only the fields you want to change, and omit the rest to leave them unchanged. Updates are applied asynchronously and the registry transitions to the…",
            ),
        ),
        (
            "UpdateRegistryRecord",
            deferred_missing_binding(
                &["registryId", "recordId"],
                "Updates a registry record. The update is asynchronous: the record is returned with the UPDATING status while it is processed. Fields that use update wrappers follow PATCH semantics: omit the field to leave it unchanged.",
            ),
        ),
        (
            "UpdateRegistryRecordStatus",
            deferred_missing_binding(
                &["registryId", "recordId", "status", "statusReason"],
                "Updates the status of a registry record as part of the registry's curation workflow, for example to approve or reject a record that is pending approval, or to deprecate an approved record so that it is no longer discoverable",
            ),
        ),
    ])
}
