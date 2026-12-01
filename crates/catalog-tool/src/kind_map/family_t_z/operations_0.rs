use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("textract", "ListAdapters", "AWS::Textract::Adapter"),
    operation(
        "textract",
        "ListAdapterVersions",
        "AWS::ApiOnly::TextractAdapterVersion",
    ),
    operation("textract", "ListProjects", "AWS::ApiOnly::TextractProject"),
    operation(
        "timestream-influxdb",
        "ListDbBackups",
        "AWS::Timestream::InfluxDBBackup",
    ),
    operation(
        "timestream-influxdb",
        "ListDbClusters",
        "AWS::Timestream::InfluxDBCluster",
    ),
    operation(
        "timestream-influxdb",
        "ListDbInstances",
        "AWS::Timestream::InfluxDBInstance",
    ),
    operation(
        "timestream-influxdb",
        "ListDbParameterGroups",
        "AWS::ApiOnly::TimestreamInfluxDBParameterGroup",
    ),
    operation(
        "transcribe",
        "ListVocabularies",
        "AWS::Transcribe::Vocabulary",
    ),
    operation(
        "transcribe",
        "ListMedicalVocabularies",
        "AWS::Transcribe::MedicalVocabulary",
    ),
    operation(
        "transcribe",
        "ListVocabularyFilters",
        "AWS::Transcribe::VocabularyFilter",
    ),
    operation("transfer", "DescribeAgreement", "AWS::Transfer::Agreement"),
    operation("transfer", "ListCertificates", "AWS::Transfer::Certificate"),
    operation("transfer", "ListConnectors", "AWS::Transfer::Connector"),
    operation("transfer", "ListProfiles", "AWS::Transfer::Profile"),
    operation("transfer", "ListServers", "AWS::Transfer::Server"),
    operation("transfer", "ListWebApps", "AWS::Transfer::WebApp"),
    operation("transfer", "ListWorkflows", "AWS::Transfer::Workflow"),
    operation(
        "translate",
        "ListParallelData",
        "AWS::Translate::ParallelData",
    ),
    operation(
        "translate",
        "ListTerminologies",
        "AWS::Translate::Terminology",
    ),
    operation(
        "verifiedpermissions",
        "ListPolicyStores",
        "AWS::VerifiedPermissions::PolicyStore",
    ),
    operation(
        "verifiedpermissions",
        "ListPolicyStoreAliases",
        "AWS::VerifiedPermissions::PolicyStoreAlias",
    ),
    operation("voice-id", "ListDomains", "AWS::VoiceID::Domain"),
];
