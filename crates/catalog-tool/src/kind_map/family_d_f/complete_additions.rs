use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::operation;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, MappingSource};

pub(super) const SOURCE: MappingSource<'static> = MappingSource {
    cfn: &[
        CfnMapping::canonical("AWS::Deadline::Limit"),
        CfnMapping::canonical("AWS::Deadline::Budget"),
        CfnMapping::canonical("AWS::Deadline::StorageProfile"),
        CfnMapping::canonical("AWS::Deadline::QueueEnvironment"),
        CfnMapping::canonical("AWS::Deadline::QueueFleetAssociation"),
        CfnMapping::canonical("AWS::Deadline::QueueLimitAssociation"),
        CfnMapping::canonical("AWS::DataZone::ProjectProfile"),
        CfnMapping::canonical("AWS::FIS::TargetAccountConfiguration"),
        CfnMapping::canonical("AWS::FMS::NotificationChannel"),
    ],
    api_only: &[
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::DeadlineVolume",
            reason: "Fleet persistent-volume metadata identifies an owned volume, not its block contents; no pinned CFN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EVSHost",
            reason: "EVS ESX host infrastructure is distinct from its environment and EC2 instance reference; no pinned CFN host type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EVSConnector",
            reason: "EVS environment connector metadata identifies an appliance connector, not the referenced secret value; no pinned CFN connector type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EVSVlan",
            reason: "EVS environment and native numeric VLAN ID identify owned network configuration, not network traffic; no pinned CFN VLAN type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EntityResolutionIdMappingJob",
            reason: "ID-mapping job status and timestamps are distinct from workflow configuration and matched record contents; no pinned CFN job type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::EntityResolutionMatchingJob",
            reason: "Matching job status and timestamps are distinct from workflow configuration and matched record contents; no pinned CFN job type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::FISExperimentTargetAccountConfiguration",
            reason: "Experiment target-account snapshot is distinct from template target-account configuration; no pinned CFN experiment snapshot type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::FMSResourceSetMembership",
            reason: "Resource-set and URI identify a membership association, not proof the referenced foreign resource was collected; no pinned CFN membership type.",
        },
        ApiOnlyMapping {
            kind: "AWS::ApiOnly::FraudDetectorDetectorVersion",
            reason: "Detector version lifecycle summary is distinct from detector definition, rules, events and predictions; no pinned CFN detector version type.",
        },
    ],
    operations: &[
        operation("deadline", "ListLimits", "AWS::Deadline::Limit"),
        operation("deadline", "ListBudgets", "AWS::Deadline::Budget"),
        operation(
            "deadline",
            "ListStorageProfiles",
            "AWS::Deadline::StorageProfile",
        ),
        operation(
            "deadline",
            "ListQueueEnvironments",
            "AWS::Deadline::QueueEnvironment",
        ),
        operation(
            "deadline",
            "ListQueueFleetAssociations",
            "AWS::Deadline::QueueFleetAssociation",
        ),
        operation(
            "deadline",
            "ListQueueLimitAssociations",
            "AWS::Deadline::QueueLimitAssociation",
        ),
        operation("deadline", "ListVolumes", "AWS::ApiOnly::DeadlineVolume"),
        operation("evs", "ListEnvironmentHosts", "AWS::ApiOnly::EVSHost"),
        operation(
            "evs",
            "ListEnvironmentConnectors",
            "AWS::ApiOnly::EVSConnector",
        ),
        operation(
            "datazone",
            "ListProjectProfiles",
            "AWS::DataZone::ProjectProfile",
        ),
        operation(
            "entityresolution",
            "ListIdMappingJobs",
            "AWS::ApiOnly::EntityResolutionIdMappingJob",
        ),
        operation(
            "entityresolution",
            "ListMatchingJobs",
            "AWS::ApiOnly::EntityResolutionMatchingJob",
        ),
        operation(
            "fis",
            "ListTargetAccountConfigurations",
            "AWS::FIS::TargetAccountConfiguration",
        ),
        operation("evs", "ListEnvironmentVlans", "AWS::ApiOnly::EVSVlan"),
        operation(
            "fis",
            "ListExperimentTargetAccountConfigurations",
            "AWS::ApiOnly::FISExperimentTargetAccountConfiguration",
        ),
        operation(
            "fms",
            "GetNotificationChannel",
            "AWS::FMS::NotificationChannel",
        ),
        operation(
            "fms",
            "ListResourceSetResources",
            "AWS::ApiOnly::FMSResourceSetMembership",
        ),
        operation(
            "frauddetector",
            "DescribeDetector",
            "AWS::ApiOnly::FraudDetectorDetectorVersion",
        ),
    ],
    relations: relation_rows![
        request_account_region => "AWS::Deadline::Fleet" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::Deadline::Queue" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::Deadline::Limit" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::Deadline::Budget" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::Deadline::StorageProfile" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::Deadline::QueueEnvironment" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::Deadline::QueueFleetAssociation" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::Deadline::QueueLimitAssociation" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::ApiOnly::DeadlineVolume" => "farmId" => "AWS::Deadline::Farm" => "farmId" => "IN_FARM",
        request_account_region => "AWS::ApiOnly::EVSHost" => "environmentId" => "AWS::EVS::Environment" => "environmentId" => "IN_ENVIRONMENT",
        request_account_region => "AWS::ApiOnly::EVSConnector" => "environmentId" => "AWS::EVS::Environment" => "environmentId" => "IN_ENVIRONMENT",
        request_account_region => "AWS::DataZone::ProjectProfile" => "domainIdentifier" => "AWS::DataZone::Domain" => "id" => "IN_DOMAIN",
        request_account_region => "AWS::ApiOnly::EntityResolutionIdMappingJob" => "workflowName" => "AWS::EntityResolution::IdMappingWorkflow" => "workflowName" => "IN_WORKFLOW",
        request_account_region => "AWS::ApiOnly::EntityResolutionMatchingJob" => "workflowName" => "AWS::EntityResolution::MatchingWorkflow" => "workflowName" => "IN_WORKFLOW",
        request_account_region => "AWS::FIS::TargetAccountConfiguration" => "experimentTemplateId" => "AWS::FIS::ExperimentTemplate" => "id" => "IN_TEMPLATE",
        request_account_region => "AWS::ApiOnly::FISExperimentTargetAccountConfiguration" => "experimentId" => "AWS::ApiOnly::FISExperiment" => "id" => "IN_EXPERIMENT",
        request_account_region => "AWS::ApiOnly::FMSResourceSetMembership" => "Identifier" => "AWS::FMS::ResourceSet" => "Id" => "IN_RESOURCE_SET",
        request_account_region => "AWS::ApiOnly::EVSVlan" => "environmentId" => "AWS::EVS::Environment" => "environmentId" => "IN_ENVIRONMENT",
        request_account_region => "AWS::ApiOnly::FraudDetectorDetectorVersion" => "detectorId" => "AWS::FraudDetector::Detector" => "detectorId" => "IN_DETECTOR",
        selected_account_region => "AWS::ApiOnly::EVSConnector" => "secretArn" => "AWS::SecretsManager::Secret" => "ARN" => "USES_SECRET",
        selected_account_region => "AWS::FMS::NotificationChannel" => "SnsTopicArn" => "AWS::SNS::Topic" => "TopicArn" => "NOTIFIES_TOPIC",
        selected_account => "AWS::FMS::NotificationChannel" => "SnsRoleName" => "AWS::IAM::Role" => "Arn" => "USES_ROLE",
    ],
    ..super::super::EMPTY
};
