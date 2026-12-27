use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateBotVersion,
            CreateIntentVersion,
            CreateSlotTypeVersion,
            DeleteBot,
            DeleteBotAlias,
            DeleteBotChannelAssociation,
            DeleteBotVersion,
            DeleteIntent,
            DeleteIntentVersion,
            DeleteSlotType,
            DeleteSlotTypeVersion,
            DeleteUtterances,
            PutBot,
            PutBotAlias,
            PutIntent,
            PutSlotType,
            StartImport,
            StartMigration,
            TagResource,
            UntagResource
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetBot], "name, versionOrAlias"),
    Group::context(ops![GetBotAlias], "name, botName"),
    Group::context(ops![GetBotAliases], "botName"),
    Group::context(ops![GetBotChannelAssociation], "name, botName, botAlias"),
    Group::context(ops![GetBotChannelAssociations], "botName, botAlias"),
    Group::context(
        ops![GetBotVersions, GetIntentVersions, GetSlotTypeVersions],
        "name",
    ),
    Group::context(ops![GetBuiltinIntent], "signature"),
    Group::summary(ops![
        GetBuiltinIntents,
        GetBuiltinSlotTypes,
        GetIntents,
        GetMigrations,
        GetSlotTypes
    ]),
    Group::deny(
        ops![GetExport, GetIntent, GetSlotType, GetUtterancesView],
        DenyReason::Content,
    ),
    Group::context(ops![GetImport], "importId"),
    Group::context(ops![GetMigration], "migrationId"),
    Group::defer(
        ops![GetBots],
        "Amazon Lex V1 was retired on September 15, 2025; GetBots lists retired bots, so the operation remains noncallable.",
    ),
    Group::context(ops![ListTagsForResource], "resourceArn"),
];

define_overlay!("lex-model-building-service", GROUPS, &[]);
