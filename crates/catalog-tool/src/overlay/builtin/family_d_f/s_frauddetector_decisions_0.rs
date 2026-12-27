use super::support::{Review, decisions};
decisions! {
    "DescribeModelVersions" => Review::summary("Gets all of the model versions for the specified model type or for the specified model type and model ID."),
}
