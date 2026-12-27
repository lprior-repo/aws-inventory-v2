service_decisions! {
    defer {}
    deny {
        Paid => [BatchGetRecord, GetRecord],
        Content => [BatchWriteRecord, ListRecords],
        Mutating => [DeleteRecord, PutRecord, UpdateRecord],
    }
}
