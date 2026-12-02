use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "route53profiles" => {
        "ListProfiles" => "AWS::Route53Profiles::Profile",
        "ListProfileAssociations" => "AWS::Route53Profiles::ProfileAssociation",
        "ListProfileResourceAssociations" => "AWS::Route53Profiles::ProfileResourceAssociation",
    },
    "route53resolver" => {
        "ListResolverEndpoints" => "AWS::Route53Resolver::ResolverEndpoint",
        "ListResolverRules" => "AWS::Route53Resolver::ResolverRule",
        "ListResolverRuleAssociations" => "AWS::Route53Resolver::ResolverRuleAssociation",
        "ListResolverQueryLogConfigs" => "AWS::Route53Resolver::ResolverQueryLoggingConfig",
        "ListResolverQueryLogConfigAssociations" => "AWS::Route53Resolver::ResolverQueryLoggingConfigAssociation",
        "ListFirewallDomainLists" => "AWS::Route53Resolver::FirewallDomainList",
        "ListFirewallRuleGroups" => "AWS::Route53Resolver::FirewallRuleGroup",
        "ListFirewallRuleGroupAssociations" => "AWS::Route53Resolver::FirewallRuleGroupAssociation",
        "ListOutpostResolvers" => "AWS::ApiOnly::Route53OutpostResolver",
        "ListFirewallConfigs" => "AWS::ApiOnly::Route53FirewallConfig",
        "ListResolverConfigs" => "AWS::ApiOnly::Route53ResolverConfig",
        "ListResolverDnssecConfigs" => "AWS::Route53Resolver::ResolverDNSSECConfig",
    },
    "rtbfabric" => {
        "ListRequesterGateways" => "AWS::RTBFabric::RequesterGateway",
        "ListResponderGateways" => "AWS::RTBFabric::ResponderGateway",
    },
    "rum" => {
        "ListAppMonitors" => "AWS::RUM::AppMonitor",
    },
    "s3-control" => {
        "ListAccessPoints" => "AWS::S3::AccessPoint",
        "ListAccessPointsForObjectLambda" => "AWS::S3ObjectLambda::AccessPoint",
    },
];
