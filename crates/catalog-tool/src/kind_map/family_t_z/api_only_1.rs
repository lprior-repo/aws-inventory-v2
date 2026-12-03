use crate::kind_map::{ApiOnlyMapping, source::api_only_rows};

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::WorkSpacesBundle" => "WorkSpaces bundle configuration has a stable BundleId and no pinned CFN bundle type.",
    "AWS::ApiOnly::WorkSpacesImage" => "WorkSpaces desktop image is distinct from an EC2 Image and has no pinned CFN equivalent.",
    "AWS::ApiOnly::WorkSpacesThinClientDevice" => "Registered physical thin client device is distinct from a ThinClient Environment and has no pinned CFN device type.",
    "AWS::ApiOnly::WorkSpacesThinClientEnvironment" => "WorkSpaces Thin Client environment is distinct from a registered device and has no pinned CFN environment type.",
    "AWS::ApiOnly::XRayIndexingRule" => "XRay indexing sampling configuration is distinct from a request SamplingRule and has no pinned CFN indexing rule type.",
    "AWS::ApiOnly::TimestreamBatchLoadTask" => "Timestream ingestion batch task has a stable task ID and is distinct from Database, Table, and ScheduledQuery; no pinned CFN task type exists.",
    "AWS::ApiOnly::Wafv2ManagedRuleSet" => "WAFv2 managed rule set is a versioned managed resource distinct from a user-defined RuleGroup; no pinned CFN managed rule set type exists.",
    "AWS::ApiOnly::TransferAccess" => "Transfer external identity access is identified by ServerId and ExternalId and is distinct from a service-managed Transfer User; no pinned CFN access type exists.",
    "AWS::ApiOnly::WorkSpacesWebTrustStoreCertificate" => "Trust store certificate is identified by trustStoreArn and thumbprint, is a child of TrustStore, and has no pinned CFN certificate resource type.",
];
