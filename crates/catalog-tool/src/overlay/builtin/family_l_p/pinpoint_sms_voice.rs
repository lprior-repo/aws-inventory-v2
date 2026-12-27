use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "pinpoint-sms-voice", &[
    inventory!(Region "ListConfigurationSets", "ConfigurationSets", Id::Key(&["$"]), Next,
    &["$"]),
];
    deny(DenyReason::Mutating) => [
        CreateConfigurationSet, CreateConfigurationSetEventDestination, DeleteConfigurationSet,
        DeleteConfigurationSetEventDestination, SendVoiceMessage,
        UpdateConfigurationSetEventDestination,
    ],
    context("ConfigurationSetName") => [GetConfigurationSetEventDestinations],
}
