use super::support::{Review, decisions};
decisions! {
    "DescribeAccountPreferences" => Review::summary("Returns the account preferences settings for the Amazon Web Services account associated with the user making the request, in the current Amazon Web Services Region."),
    "DescribeMountTargetSecurityGroups" => Review::custom("SecurityGroups contains only strings; response lacks MountTargetId. Runtime identity cannot include bound request parent, so associations would alias across mount targets.", "Returns the security groups currently in effect for a mount target."),
}
