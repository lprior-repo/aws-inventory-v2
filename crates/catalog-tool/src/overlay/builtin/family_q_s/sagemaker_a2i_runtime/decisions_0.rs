service_decisions! {
    defer {}
    deny {
        Mutating => [DeleteHumanLoop, StopHumanLoop],
        Content => [DescribeHumanLoop, ListHumanLoops],
        Paid => [StartHumanLoop],
    }
}
