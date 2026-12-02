use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "appmonetization" => {
        "ListApps" => "AWS::ApiOnly::AppMonetizationApp",
        "ListOneTimePrices" => "AWS::ApiOnly::AppMonetizationOneTimePrice",
        "ListPlans" => "AWS::ApiOnly::AppMonetizationPlan",
    },
    "appstream" => {
        "ListExportImageTasks" => "AWS::ApiOnly::AppStreamExportImageTask",
    },
    "appsync" => {
        "GetApi" => "AWS::AppSync::Api",
        "GetDomainName" => "AWS::AppSync::DomainName",
        "GetGraphqlApi" => "AWS::AppSync::GraphQLApi",
        "ListApis" => "AWS::AppSync::Api",
        "ListChannelNamespaces" => "AWS::AppSync::ChannelNamespace",
        "ListDomainNames" => "AWS::AppSync::DomainName",
        "ListGraphqlApis" => "AWS::AppSync::GraphQLApi",
    },
    "arc-region-switch" => {
        "ListPlans" => "AWS::ARCRegionSwitch::Plan",
    },
    "arc-zonal-shift" => {
        "ListManagedResources" => "AWS::ApiOnly::ARCZonalShiftManagedResource",
        "ListZonalShifts" => "AWS::ApiOnly::ARCZonalShiftZonalShift",
    },
    "athena" => {
        "ListCapacityReservations" => "AWS::Athena::CapacityReservation",
        "ListDataCatalogs" => "AWS::Athena::DataCatalog",
        "ListWorkGroups" => "AWS::Athena::WorkGroup",
    },
    "auditmanager" => {
        "ListAssessmentReports" => "AWS::ApiOnly::AuditManagerAssessmentReport",
        "ListAssessments" => "AWS::AuditManager::Assessment",
    },
    "auto-scaling-plans" => {
        "DescribeScalingPlans" => "AWS::AutoScalingPlans::ScalingPlan",
    },
    "auto-scaling" => {
        "DescribeAutoScalingGroups" => "AWS::AutoScaling::AutoScalingGroup",
        "DescribeAutoScalingInstances" => "AWS::EC2::Instance",
        "DescribeNotificationConfigurations" => "AWS::ApiOnly::AutoScalingNotificationConfiguration",
        "DescribePolicies" => "AWS::AutoScaling::ScalingPolicy",
        "DescribeScheduledActions" => "AWS::AutoScaling::ScheduledAction",
        "DescribeWarmPool" => "AWS::EC2::Instance",
    },
];
