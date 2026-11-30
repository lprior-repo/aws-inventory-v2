use crate::kind_map::ApiOnlyMapping;

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::OmicsAnnotationImportJob",
        reason: "Distinct API-managed OmicsAnnotationImportJob resource identified by jobId in omics ListAnnotationImportJobs annotationImportJobs. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::OmicsRunBatch",
        reason: "Distinct API-managed OmicsRunBatch resource identified by batchId in omics ListBatch items. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::OmicsConfiguration",
        reason: "Distinct API-managed OmicsConfiguration resource identified by arn in omics ListConfigurations items. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::OmicsVariantImportJob",
        reason: "Distinct API-managed OmicsVariantImportJob resource identified by jobId in omics ListVariantImportJobs variantImportJobs. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::OmicsRun",
        reason: "Distinct API-managed OmicsRun resource identified by arn in omics ListRuns items. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::NetworkSecurityManagerDeploymentSnapshot",
        reason: "Distinct API-managed NetworkSecurityManagerDeploymentSnapshot resource identified by deploymentIdentifier,deploymentSnapshotId in network-security-manager ListDeploymentSnapshots deploymentSnapshotSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::NetworkSecurityManagerResourceSyncStatus",
        reason: "Distinct API-managed NetworkSecurityManagerResourceSyncStatus resource identified by deploymentIdentifier,arn in network-security-manager ListResourceSynchronizationStatuses resourceSynchronizationStatuses. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::NetworkSecurityManagerPolicySnapshot",
        reason: "Distinct API-managed NetworkSecurityManagerPolicySnapshot resource identified by policyIdentifier,policySnapshotId in network-security-manager ListPolicySnapshots policySnapshotSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::NetworkSecurityManagerRuleSnapshot",
        reason: "Distinct API-managed NetworkSecurityManagerRuleSnapshot resource identified by ruleIdentifier,ruleSnapshotId in network-security-manager ListRuleSnapshots ruleSnapshotSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::NetworkSecurityManagerScopeSnapshot",
        reason: "Distinct API-managed NetworkSecurityManagerScopeSnapshot resource identified by scopeIdentifier,scopeSnapshotId in network-security-manager ListScopeSnapshots scopeSnapshotSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ManagedNotificationEvent",
        reason: "Distinct API-managed ManagedNotificationEvent resource identified by arn in notifications ListManagedNotificationEvents managedNotificationEvents. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::NotificationEvent",
        reason: "Distinct API-managed NotificationEvent resource identified by arn in notifications ListNotificationEvents notificationEvents. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ManagedNotificationChannelAssociation",
        reason: "Distinct API-managed ManagedNotificationChannelAssociation resource identified by arn in notifications ListManagedNotificationChannelAssociations managedNotificationChannelAssociations. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::FlatRatePricingSubscription",
        reason: "FlatRatePricingSubscription is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LakeFormationTagExpression",
        reason: "LakeFormationTagExpression is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LambdaMicrovm",
        reason: "LambdaMicrovm is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LexV1Bot",
        reason: "Legacy Lex V1 bot names and versions are not AWS::Lex::Bot: the pinned CFN type models Lex V2 bot IDs.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LinuxSubscription",
        reason: "LinuxSubscription is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LinuxSubscriptionInstance",
        reason: "LinuxSubscriptionInstance is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LinuxSubscriptionProvider",
        reason: "LinuxSubscriptionProvider is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LookoutEquipmentDataset",
        reason: "LookoutEquipmentDataset is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LookoutEquipmentLabelGroup",
        reason: "LookoutEquipmentLabelGroup is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LookoutEquipmentModel",
        reason: "LookoutEquipmentModel is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::LookoutEquipmentRetrainingScheduler",
        reason: "LookoutEquipmentRetrainingScheduler is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MachineLearningBatchPrediction",
        reason: "MachineLearningBatchPrediction is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MachineLearningEvaluation",
        reason: "MachineLearningEvaluation is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MachineLearningModel",
        reason: "MachineLearningModel is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MacieClassificationJob",
        reason: "MacieClassificationJob is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ManagedBlockchainNetwork",
        reason: "ManagedBlockchainNetwork is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ManagedNotificationConfiguration",
        reason: "ManagedNotificationConfiguration is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MigrationStrategyAnalyzableServer",
        reason: "MigrationStrategyAnalyzableServer is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MigrationStrategyApplicationComponent",
        reason: "MigrationStrategyApplicationComponent is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MigrationStrategyImportFileTask",
        reason: "MigrationStrategyImportFileTask is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MigrationStrategyServer",
        reason: "MigrationStrategyServer is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MarketplaceAgreement",
        reason: "MarketplaceAgreement is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MediaLiveInputDevice",
        reason: "MediaLiveInputDevice is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MediaPackageVodAsset",
        reason: "MediaPackageVodAsset is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MigrationApplicationState",
        reason: "MigrationApplicationState is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    },
];
