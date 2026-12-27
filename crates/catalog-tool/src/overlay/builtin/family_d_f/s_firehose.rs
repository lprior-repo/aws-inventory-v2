use super::support::{Review, inventory, queried};
use crate::overlay::{Identity, Paginator};

service_policy! {
    "firehose", vec![queried(
        inventory(
            "ListDeliveryStreams",
            "DeliveryStreamNames",
            Identity::Template(
                "arn:{partition}:firehose:{region}:{account}:deliverystream/{$}".to_owned(),
            ),
            Paginator::LastListItem {
                input: crate::overlay::MemberPath::new("ExclusiveStartDeliveryStreamName")?,
                output: crate::overlay::MemberPath::new("DeliveryStreamNames")?,
                truncated: crate::overlay::MemberPath::new("HasMoreDeliveryStreams")?,
            },
        )?,
        &["$"],
    )?];
    defer {
        CreateDeliveryStream => Review::Mutating("Creates a Firehose stream."),
        DeleteDeliveryStream => Review::Mutating("Deletes a Firehose stream and its data."),
        ListTagsForDeliveryStream => Review::Custom("Stream enumeration is supported, but the stream-bound tag request and tag endpoint have not been reviewed.", "Lists the tags for the specified Firehose stream."),
        StartDeliveryStreamEncryption => Review::Mutating("Enables server-side encryption (SSE) for the Firehose stream."),
        StopDeliveryStreamEncryption => Review::Mutating("Disables server-side encryption (SSE) for the Firehose stream."),
        TagDeliveryStream => Review::Mutating("Adds or updates tags for the specified Firehose stream."),
        UntagDeliveryStream => Review::Mutating("Removes tags from the specified Firehose stream."),
        UpdateDestination => Review::Mutating("Updates the specified destination of the specified Firehose stream."),
    }
    deny {
        DescribeDeliveryStream => Secret,
        PutRecord => Mutating,
        PutRecordBatch => Mutating,
    }
}
