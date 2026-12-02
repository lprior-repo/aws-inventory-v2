use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "vpc-lattice" => {
        "GetServiceNetworkServiceAssociation" => "AWS::VpcLattice::ServiceNetworkServiceAssociation",
        "GetServiceNetworkVpcAssociation" => "AWS::VpcLattice::ServiceNetworkVpcAssociation",
    },
    "transcribe" => {
        "ListCallAnalyticsJobs" => "AWS::ApiOnly::TranscribeCallAnalyticsJob",
        "ListMedicalScribeJobs" => "AWS::ApiOnly::TranscribeMedicalScribeJob",
        "ListMedicalTranscriptionJobs" => "AWS::ApiOnly::TranscribeMedicalTranscriptionJob",
        "ListTranscriptionJobs" => "AWS::ApiOnly::TranscribeTranscriptionJob",
    },
    "translate" => {
        "ListTextTranslationJobs" => "AWS::ApiOnly::TranslateTextTranslationJob",
    },
    "timestream-influxdb" => {
        "ListDbInstancesForCluster" => "AWS::Timestream::InfluxDBInstance",
    },
    "transcribe" => {
        "DescribeLanguageModel" => "AWS::ApiOnly::TranscribeLanguageModel",
        "GetCallAnalyticsCategory" => "AWS::Transcribe::CallAnalyticsCategory",
    },
    "translate" => {
        "DescribeTextTranslationJob" => "AWS::ApiOnly::TranslateTextTranslationJob",
    },
    "voice-id" => {
        "DescribeDomain" => "AWS::VoiceID::Domain",
    },
    "workspaces" => {
        "GetAccountLink" => "AWS::ApiOnly::WorkSpacesAccountLink",
    },
    "workspaces-web" => {
        "GetPortalServiceProviderMetadata" => "AWS::WorkSpacesWeb::Portal",
    },
    "timestream-write" => {
        "ListDatabases" => "AWS::Timestream::Database",
        "DescribeDatabase" => "AWS::Timestream::Database",
        "ListTables" => "AWS::Timestream::Table",
        "DescribeTable" => "AWS::Timestream::Table",
        "ListBatchLoadTasks" => "AWS::ApiOnly::TimestreamBatchLoadTask",
        "DescribeBatchLoadTask" => "AWS::ApiOnly::TimestreamBatchLoadTask",
    },
    "timestream-query" => {
        "ListScheduledQueries" => "AWS::Timestream::ScheduledQuery",
        "DescribeScheduledQuery" => "AWS::Timestream::ScheduledQuery",
    },
    "wafv2" => {
        "ListIPSets" => "AWS::WAFv2::IPSet",
        "GetIPSet" => "AWS::WAFv2::IPSet",
        "ListLoggingConfigurations" => "AWS::WAFv2::LoggingConfiguration",
        "GetLoggingConfiguration" => "AWS::WAFv2::LoggingConfiguration",
        "ListManagedRuleSets" => "AWS::ApiOnly::Wafv2ManagedRuleSet",
        "GetManagedRuleSet" => "AWS::ApiOnly::Wafv2ManagedRuleSet",
        "ListRegexPatternSets" => "AWS::WAFv2::RegexPatternSet",
        "GetRegexPatternSet" => "AWS::WAFv2::RegexPatternSet",
        "ListRuleGroups" => "AWS::WAFv2::RuleGroup",
        "GetRuleGroup" => "AWS::WAFv2::RuleGroup",
        "ListWebACLs" => "AWS::WAFv2::WebACL",
        "GetWebACL" => "AWS::WAFv2::WebACL",
    },
    "transfer" => {
        "ListAccesses" => "AWS::ApiOnly::TransferAccess",
        "DescribeAccess" => "AWS::ApiOnly::TransferAccess",
        "DescribeUser" => "AWS::Transfer::User",
        "DescribeHostKey" => "AWS::Transfer::HostKey",
    },
    "workspaces-web" => {
        "ListTrustStoreCertificates" => "AWS::ApiOnly::WorkSpacesWebTrustStoreCertificate",
        "GetTrustStoreCertificate" => "AWS::ApiOnly::WorkSpacesWebTrustStoreCertificate",
    },
];
