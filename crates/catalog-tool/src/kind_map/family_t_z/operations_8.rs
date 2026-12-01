use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "vpc-lattice",
        "GetServiceNetworkServiceAssociation",
        "AWS::VpcLattice::ServiceNetworkServiceAssociation",
    ),
    operation(
        "vpc-lattice",
        "GetServiceNetworkVpcAssociation",
        "AWS::VpcLattice::ServiceNetworkVpcAssociation",
    ),
    operation(
        "transcribe",
        "ListCallAnalyticsJobs",
        "AWS::ApiOnly::TranscribeCallAnalyticsJob",
    ),
    operation(
        "transcribe",
        "ListMedicalScribeJobs",
        "AWS::ApiOnly::TranscribeMedicalScribeJob",
    ),
    operation(
        "transcribe",
        "ListMedicalTranscriptionJobs",
        "AWS::ApiOnly::TranscribeMedicalTranscriptionJob",
    ),
    operation(
        "transcribe",
        "ListTranscriptionJobs",
        "AWS::ApiOnly::TranscribeTranscriptionJob",
    ),
    operation(
        "translate",
        "ListTextTranslationJobs",
        "AWS::ApiOnly::TranslateTextTranslationJob",
    ),
    operation(
        "timestream-influxdb",
        "ListDbInstancesForCluster",
        "AWS::Timestream::InfluxDBInstance",
    ),
    operation(
        "transcribe",
        "DescribeLanguageModel",
        "AWS::ApiOnly::TranscribeLanguageModel",
    ),
    operation(
        "transcribe",
        "GetCallAnalyticsCategory",
        "AWS::Transcribe::CallAnalyticsCategory",
    ),
    operation(
        "translate",
        "DescribeTextTranslationJob",
        "AWS::ApiOnly::TranslateTextTranslationJob",
    ),
    operation("voice-id", "DescribeDomain", "AWS::VoiceID::Domain"),
    operation(
        "workspaces",
        "GetAccountLink",
        "AWS::ApiOnly::WorkSpacesAccountLink",
    ),
    operation(
        "workspaces-web",
        "GetPortalServiceProviderMetadata",
        "AWS::WorkSpacesWeb::Portal",
    ),
    operation(
        "timestream-write",
        "ListDatabases",
        "AWS::Timestream::Database",
    ),
    operation(
        "timestream-write",
        "DescribeDatabase",
        "AWS::Timestream::Database",
    ),
    operation("timestream-write", "ListTables", "AWS::Timestream::Table"),
    operation(
        "timestream-write",
        "DescribeTable",
        "AWS::Timestream::Table",
    ),
    operation(
        "timestream-write",
        "ListBatchLoadTasks",
        "AWS::ApiOnly::TimestreamBatchLoadTask",
    ),
    operation(
        "timestream-write",
        "DescribeBatchLoadTask",
        "AWS::ApiOnly::TimestreamBatchLoadTask",
    ),
    operation(
        "timestream-query",
        "ListScheduledQueries",
        "AWS::Timestream::ScheduledQuery",
    ),
    operation(
        "timestream-query",
        "DescribeScheduledQuery",
        "AWS::Timestream::ScheduledQuery",
    ),
    operation("wafv2", "ListIPSets", "AWS::WAFv2::IPSet"),
    operation("wafv2", "GetIPSet", "AWS::WAFv2::IPSet"),
    operation(
        "wafv2",
        "ListLoggingConfigurations",
        "AWS::WAFv2::LoggingConfiguration",
    ),
    operation(
        "wafv2",
        "GetLoggingConfiguration",
        "AWS::WAFv2::LoggingConfiguration",
    ),
    operation(
        "wafv2",
        "ListManagedRuleSets",
        "AWS::ApiOnly::Wafv2ManagedRuleSet",
    ),
    operation(
        "wafv2",
        "GetManagedRuleSet",
        "AWS::ApiOnly::Wafv2ManagedRuleSet",
    ),
    operation(
        "wafv2",
        "ListRegexPatternSets",
        "AWS::WAFv2::RegexPatternSet",
    ),
    operation("wafv2", "GetRegexPatternSet", "AWS::WAFv2::RegexPatternSet"),
    operation("wafv2", "ListRuleGroups", "AWS::WAFv2::RuleGroup"),
    operation("wafv2", "GetRuleGroup", "AWS::WAFv2::RuleGroup"),
    operation("wafv2", "ListWebACLs", "AWS::WAFv2::WebACL"),
    operation("wafv2", "GetWebACL", "AWS::WAFv2::WebACL"),
    operation("transfer", "ListAccesses", "AWS::ApiOnly::TransferAccess"),
    operation("transfer", "DescribeAccess", "AWS::ApiOnly::TransferAccess"),
    operation("transfer", "DescribeUser", "AWS::Transfer::User"),
    operation("transfer", "DescribeHostKey", "AWS::Transfer::HostKey"),
    operation(
        "workspaces-web",
        "ListTrustStoreCertificates",
        "AWS::ApiOnly::WorkSpacesWebTrustStoreCertificate",
    ),
    operation(
        "workspaces-web",
        "GetTrustStoreCertificate",
        "AWS::ApiOnly::WorkSpacesWebTrustStoreCertificate",
    ),
];
