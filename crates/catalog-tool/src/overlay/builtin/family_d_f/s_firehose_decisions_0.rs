use super::support::{Review, decisions};
decisions! {
    "CreateDeliveryStream" => Review::mutating("Creates a Firehose stream."),
    "DeleteDeliveryStream" => Review::mutating("Deletes a Firehose stream and its data."),
    "ListTagsForDeliveryStream" => Review::custom("Stream enumeration is supported, but the stream-bound tag request and tag endpoint have not been reviewed.", "Lists the tags for the specified Firehose stream."),
    "StartDeliveryStreamEncryption" => Review::mutating("Enables server-side encryption (SSE) for the Firehose stream."),
    "StopDeliveryStreamEncryption" => Review::mutating("Disables server-side encryption (SSE) for the Firehose stream."),
    "TagDeliveryStream" => Review::mutating("Adds or updates tags for the specified Firehose stream."),
    "UntagDeliveryStream" => Review::mutating("Removes tags from the specified Firehose stream."),
    "UpdateDestination" => Review::mutating("Updates the specified destination of the specified Firehose stream."),
}
