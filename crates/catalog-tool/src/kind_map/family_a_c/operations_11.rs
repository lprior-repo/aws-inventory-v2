use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "chime-sdk-voice" => {
        "GetVoiceConnector" => "AWS::Chime::VoiceConnector",
        "GetVoiceConnectorGroup" => "AWS::ApiOnly::ChimeVoiceConnectorGroup",
        "ListSipMediaApplications" => "AWS::Chime::SipMediaApplication",
        "ListSipRules" => "AWS::ApiOnly::ChimeSipRule",
        "ListVoiceConnectorGroups" => "AWS::ApiOnly::ChimeVoiceConnectorGroup",
        "ListVoiceConnectors" => "AWS::Chime::VoiceConnector",
    },
    "chime" => {
        "ListAccounts" => "AWS::ApiOnly::ChimeAccount",
    },
    "cleanrooms" => {
        "GetCollaboration" => "AWS::CleanRooms::Collaboration",
        "GetConfiguredTable" => "AWS::CleanRooms::ConfiguredTable",
        "GetMembership" => "AWS::CleanRooms::Membership",
        "ListCollaborations" => "AWS::CleanRooms::Collaboration",
        "ListConfiguredTables" => "AWS::CleanRooms::ConfiguredTable",
        "ListMemberships" => "AWS::CleanRooms::Membership",
    },
    "cleanroomsml" => {
        "ListAudienceGenerationJobs" => "AWS::ApiOnly::CleanRoomsMLAudienceGenerationJob",
        "ListAudienceModels" => "AWS::ApiOnly::CleanRoomsMLAudienceModel",
        "ListConfiguredAudienceModels" => "AWS::ApiOnly::CleanRoomsMLConfiguredAudienceModel",
        "ListConfiguredModelAlgorithms" => "AWS::ApiOnly::CleanRoomsMLConfiguredModelAlgorithm",
        "ListTrainingDatasets" => "AWS::ApiOnly::CleanRoomsMLTrainingDataset",
    },
    "cloud9" => {
        "ListEnvironments" => "AWS::ApiOnly::Cloud9Environment",
    },
    "clouddirectory" => {
        "ListDevelopmentSchemaArns" => "AWS::ApiOnly::CloudDirectorySchema",
    },
];
