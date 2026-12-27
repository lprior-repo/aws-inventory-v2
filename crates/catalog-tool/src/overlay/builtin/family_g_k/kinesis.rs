use super::policy;

reviewed_service! {
    "kinesis", vec![
        regional!(ListStreams => "StreamSummaries", arn("StreamARN"), policy::NEXT)?,
        regional!(ListChannels => "ChannelSummaries", arn("ChannelARN"), policy::NEXT)?,
        (
            "ListStreamConsumers",
            policy::bound_listing(
                "Consumers",
                policy::arn("ConsumerARN")?,
                policy::NEXT,
                "StreamARN",
                "ListStreams",
                "StreamARN",
                &["ConsumerARN"],
            )?,
        ),
        (
            "DescribeStreamSummary",
            policy::bound_listing(
                "StreamDescriptionSummary",
                policy::arn("StreamARN")?,
                None,
                "StreamARN",
                "ListStreams",
                "StreamARN",
                &["StreamARN"],
            )?,
        ),
    ];
    defer "Stream/channel summaries, stream-bound consumers and stream-summary detail are metadata. Record retrieval/iterators are denied. Remaining shards, policies and tag traversal are not approved." => [
        DescribeAccountSettings DescribeChannel DescribeLimits DescribeQueue DescribeStream
        DescribeStreamConsumer GetResourcePolicy ListShards ListQueues ListTagsForResource
        ListTagsForStream
    ];
    Mutating => [
        AcknowledgeDeadLetterQueueRecords AcknowledgeQueueRecords AddTagsToStream CreateChannel
        CreateQueue CreateStream DecreaseStreamRetentionPeriod DeleteChannel DeleteQueue
        DeleteResourcePolicy DeleteStream DeregisterStreamConsumer DisableEnhancedMonitoring
        EnableEnhancedMonitoring IncreaseStreamRetentionPeriod MergeShards PutRecord PutRecords
        PutResourcePolicy RegisterStreamConsumer RemoveTagsFromStream RestoreDeadLetterQueueRecords
        SplitShard StartStreamEncryption StopStreamEncryption SubscribeToShard TagResource UntagResource
        UpdateAccountSettings UpdateChannel UpdateDeadLetterQueueRecordsVisibility UpdateMaxRecordSize
        UpdateQueue UpdateQueueRecordsVisibility UpdateShardCount UpdateStreamMode
        UpdateStreamRecordDistributionStrategy UpdateStreamWarmThroughput
    ];
    Content => [
        GetRecords GetShardIterator ReceiveDeadLetterQueueRecords ReceiveQueueRecords
    ];
}
