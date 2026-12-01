use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListStreams",
            policy::query(
                policy::enumerate(
                    "StreamSummaries",
                    policy::arn("StreamARN")?,
                    Some(("NextToken", "NextToken")),
                )?,
                &["StreamARN"],
            )?,
        ),
        (
            "ListChannels",
            policy::query(
                policy::enumerate(
                    "ChannelSummaries",
                    policy::arn("ChannelARN")?,
                    Some(("NextToken", "NextToken")),
                )?,
                &["ChannelARN"],
            )?,
        ),
        (
            "ListStreamConsumers",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "Consumers",
                        policy::arn("ConsumerARN")?,
                        Some(("NextToken", "NextToken")),
                    )?,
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

const DEFERRED: &[&str] = &[
    "DescribeAccountSettings",
    "DescribeChannel",
    "DescribeLimits",
    "DescribeQueue",
    "DescribeStream",
    "DescribeStreamConsumer",
    "GetResourcePolicy",
    "ListShards",
    "ListQueues",
    "ListTagsForResource",
    "ListTagsForStream",
];

const MUTATING: &[&str] = &[
    "AcknowledgeDeadLetterQueueRecords",
    "AcknowledgeQueueRecords",
    "AddTagsToStream",
    "CreateChannel",
    "CreateQueue",
    "CreateStream",
    "DecreaseStreamRetentionPeriod",
    "DeleteChannel",
    "DeleteQueue",
    "DeleteResourcePolicy",
    "DeleteStream",
    "DeregisterStreamConsumer",
    "DisableEnhancedMonitoring",
    "EnableEnhancedMonitoring",
    "IncreaseStreamRetentionPeriod",
    "MergeShards",
    "PutRecord",
    "PutRecords",
    "PutResourcePolicy",
    "RegisterStreamConsumer",
    "RemoveTagsFromStream",
    "RestoreDeadLetterQueueRecords",
    "SplitShard",
    "StartStreamEncryption",
    "StopStreamEncryption",
    "SubscribeToShard",
    "TagResource",
    "UntagResource",
    "UpdateAccountSettings",
    "UpdateChannel",
    "UpdateDeadLetterQueueRecordsVisibility",
    "UpdateMaxRecordSize",
    "UpdateQueue",
    "UpdateQueueRecordsVisibility",
    "UpdateShardCount",
    "UpdateStreamMode",
    "UpdateStreamRecordDistributionStrategy",
    "UpdateStreamWarmThroughput",
];

const CONTENT: &[&str] = &[
    "GetRecords",
    "GetShardIterator",
    "ReceiveDeadLetterQueueRecords",
    "ReceiveQueueRecords",
];
