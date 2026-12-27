service_policy! {
    "eks-auth", Vec::new();
    deny {
        AssumeRoleForPodIdentity => Secret,
    }
}
