use super::support::{Review, decisions};
decisions! {
    "DescribeStream" => Review::requires("StreamArn", "Returns information about a stream, including the current status of the stream, its Amazon Resource Name (ARN), the composition of its shards, and its corresponding DynamoDB table."),
}
