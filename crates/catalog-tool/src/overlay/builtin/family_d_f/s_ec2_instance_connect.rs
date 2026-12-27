service_policy! {
    "ec2-instance-connect", Vec::new();
    deny {
        SendSSHPublicKey => Mutating,
        SendSerialConsoleSSHPublicKey => Mutating,
    }
}
