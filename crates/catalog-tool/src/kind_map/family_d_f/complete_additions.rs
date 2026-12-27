use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{CfnMapping, MappingSource};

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
    api_only: api_only_rows![
        "AWS::ApiOnly::DeadlineVolume" => "Fleet persistent-volume metadata identifies an owned volume, not its block contents; no pinned CFN type.",
        "AWS::ApiOnly::EVSHost" => "EVS ESX host infrastructure is distinct from its environment and EC2 instance reference; no pinned CFN host type.",
        "AWS::ApiOnly::EVSConnector" => "EVS environment connector metadata identifies an appliance connector, not the referenced secret value; no pinned CFN connector type.",
        "AWS::ApiOnly::EVSVlan" => "EVS environment and native numeric VLAN ID identify owned network configuration, not network traffic; no pinned CFN VLAN type.",
        "AWS::ApiOnly::EntityResolutionIdMappingJob" => "ID-mapping job status and timestamps are distinct from workflow configuration and matched record contents; no pinned CFN job type.",
        "AWS::ApiOnly::EntityResolutionMatchingJob" => "Matching job status and timestamps are distinct from workflow configuration and matched record contents; no pinned CFN job type.",
        "AWS::ApiOnly::FISExperimentTargetAccountConfiguration" => "Experiment target-account snapshot is distinct from template target-account configuration; no pinned CFN experiment snapshot type.",
        "AWS::ApiOnly::FMSResourceSetMembership" => "Resource-set and URI identify a membership association, not proof the referenced foreign resource was collected; no pinned CFN membership type.",
        "AWS::ApiOnly::FraudDetectorDetectorVersion" => "Detector version lifecycle summary is distinct from detector definition, rules, events and predictions; no pinned CFN detector version type.",
    ],
    operations: operation_rows![
        "deadline" => {
            "ListLimits" => "AWS::Deadline::Limit",
            "ListBudgets" => "AWS::Deadline::Budget",
            "ListStorageProfiles" => "AWS::Deadline::StorageProfile",
            "ListQueueEnvironments" => "AWS::Deadline::QueueEnvironment",
            "ListQueueFleetAssociations" => "AWS::Deadline::QueueFleetAssociation",
            "ListQueueLimitAssociations" => "AWS::Deadline::QueueLimitAssociation",
            "ListVolumes" => "AWS::ApiOnly::DeadlineVolume",
        },
        "evs" => {
            "ListEnvironmentHosts" => "AWS::ApiOnly::EVSHost",
            "ListEnvironmentConnectors" => "AWS::ApiOnly::EVSConnector",
        },
        "datazone" => {
            "ListProjectProfiles" => "AWS::DataZone::ProjectProfile",
        },
        "entityresolution" => {
            "ListIdMappingJobs" => "AWS::ApiOnly::EntityResolutionIdMappingJob",
            "ListMatchingJobs" => "AWS::ApiOnly::EntityResolutionMatchingJob",
        },
        "fis" => {
            "ListTargetAccountConfigurations" => "AWS::FIS::TargetAccountConfiguration",
        },
        "evs" => {
            "ListEnvironmentVlans" => "AWS::ApiOnly::EVSVlan",
        },
        "fis" => {
            "ListExperimentTargetAccountConfigurations" => "AWS::ApiOnly::FISExperimentTargetAccountConfiguration",
        },
        "fms" => {
            "GetNotificationChannel" => "AWS::FMS::NotificationChannel",
            "ListResourceSetResources" => "AWS::ApiOnly::FMSResourceSetMembership",
        },
        "frauddetector" => {
            "DescribeDetector" => "AWS::ApiOnly::FraudDetectorDetectorVersion",
        },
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
