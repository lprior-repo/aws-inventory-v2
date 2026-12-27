service_decisions! {
    defer {}
    deny {
        Secret => [GetRoleCredentials],
        Mutating => [Logout],
    }
}
