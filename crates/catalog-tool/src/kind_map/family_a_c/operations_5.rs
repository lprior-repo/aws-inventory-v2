use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "appmonetization",
        "ListApps",
        "AWS::ApiOnly::AppMonetizationApp",
    ),
    operation(
        "appmonetization",
        "ListOneTimePrices",
        "AWS::ApiOnly::AppMonetizationOneTimePrice",
    ),
    operation(
        "appmonetization",
        "ListPlans",
        "AWS::ApiOnly::AppMonetizationPlan",
    ),
    operation(
        "appstream",
        "ListExportImageTasks",
        "AWS::ApiOnly::AppStreamExportImageTask",
    ),
    operation("appsync", "GetApi", "AWS::AppSync::Api"),
    operation("appsync", "GetDomainName", "AWS::AppSync::DomainName"),
    operation("appsync", "GetGraphqlApi", "AWS::AppSync::GraphQLApi"),
    operation("appsync", "ListApis", "AWS::AppSync::Api"),
    operation(
        "appsync",
        "ListChannelNamespaces",
        "AWS::AppSync::ChannelNamespace",
    ),
    operation("appsync", "ListDomainNames", "AWS::AppSync::DomainName"),
    operation("appsync", "ListGraphqlApis", "AWS::AppSync::GraphQLApi"),
    operation(
        "arc-region-switch",
        "ListPlans",
        "AWS::ARCRegionSwitch::Plan",
    ),
    operation(
        "arc-zonal-shift",
        "ListManagedResources",
        "AWS::ApiOnly::ARCZonalShiftManagedResource",
    ),
    operation(
        "arc-zonal-shift",
        "ListZonalShifts",
        "AWS::ApiOnly::ARCZonalShiftZonalShift",
    ),
    operation(
        "athena",
        "ListCapacityReservations",
        "AWS::Athena::CapacityReservation",
    ),
    operation("athena", "ListDataCatalogs", "AWS::Athena::DataCatalog"),
    operation("athena", "ListWorkGroups", "AWS::Athena::WorkGroup"),
    operation(
        "auditmanager",
        "ListAssessmentReports",
        "AWS::ApiOnly::AuditManagerAssessmentReport",
    ),
    operation(
        "auditmanager",
        "ListAssessments",
        "AWS::AuditManager::Assessment",
    ),
    operation(
        "auto-scaling-plans",
        "DescribeScalingPlans",
        "AWS::AutoScalingPlans::ScalingPlan",
    ),
    operation(
        "auto-scaling",
        "DescribeAutoScalingGroups",
        "AWS::AutoScaling::AutoScalingGroup",
    ),
    operation(
        "auto-scaling",
        "DescribeAutoScalingInstances",
        "AWS::EC2::Instance",
    ),
    operation(
        "auto-scaling",
        "DescribeNotificationConfigurations",
        "AWS::ApiOnly::AutoScalingNotificationConfiguration",
    ),
    operation(
        "auto-scaling",
        "DescribePolicies",
        "AWS::AutoScaling::ScalingPolicy",
    ),
    operation(
        "auto-scaling",
        "DescribeScheduledActions",
        "AWS::AutoScaling::ScheduledAction",
    ),
    operation("auto-scaling", "DescribeWarmPool", "AWS::EC2::Instance"),
];
