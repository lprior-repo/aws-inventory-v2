use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "savingsplans" => {
        "DescribeSavingsPlans" => "AWS::ApiOnly::SavingsPlan",
    },
    "scheduler" => {
        "ListScheduleGroups" => "AWS::Scheduler::ScheduleGroup",
        "ListSchedules" => "AWS::Scheduler::Schedule",
    },
    "schemas" => {
        "ListDiscoverers" => "AWS::EventSchemas::Discoverer",
        "ListRegistries" => "AWS::EventSchemas::Registry",
        "ListSchemas" => "AWS::EventSchemas::Schema",
    },
    "secrets-manager" => {
        "ListSecrets" => "AWS::SecretsManager::Secret",
    },
    "security-ir" => {
        "ListMemberships" => "AWS::ApiOnly::SecurityIncidentResponseMembership",
    },
    "securityagent" => {
        "ListAgentSpaces" => "AWS::ApiOnly::SecurityAgentSpace",
        "ListApplications" => "AWS::ApiOnly::SecurityAgentApplication",
        "ListIntegrations" => "AWS::ApiOnly::SecurityAgentIntegration",
        "ListPrivateConnections" => "AWS::ApiOnly::SecurityAgentPrivateConnection",
        "ListSecurityRequirementPacks" => "AWS::ApiOnly::SecurityAgentRequirementPack",
        "ListTargetDomains" => "AWS::ApiOnly::SecurityAgentTargetDomain",
    },
    "securityhub" => {
        "DescribeActionTargets" => "AWS::SecurityHub::ActionTarget",
        "GetEnabledStandards" => "AWS::SecurityHub::Standard",
        "ListFindingAggregators" => "AWS::SecurityHub::FindingAggregator",
        "ListMembers" => "AWS::ApiOnly::SecurityHubMember",
        "ListConfigurationPolicies" => "AWS::SecurityHub::ConfigurationPolicy",
        "ListAutomationRules" => "AWS::SecurityHub::AutomationRule",
    },
];
