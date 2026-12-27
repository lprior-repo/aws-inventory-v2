use super::policy;

reviewed_service! {
    "keyspacesstreams", vec![regional!(ListStreams => "streams", arn("streamArn"), policy::NEXT_LOWER)?];
    defer "Only CDC stream metadata is enumerated; record retrieval and record-position capabilities are denied. Shard-level metadata detail is not yet planned." => [GetStream];
    Content => [GetRecords GetShardIterator];
}
