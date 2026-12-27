use super::support::{Review, decisions};
decisions! {
    "DescribeAccountHealth" => Review::summary("Returns the number of open reactive insights, the number of open proactive insights, and the number of metrics analyzed in your Amazon Web Services account."),
    "DescribeEventSourcesConfig" => Review::summary("Returns the integration status of services that are integrated with DevOps Guru as Consumer via EventBridge."),
    "DescribeFeedback" => Review::summary("Returns the most recent feedback submitted in the current Amazon Web Services account and Region."),
    "DescribeOrganizationHealth" => Review::summary("Returns active insights, predictive insights, and resource hours analyzed in last hour."),
    "DescribeServiceIntegration" => Review::summary("Returns the integration status of services that are integrated with DevOps Guru."),
    "GetCostEstimation" => Review::summary("Returns an estimate of the monthly cost for DevOps Guru to analyze your Amazon Web Services resources."),
    "ListMonitoredResources" => Review::summary("Returns the list of all log groups that are being monitored and tagged by DevOps Guru."),
    "PutFeedback" => Review::summary("Collects customer feedback about the specified insight."),
    "UpdateEventSourcesConfig" => Review::summary("Enables or disables integration with a service that can be integrated with DevOps Guru."),
}
