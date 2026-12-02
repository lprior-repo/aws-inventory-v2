use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "textract" => {
        "ListAdapters" => "AWS::Textract::Adapter",
        "ListAdapterVersions" => "AWS::ApiOnly::TextractAdapterVersion",
        "ListProjects" => "AWS::ApiOnly::TextractProject",
    },
    "timestream-influxdb" => {
        "ListDbBackups" => "AWS::Timestream::InfluxDBBackup",
        "ListDbClusters" => "AWS::Timestream::InfluxDBCluster",
        "ListDbInstances" => "AWS::Timestream::InfluxDBInstance",
        "ListDbParameterGroups" => "AWS::ApiOnly::TimestreamInfluxDBParameterGroup",
    },
    "transcribe" => {
        "ListVocabularies" => "AWS::Transcribe::Vocabulary",
        "ListMedicalVocabularies" => "AWS::Transcribe::MedicalVocabulary",
        "ListVocabularyFilters" => "AWS::Transcribe::VocabularyFilter",
    },
    "transfer" => {
        "DescribeAgreement" => "AWS::Transfer::Agreement",
        "ListCertificates" => "AWS::Transfer::Certificate",
        "ListConnectors" => "AWS::Transfer::Connector",
        "ListProfiles" => "AWS::Transfer::Profile",
        "ListServers" => "AWS::Transfer::Server",
        "ListWebApps" => "AWS::Transfer::WebApp",
        "ListWorkflows" => "AWS::Transfer::Workflow",
    },
    "translate" => {
        "ListParallelData" => "AWS::Translate::ParallelData",
        "ListTerminologies" => "AWS::Translate::Terminology",
    },
    "verifiedpermissions" => {
        "ListPolicyStores" => "AWS::VerifiedPermissions::PolicyStore",
        "ListPolicyStoreAliases" => "AWS::VerifiedPermissions::PolicyStoreAlias",
    },
    "voice-id" => {
        "ListDomains" => "AWS::VoiceID::Domain",
    },
];
