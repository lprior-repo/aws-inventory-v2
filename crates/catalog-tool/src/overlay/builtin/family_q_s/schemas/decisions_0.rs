use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeCodeBinding",
            "Required selectors Language, RegistryName, SchemaName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members CreationDate, LastModified, SchemaVersion, Status. Pinned purpose: Describe the code binding URI.",
        ),
        (
            "DescribeDiscoverer",
            "Required selectors DiscovererId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Description, DiscovererArn, DiscovererId, SourceArn, State, CrossAccount, Tags. Pinned purpose: Describes the discoverer.",
        ),
        (
            "DescribeRegistry",
            "Required selectors RegistryName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Description, RegistryArn, RegistryName, Tags. Pinned purpose: Describes the registry.",
        ),
        (
            "DescribeSchema",
            "Required selectors RegistryName, SchemaName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Content, Description, LastModified, SchemaArn, SchemaName, SchemaVersion, Tags, Type, VersionCreatedDate. Pinned purpose: Retrieve the schema definition.",
        ),
        (
            "GetCodeBindingSource",
            "Required selectors Language, RegistryName, SchemaName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Body. Pinned purpose: Get the code binding source URI.",
        ),
        (
            "GetDiscoveredSchema",
            "Required selectors Events, Type are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Content. Pinned purpose: Get the discovered schema that was generated based on sampled events.",
        ),
        (
            "GetResourcePolicy",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Policy, RevisionId. Pinned request/ownership contract: Retrieves the resource-based policy attached to a given registry.",
        ),
        (
            "ListSchemaVersions",
            "Required selectors RegistryName, SchemaName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NextToken, SchemaVersions. Pinned purpose: Provides a list of the schema versions and related information.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Get tags for resource.",
        ),
        (
            "SearchSchemas",
            "Required selectors Keywords, RegistryName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NextToken, Schemas. Pinned purpose: Search the schemas",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateDiscoverer",
            "CreateRegistry",
            "CreateSchema",
            "DeleteDiscoverer",
            "DeleteRegistry",
            "DeleteResourcePolicy",
            "DeleteSchema",
            "DeleteSchemaVersion",
            "ExportSchema",
            "PutCodeBinding",
            "PutResourcePolicy",
            "StartDiscoverer",
            "StopDiscoverer",
            "TagResource",
            "UntagResource",
            "UpdateDiscoverer",
            "UpdateRegistry",
            "UpdateSchema",
        ],
    )],
};
