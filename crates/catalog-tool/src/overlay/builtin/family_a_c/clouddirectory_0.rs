use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddFacetToObject",
            deferred_missing_binding(
                &["DirectoryArn", "SchemaFacet", "ObjectReference"],
                "Adds a new Facet to an object. An object can have more than one facet applied on it.",
            ),
        ),
        (
            "ApplySchema",
            deferred_missing_binding(
                &["PublishedSchemaArn", "DirectoryArn"],
                "Copies the input published schema, at the specified version, into the Directory with the same name and version as that of the published schema.",
            ),
        ),
        (
            "AttachObject",
            deferred_missing_binding(
                &[
                    "DirectoryArn",
                    "ParentReference",
                    "ChildReference",
                    "LinkName",
                ],
                "Attaches an existing object to another object. An object can be accessed in two ways: Using the path Using ObjectIdentifier",
            ),
        ),
        (
            "AttachPolicy",
            deferred_missing_binding(
                &["DirectoryArn", "PolicyReference", "ObjectReference"],
                "Attaches a policy object to a regular object. An object can have a limited number of attached policies.",
            ),
        ),
        (
            "AttachToIndex",
            deferred_missing_binding(
                &["DirectoryArn", "IndexReference", "TargetReference"],
                "Attaches the specified object to the specified index.",
            ),
        ),
        (
            "AttachTypedLink",
            deferred_missing_binding(
                &[
                    "DirectoryArn",
                    "SourceObjectReference",
                    "TargetObjectReference",
                    "TypedLinkFacet",
                    "Attributes",
                ],
                "Attaches a typed link to a specified source and target object. For more information, see Typed Links .",
            ),
        ),
        (
            "BatchRead",
            deferred_missing_binding(
                &["DirectoryArn", "Operations"],
                "Performs all the read operations in a batch.",
            ),
        ),
        (
            "BatchWrite",
            deferred_missing_binding(
                &["DirectoryArn", "Operations"],
                "Performs all the write operations in a batch. Either all the operations succeed or none.",
            ),
        ),
        (
            "CreateDirectory",
            deferred_missing_binding(
                &["Name", "SchemaArn"],
                "Creates a Directory by copying the published schema into the directory. A directory cannot be created without a schema. You can also quickly create a directory using a managed schema, called the QuickStartSchema . For more…",
            ),
        ),
        (
            "CreateFacet",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Creates a new Facet in a schema. Facet creation is allowed only in development or applied schemas.",
            ),
        ),
        (
            "CreateIndex",
            deferred_missing_binding(
                &["DirectoryArn", "OrderedIndexedAttributeList", "IsUnique"],
                "Creates an index object. See Indexing and search for more information.",
            ),
        ),
        (
            "CreateObject",
            deferred_missing_binding(
                &["DirectoryArn", "SchemaFacets"],
                "Creates an object in a Directory . Additionally attaches the object to a parent, if a parent reference and LinkName is specified. An object is simply a collection of Facet attributes. You can also use this API call to create a…",
            ),
        ),
        (
            "CreateSchema",
            deferred_missing_binding(
                &["Name"],
                "Creates a new schema in a development state. A schema can exist in three phases: Development: This is a mutable phase of the schema. All new schemas are in the development phase. Once the schema is finalized, it can be published.…",
            ),
        ),
        (
            "CreateTypedLinkFacet",
            deferred_missing_binding(
                &["SchemaArn", "Facet"],
                "Creates a TypedLinkFacet . For more information, see Typed Links .",
            ),
        ),
        (
            "DeleteDirectory",
            deferred_missing_binding(
                &["DirectoryArn"],
                "Deletes a directory. Only disabled directories can be deleted. A deleted directory cannot be undone. Exercise extreme caution when deleting directories.",
            ),
        ),
        (
            "DeleteFacet",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Deletes a given Facet . All attributes and Rule s that are associated with the facet will be deleted. Only development schema facets are allowed deletion.",
            ),
        ),
        (
            "DeleteObject",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Deletes an object and its associated attributes. Only objects with no children and no parents can be deleted. The maximum number of attributes that can be deleted during an object deletion is 30. For more information, see Amazon…",
            ),
        ),
        (
            "DeleteSchema",
            deferred_missing_binding(
                &["SchemaArn"],
                "Deletes a given schema. Schemas in a development and published state can only be deleted.",
            ),
        ),
        (
            "DeleteTypedLinkFacet",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Deletes a TypedLinkFacet . For more information, see Typed Links .",
            ),
        ),
        (
            "DetachFromIndex",
            deferred_missing_binding(
                &["DirectoryArn", "IndexReference", "TargetReference"],
                "Detaches the specified object from the specified index.",
            ),
        ),
        (
            "DetachObject",
            deferred_missing_binding(
                &["DirectoryArn", "ParentReference", "LinkName"],
                "Detaches a given object from the parent object. The object that is to be detached from the parent is specified by the link name.",
            ),
        ),
        (
            "DetachPolicy",
            deferred_missing_binding(
                &["DirectoryArn", "PolicyReference", "ObjectReference"],
                "Detaches a policy from an object.",
            ),
        ),
        (
            "DetachTypedLink",
            deferred_missing_binding(
                &["DirectoryArn", "TypedLinkSpecifier"],
                "Detaches a typed link from a specified source and target object. For more information, see Typed Links .",
            ),
        ),
        (
            "DisableDirectory",
            deferred_missing_binding(
                &["DirectoryArn"],
                "Disables the specified directory. Disabled directories cannot be read or written to. Only enabled directories can be disabled. Disabled directories may be reenabled.",
            ),
        ),
        (
            "EnableDirectory",
            deferred_missing_binding(
                &["DirectoryArn"],
                "Enables the specified directory. Only disabled directories can be enabled. Once enabled, the directory can then be read and written to.",
            ),
        ),
        (
            "GetAppliedSchemaVersion",
            deferred_missing_binding(
                &["SchemaArn"],
                "Returns current applied schema version ARN, including the minor version in use.",
            ),
        ),
        (
            "GetDirectory",
            deferred_missing_binding(&["DirectoryArn"], "Retrieves metadata about a directory."),
        ),
        (
            "GetFacet",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Gets details of the Facet , such as facet name, attributes, Rule s, or ObjectType . You can call this on all kinds of schema facets -- published, development, or applied.",
            ),
        ),
        (
            "GetLinkAttributes",
            deferred_missing_binding(
                &["DirectoryArn", "TypedLinkSpecifier", "AttributeNames"],
                "Retrieves attributes that are associated with a typed link.",
            ),
        ),
        (
            "GetObjectAttributes",
            deferred_missing_binding(
                &[
                    "DirectoryArn",
                    "ObjectReference",
                    "SchemaFacet",
                    "AttributeNames",
                ],
                "Retrieves attributes within a facet that are associated with an object.",
            ),
        ),
        (
            "GetObjectInformation",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Retrieves metadata about an object.",
            ),
        ),
        (
            "GetSchemaAsJson",
            deferred_missing_binding(
                &["SchemaArn"],
                "Retrieves a JSON representation of the schema. See JSON Schema Format for more information.",
            ),
        ),
        (
            "GetTypedLinkFacetInformation",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Returns the identity attribute order for a specific TypedLinkFacet . For more information, see Typed Links .",
            ),
        ),
        (
            "ListAppliedSchemaArns",
            deferred_missing_binding(
                &["DirectoryArn"],
                "Lists schema major versions applied to a directory. If SchemaArn is provided, lists the minor version.",
            ),
        ),
        (
            "ListAttachedIndices",
            deferred_missing_binding(
                &["DirectoryArn", "TargetReference"],
                "Lists indices attached to the specified object.",
            ),
        ),
        (
            "ListDevelopmentSchemaArns",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "SchemaArns",
                    Identity::Arn(path("$")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDirectories",
            OperationOverlay {
                queryable: vec![path("DirectoryArn")?],
                ..read(
                    "Directories",
                    Identity::Arn(path("DirectoryArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListFacetAttributes",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Retrieves attributes attached to the facet.",
            ),
        ),
        (
            "ListFacetNames",
            deferred_missing_binding(
                &["SchemaArn"],
                "Retrieves the names of facets that exist in a schema.",
            ),
        ),
        (
            "ListIncomingTypedLinks",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Returns a paginated list of all the incoming TypedLinkSpecifier information for an object. It also supports filtering by typed link facet and identity attributes. For more information, see Typed Links .",
            ),
        ),
        (
            "ListIndex",
            deferred_missing_binding(
                &["DirectoryArn", "IndexReference"],
                "Lists objects attached to the specified index.",
            ),
        ),
        (
            "ListManagedSchemaArns",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is SchemaArns; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the major version families of each managed schema. If a major version ARN is provided as SchemaArn, the minor version revisions in that family are listed instead.",
            ),
        ),
        ("ListObjectAttributes", denied(DenyReason::Content)),
        (
            "ListObjectChildren",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Returns a paginated list of child objects that are associated with a given object.",
            ),
        ),
        (
            "ListObjectParentPaths",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Retrieves all available parent paths for any object type such as node, leaf node, policy node, and index node objects. For more information about objects, see Directory Structure . Use this API to evaluate all parents for an…",
            ),
        ),
        (
            "ListObjectParents",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Lists parent objects that are associated with a given object in pagination fashion.",
            ),
        ),
        (
            "ListObjectPolicies",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Returns policies attached to an object in pagination fashion.",
            ),
        ),
        (
            "ListOutgoingTypedLinks",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Returns a paginated list of all the outgoing TypedLinkSpecifier information for an object. It also supports filtering by typed link facet and identity attributes. For more information, see Typed Links .",
            ),
        ),
        (
            "ListPolicyAttachments",
            deferred_missing_binding(
                &["DirectoryArn", "PolicyReference"],
                "Returns all of the ObjectIdentifiers to which a given policy is attached.",
            ),
        ),
        (
            "ListPublishedSchemaArns",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "SchemaArns",
                    Identity::Arn(path("$")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Returns tags for a resource. Tagging is currently supported only for directories with a limit of 50 tags per directory. All 50 tags are returned for a given directory with this API call.",
            ),
        ),
        (
            "ListTypedLinkFacetAttributes",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Returns a paginated list of all attribute definitions for a particular TypedLinkFacet . For more information, see Typed Links .",
            ),
        ),
        (
            "ListTypedLinkFacetNames",
            deferred_missing_binding(
                &["SchemaArn"],
                "Returns a paginated list of TypedLink facet names for a particular schema. For more information, see Typed Links .",
            ),
        ),
        (
            "LookupPolicy",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference"],
                "Lists all policies from the root of the Directory to the object specified. If there are no policies present, an empty list is returned. If policies are present, and if some objects don't have the policies attached, it returns the…",
            ),
        ),
        (
            "PublishSchema",
            deferred_missing_binding(
                &["DevelopmentSchemaArn", "Version"],
                "Publishes a development schema with a major version and a recommended minor version.",
            ),
        ),
        (
            "PutSchemaFromJson",
            deferred_missing_binding(
                &["SchemaArn", "Document"],
                "Allows a schema to be updated using JSON upload. Only available for development schemas. See JSON Schema Format for more information.",
            ),
        ),
        (
            "RemoveFacetFromObject",
            deferred_missing_binding(
                &["DirectoryArn", "SchemaFacet", "ObjectReference"],
                "Removes the specified facet from the specified object.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "An API operation for adding tags to a resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "An API operation for removing tags from a resource.",
            ),
        ),
        (
            "UpdateFacet",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Does the following: Adds new Attributes , Rules , or ObjectTypes . Updates existing Attributes , Rules , or ObjectTypes . Deletes existing Attributes , Rules , or ObjectTypes .",
            ),
        ),
        (
            "UpdateLinkAttributes",
            deferred_missing_binding(
                &["DirectoryArn", "TypedLinkSpecifier", "AttributeUpdates"],
                "Updates a given typed link’s attributes. Attributes to be updated must not contribute to the typed link’s identity, as defined by its IdentityAttributeOrder .",
            ),
        ),
        (
            "UpdateObjectAttributes",
            deferred_missing_binding(
                &["DirectoryArn", "ObjectReference", "AttributeUpdates"],
                "Updates a given object's attributes.",
            ),
        ),
        (
            "UpdateSchema",
            deferred_missing_binding(
                &["SchemaArn", "Name"],
                "Updates the schema name with a new name. Only development schema names can be updated.",
            ),
        ),
        (
            "UpdateTypedLinkFacet",
            deferred_missing_binding(
                &[
                    "SchemaArn",
                    "Name",
                    "AttributeUpdates",
                    "IdentityAttributeOrder",
                ],
                "Updates a TypedLinkFacet . For more information, see Typed Links .",
            ),
        ),
        (
            "UpgradeAppliedSchema",
            deferred_missing_binding(
                &["PublishedSchemaArn", "DirectoryArn"],
                "Upgrades a single directory in-place using the PublishedSchemaArn with schema updates found in MinorVersion . Backwards-compatible minor version upgrades are instantaneously available for readers on all objects in the directory.…",
            ),
        ),
        (
            "UpgradePublishedSchema",
            deferred_missing_binding(
                &["DevelopmentSchemaArn", "PublishedSchemaArn", "MinorVersion"],
                "Upgrades a published schema under a new minor version revision using the current contents of DevelopmentSchemaArn .",
            ),
        ),
    ])
}
