use super::policy::{Group, compile};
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
    Group::context(&["GetBot"], "name, versionOrAlias"),
    Group::context(&["GetBotAlias"], "name, botName"),
    Group::context(&["GetBotAliases"], "botName"),
    Group::context(&["GetBotChannelAssociation"], "name, botName, botAlias"),
    Group::context(&["GetBotChannelAssociations"], "botName, botAlias"),
    Group::context(
        &["GetBotVersions", "GetIntentVersions", "GetSlotTypeVersions"],
        "name",
    ),
    Group::context(&["GetBuiltinIntent"], "signature"),
    Group::summary(&[
        "GetBuiltinIntents",
        "GetBuiltinSlotTypes",
        "GetIntents",
        "GetMigrations",
        "GetSlotTypes",
    ]),
    Group::deny(
        &["GetExport", "GetIntent", "GetSlotType", "GetUtterancesView"],
        DenyReason::Content,
    ),
    Group::context(&["GetImport"], "importId"),
    Group::context(&["GetMigration"], "migrationId"),
    Group::defer(
        &["GetBots"],
        "Amazon Lex V1 was retired on September 15, 2025; GetBots lists retired bots, so the operation remains noncallable.",
    ),
    Group::context(&["ListTagsForResource"], "resourceArn"),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lex-model-building-service", GROUPS, &[])
}
