use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateBotVersion, CreateIntentVersion, CreateSlotTypeVersion, DeleteBot, DeleteBotAlias,
        DeleteBotChannelAssociation, DeleteBotVersion, DeleteIntent, DeleteIntentVersion,
        DeleteSlotType, DeleteSlotTypeVersion, DeleteUtterances, PutBot, PutBotAlias, PutIntent,
        PutSlotType, StartImport, StartMigration, TagResource, UntagResource,
    ],
    context("name, versionOrAlias") => [GetBot],
    context("name, botName") => [GetBotAlias],
    context("botName") => [GetBotAliases],
    context("name, botName, botAlias") => [GetBotChannelAssociation],
    context("botName, botAlias") => [GetBotChannelAssociations],
    context("name") => [GetBotVersions, GetIntentVersions, GetSlotTypeVersions],
    context("signature") => [GetBuiltinIntent],
    summary => [GetBuiltinIntents, GetBuiltinSlotTypes, GetIntents, GetMigrations, GetSlotTypes],
    deny(DenyReason::Content) => [GetExport, GetIntent, GetSlotType, GetUtterancesView],
    context("importId") => [GetImport],
    context("migrationId") => [GetMigration],
    defer("Amazon Lex V1 was retired on September 15, 2025; GetBots lists retired bots, so the operation remains noncallable.") => [
        GetBots,
    ],
    context("resourceArn") => [ListTagsForResource],
};

define_overlay!("lex-model-building-service", GROUPS, &[]);
