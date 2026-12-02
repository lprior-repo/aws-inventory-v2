use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "mwaa" => {
        "ListEnvironments" => "AWS::MWAA::Environment",
    },
    "mwaa-serverless" => {
        "ListWorkflows" => "AWS::ApiOnly::MwaaServerlessWorkflow",
    },
    "neptune-graph" => {
        "ListGraphs" => "AWS::NeptuneGraph::Graph",
        "ListGraphSnapshots" => "AWS::NeptuneGraph::GraphSnapshot",
    },
    "neptune" => {
        "DescribeDBClusters" => "AWS::Neptune::DBCluster",
        "DescribeDBClusterEndpoints" => "AWS::ApiOnly::NeptuneClusterEndpoint",
        "DescribeDBClusterParameterGroups" => "AWS::Neptune::DBClusterParameterGroup",
        "DescribeDBParameterGroups" => "AWS::Neptune::DBParameterGroup",
        "DescribeDBSubnetGroups" => "AWS::Neptune::DBSubnetGroup",
        "DescribeDBClusterSnapshots" => "AWS::ApiOnly::NeptuneClusterSnapshot",
        "DescribeDBInstances" => "AWS::Neptune::DBInstance",
        "DescribeEventSubscriptions" => "AWS::Neptune::EventSubscription",
        "DescribeGlobalClusters" => "AWS::Neptune::GlobalCluster",
    },
    "network-firewall" => {
        "ListFirewalls" => "AWS::NetworkFirewall::Firewall",
        "ListFirewallPolicies" => "AWS::NetworkFirewall::FirewallPolicy",
        "ListRuleGroups" => "AWS::NetworkFirewall::RuleGroup",
        "ListTLSInspectionConfigurations" => "AWS::NetworkFirewall::TLSInspectionConfiguration",
        "ListVpcEndpointAssociations" => "AWS::NetworkFirewall::VpcEndpointAssociation",
    },
    "network-security-manager" => {
        "ListScopes" => "AWS::NetworkSecurityManager::Scope",
        "ListPolicies" => "AWS::NetworkSecurityManager::Policy",
        "ListRules" => "AWS::NetworkSecurityManager::Rule",
    },
];
