use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateConfigurationSet, CreateConfigurationSetEventDestination, DeleteConfigurationSet,
        DeleteConfigurationSetEventDestination, SendVoiceMessage,
        UpdateConfigurationSetEventDestination,
    ],
    context("ConfigurationSetName") => [GetConfigurationSetEventDestinations],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListConfigurationSets", "ConfigurationSets", Id::Key(&["$"]), Next,
    &["$"]),
];

define_overlay!("pinpoint-sms-voice", GROUPS, RESOURCES);
