use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query("ListStreams", "StreamSummaries", "StreamARN", policy::NEXT)?,
        policy::regional_arn_query(
            "ListChannels",
            "ChannelSummaries",
            "ChannelARN",
            policy::NEXT,
        )?,
        (
            "ListStreamConsumers",
            policy::query(
                policy::bind(
                    policy::enumerate("Consumers", policy::arn("ConsumerARN")?, policy::NEXT)?,
                    "StreamARN",
                    "ListStreams",
                    "StreamARN",
                )?,
                &["ConsumerARN"],
            )?,
        ),
        (
            "DescribeStreamSummary",
            policy::query(
                policy::bind(
                    policy::enumerate("StreamDescriptionSummary", policy::arn("StreamARN")?, None)?,
                    "StreamARN",
                    "ListStreams",
                    "StreamARN",
                )?,
                &["StreamARN"],
            )?,
        ),
    ];
    policy::finish(
        "kinesis",
        approved,
        DEFERRED,
        "Stream/channel summaries, stream-bound consumers and stream-summary detail are metadata. Record retrieval/iterators are denied. Remaining shards, policies and tag traversal are not approved.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    DescribeAccountSettings DescribeChannel DescribeLimits DescribeQueue DescribeStream DescribeStreamConsumer
    GetResourcePolicy ListShards ListQueues ListTagsForResource ListTagsForStream
];

const MUTATING: &[&str] = ops![
    AcknowledgeDeadLetterQueueRecords AcknowledgeQueueRecords AddTagsToStream CreateChannel CreateQueue CreateStream
    DecreaseStreamRetentionPeriod DeleteChannel DeleteQueue DeleteResourcePolicy DeleteStream DeregisterStreamConsumer
    DisableEnhancedMonitoring EnableEnhancedMonitoring IncreaseStreamRetentionPeriod MergeShards PutRecord PutRecords
    PutResourcePolicy RegisterStreamConsumer RemoveTagsFromStream RestoreDeadLetterQueueRecords SplitShard StartStreamEncryption
    StopStreamEncryption SubscribeToShard TagResource UntagResource UpdateAccountSettings UpdateChannel
    UpdateDeadLetterQueueRecordsVisibility UpdateMaxRecordSize UpdateQueue UpdateQueueRecordsVisibility UpdateShardCount UpdateStreamMode
    UpdateStreamRecordDistributionStrategy UpdateStreamWarmThroughput
];

const CONTENT: &[&str] = ops![
    GetRecords GetShardIterator ReceiveDeadLetterQueueRecords ReceiveQueueRecords
];
