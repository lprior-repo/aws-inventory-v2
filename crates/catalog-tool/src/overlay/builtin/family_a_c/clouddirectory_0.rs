use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![arn_listing(
        "ListDevelopmentSchemaArns",
        "SchemaArns",
        "$",
        "NextToken",
    )?])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListDirectories",
            "Directories",
            "DirectoryArn",
            "NextToken",
        )?,
        ("ListObjectAttributes", denied(DenyReason::Content)),
        arn_listing("ListPublishedSchemaArns", "SchemaArns", "$", "NextToken")?,
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddFacetToObject",
    "ApplySchema",
    "AttachObject",
    "AttachPolicy",
    "AttachToIndex",
    "BatchRead",
    "BatchWrite",
    "CreateFacet",
    "CreateIndex",
    "CreateSchema",
    "DeleteDirectory",
    "DeleteObject",
    "DeleteSchema",
    "DetachFromIndex",
    "DetachObject",
    "DetachPolicy",
    "DisableDirectory",
    "EnableDirectory",
    "GetAppliedSchemaVersion",
    "GetDirectory",
    "GetLinkAttributes",
    "GetObjectAttributes",
    "GetObjectInformation",
    "GetSchemaAsJson",
    "ListAppliedSchemaArns",
    "ListAttachedIndices",
    "ListFacetAttributes",
    "ListFacetNames",
    "ListIndex",
    "ListObjectChildren",
    "ListObjectParents",
    "ListObjectPolicies",
    "ListPolicyAttachments",
    "ListTagsForResource",
    "LookupPolicy",
    "PublishSchema",
    "PutSchemaFromJson",
    "RemoveFacetFromObject",
    "TagResource",
    "UntagResource",
    "UpdateObjectAttributes",
    "UpdateSchema",
];

reviewed_deferrals! {
    "AttachTypedLink" => Requires(&["DirectoryArn", "SourceObjectReference", "TargetObjectReference", "TypedLinkFacet", "Attributes"], "Attaches a typed link to a specified source and target object. For more information, see Typed Links ."),
    "CreateDirectory" => Requires(&["Name", "SchemaArn"], "Creates a Directory by copying the published schema into the directory. A directory cannot be created without a schema. You can also quickly create a directory using a managed schema, called the QuickStartSchema . For more…"),
    "CreateObject" => Requires(&["DirectoryArn", "SchemaFacets"], "Creates an object in a Directory . Additionally attaches the object to a parent, if a parent reference and LinkName is specified. An object is simply a collection of Facet attributes. You can also use this API call to create a…"),
    "CreateTypedLinkFacet" => Requires(&["SchemaArn", "Facet"], "Creates a TypedLinkFacet . For more information, see Typed Links ."),
    "DeleteFacet" => Requires(&["SchemaArn", "Name"], "Deletes a given Facet . All attributes and Rule s that are associated with the facet will be deleted. Only development schema facets are allowed deletion."),
    "DeleteTypedLinkFacet" => Requires(&["SchemaArn", "Name"], "Deletes a TypedLinkFacet . For more information, see Typed Links ."),
    "DetachTypedLink" => Requires(&["DirectoryArn", "TypedLinkSpecifier"], "Detaches a typed link from a specified source and target object. For more information, see Typed Links ."),
    "GetFacet" => Requires(&["SchemaArn", "Name"], "Gets details of the Facet , such as facet name, attributes, Rule s, or ObjectType . You can call this on all kinds of schema facets -- published, development, or applied."),
    "GetTypedLinkFacetInformation" => Requires(&["SchemaArn", "Name"], "Returns the identity attribute order for a specific TypedLinkFacet . For more information, see Typed Links ."),
    "ListIncomingTypedLinks" => Requires(&["DirectoryArn", "ObjectReference"], "Returns a paginated list of all the incoming TypedLinkSpecifier information for an object. It also supports filtering by typed link facet and identity attributes. For more information, see Typed Links ."),
    "ListManagedSchemaArns" => Output("SchemaArns", "Lists the major version families of each managed schema. If a major version ARN is provided as SchemaArn, the minor version revisions in that family are listed instead."),
    "ListObjectParentPaths" => Requires(&["DirectoryArn", "ObjectReference"], "Retrieves all available parent paths for any object type such as node, leaf node, policy node, and index node objects. For more information about objects, see Directory Structure . Use this API to evaluate all parents for an…"),
    "ListOutgoingTypedLinks" => Requires(&["DirectoryArn", "ObjectReference"], "Returns a paginated list of all the outgoing TypedLinkSpecifier information for an object. It also supports filtering by typed link facet and identity attributes. For more information, see Typed Links ."),
    "ListTypedLinkFacetAttributes" => Requires(&["SchemaArn", "Name"], "Returns a paginated list of all attribute definitions for a particular TypedLinkFacet . For more information, see Typed Links ."),
    "ListTypedLinkFacetNames" => Requires(&["SchemaArn"], "Returns a paginated list of TypedLink facet names for a particular schema. For more information, see Typed Links ."),
    "UpdateFacet" => Requires(&["SchemaArn", "Name"], "Does the following: Adds new Attributes , Rules , or ObjectTypes . Updates existing Attributes , Rules , or ObjectTypes . Deletes existing Attributes , Rules , or ObjectTypes ."),
    "UpdateLinkAttributes" => Requires(&["DirectoryArn", "TypedLinkSpecifier", "AttributeUpdates"], "Updates a given typed link’s attributes. Attributes to be updated must not contribute to the typed link’s identity, as defined by its IdentityAttributeOrder ."),
    "UpdateTypedLinkFacet" => Requires(&["SchemaArn", "Name", "AttributeUpdates", "IdentityAttributeOrder"], "Updates a TypedLinkFacet . For more information, see Typed Links ."),
    "UpgradeAppliedSchema" => Requires(&["PublishedSchemaArn", "DirectoryArn"], "Upgrades a single directory in-place using the PublishedSchemaArn with schema updates found in MinorVersion . Backwards-compatible minor version upgrades are instantaneously available for readers on all objects in the directory.…"),
    "UpgradePublishedSchema" => Requires(&["DevelopmentSchemaArn", "PublishedSchemaArn", "MinorVersion"], "Upgrades a published schema under a new minor version revision using the current contents of DevelopmentSchemaArn ."),
}
