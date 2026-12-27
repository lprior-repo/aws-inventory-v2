use super::support::{Review, inventory_rows, karn, tok2};

service_policy! {
    "dynamodb-streams", inventory_rows! {
        "ListStreams" => listed("Streams", karn("StreamArn"),
            tok2("ExclusiveStartStreamArn", "LastEvaluatedStreamArn"), &["StreamArn", "TableName"]),
    }?;
    defer {
        DescribeStream => Review::Requires("StreamArn", "Returns information about a stream, including the current status of the stream, its Amazon Resource Name (ARN), the composition of its shards, and its corresponding DynamoDB table."),
    }
    deny {
        GetRecords => Content,
        GetShardIterator => Secret,
    }
}
