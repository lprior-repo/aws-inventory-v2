use super::support::{Review, decisions};
decisions! {
    "DescribeAccountLimits" => Review::summary("Describes the current Elastic Load Balancing resource limits for your AWS account."),
    "DescribeLoadBalancerPolicies" => Review::summary("Describes the specified policies."),
    "DescribeLoadBalancerPolicyTypes" => Review::summary("Describes the specified load balancer policy types or all load balancer policy types."),
}
