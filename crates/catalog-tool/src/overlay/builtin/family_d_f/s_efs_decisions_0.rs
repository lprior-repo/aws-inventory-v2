pub(super) const ENTRIES: &[(&str, &str)] = &[
    (
        "DescribeAccountPreferences",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Returns the account preferences settings for the Amazon Web Services account associated with the user making the request, in the current Amazon Web Services Region.",
    ),
    (
        "DescribeMountTargetSecurityGroups",
        "SecurityGroups contains only strings; response lacks MountTargetId. Runtime identity cannot include bound request parent, so associations would alias across mount targets. Pinned operation: Returns the security groups currently in effect for a mount target.",
    ),
];
