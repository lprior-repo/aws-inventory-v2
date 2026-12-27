service_decisions! {
    defer {}
    deny {
        Secret => [CreateToken, CreateTokenWithIAM, RegisterClient],
        Mutating => [StartDeviceAuthorization],
    }
}
