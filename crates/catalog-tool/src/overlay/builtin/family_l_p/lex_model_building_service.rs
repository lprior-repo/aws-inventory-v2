use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateBotVersion",
            "CreateIntentVersion",
            "CreateSlotTypeVersion",
            "DeleteBot",
            "DeleteBotAlias",
            "DeleteBotChannelAssociation",
            "DeleteBotVersion",
            "DeleteIntent",
            "DeleteIntentVersion",
            "DeleteSlotType",
            "DeleteSlotTypeVersion",
            "DeleteUtterances",
            "PutBot",
            "PutBotAlias",
            "PutIntent",
            "PutSlotType",
            "StartImport",
            "StartMigration",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &["GetBot"],
        "Expansion requires request context (name, versionOrAlias); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetBotAlias"],
        "Expansion requires request context (name, botName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetBotAliases"],
        "Expansion requires request context (botName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetBotChannelAssociation"],
        "Expansion requires request context (name, botName, botAlias); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetBotChannelAssociations"],
        "Expansion requires request context (botName, botAlias); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetBotVersions", "GetIntentVersions", "GetSlotTypeVersions"],
        "Expansion requires request context (name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetBuiltinIntent"],
        "Expansion requires request context (signature); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetBuiltinIntents",
            "GetBuiltinSlotTypes",
            "GetIntents",
            "GetMigrations",
            "GetSlotTypes",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::deny(
        &["GetExport", "GetIntent", "GetSlotType", "GetUtterancesView"],
        DenyReason::Content,
    ),
    Group::defer(
        &["GetImport"],
        "Expansion requires request context (importId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetMigration"],
        "Expansion requires request context (migrationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[Resource {
    operation: "GetBots",
    items: "bots",
    id: Id::Key(&["name"]),
    scope: Scope::Region,
    tokens: Some(("nextToken", "nextToken")),
    query: &["name", "status"],
    tags: None,
    bindings: &[],
    fixed: &[],
}];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lex-model-building-service", GROUPS, RESOURCES)
}
