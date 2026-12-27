service_decisions! {
    defer {}
    deny {
        Paid => [BatchExecuteStatement, ExecuteSql, ExecuteStatement],
        Mutating => [BeginTransaction],
    }
}
