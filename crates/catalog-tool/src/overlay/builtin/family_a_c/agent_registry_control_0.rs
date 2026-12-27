use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("GetRegistry", denied(DenyReason::Content)),
        (
            "GetPublisher",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("publisherArn", "ListPublishers", "publisherArn")?,
                queryable: vec![path("publisherArn")?],
                exclude_response_members: vec![path("domainChallenge.recordValue")?],
                ..super::regional_arn("$", "publisherArn", None)?
            },
        ),
        arn_listing("ListRegistries", "registries", "registryArn", "nextToken")?,
        arn_listing("ListPublishers", "items", "publisherArn", "nextToken")?,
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
    ])
}

reviewed_deferrals! {
    "CreateRegistry" => Requires(&["name"], "Creates a new registry, a catalog that organizes registry records and defines their discovery authorization and record approval behavior. Creation is asynchronous: the registry begins in the CREATING status and becomes usable…"),
    "CreateRegistryRecord" => Requires(&["registryId", "name", "recordType", "descriptors"], "Creates a registry record within a registry. A registry record describes a discoverable resource, such as an MCP server, an agent, an agent skill, or a custom resource. Creation is asynchronous: the record is returned with the…"),
    "DeleteRegistry" => Requires(&["registryId"], "Deletes a registry. Deletion is asynchronous: the registry transitions to the DELETING status and is removed along with its registry records."),
    "DeleteRegistryRecord" => Requires(&["registryId", "recordId"], "Deletes a registry record"),
    "GetRegistryRecord" => Requires(&["registryId", "recordId"], "Retrieves the details of a registry record"),
    "ListRegistryRecords" => Requires(&["registryId"], "Lists the registry records within a registry, with optional filtering by name, status, and record type"),
    "ListTagsForResource" => Requires(&["resourceArn"], "Lists the tags associated with the specified Amazon Web Services Agent Registry resource. Returns the current tag key-value pairs on the resource."),
    "SubmitRegistryRecordForApproval" => Requires(&["registryId", "recordId"], "Submits a DRAFT registry record for approval, moving it into the registry's approval workflow. Depending on the registry's approval configuration, the record is either auto-approved or set to PENDING_APPROVAL for a curator to…"),
    "TagResource" => Requires(&["resourceArn", "tags"], "Adds or overwrites one or more tags for the specified Amazon Web Services Agent Registry resource. Tags are key-value pairs that you can use to categorize and manage Amazon Web Services resources. If a tag with the same key…"),
    "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Removes one or more tags from the specified Amazon Web Services Agent Registry resource. The operation removes only the tags whose keys you supply; other tags on the resource remain unchanged."),
    "UpdateRegistry" => Requires(&["registryId"], "Updates an existing registry. This operation uses PATCH semantics: specify only the fields you want to change, and omit the rest to leave them unchanged. Updates are applied asynchronously and the registry transitions to the…"),
    "UpdateRegistryRecord" => Requires(&["registryId", "recordId"], "Updates a registry record. The update is asynchronous: the record is returned with the UPDATING status while it is processed. Fields that use update wrappers follow PATCH semantics: omit the field to leave it unchanged."),
    "UpdateRegistryRecordStatus" => Requires(&["registryId", "recordId", "status", "statusReason"], "Updates the status of a registry record as part of the registry's curation workflow, for example to approve or reject a record that is pending approval, or to deprecate an approved record so that it is no longer discoverable"),
}
