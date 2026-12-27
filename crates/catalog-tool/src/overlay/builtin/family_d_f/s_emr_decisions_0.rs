use super::support::{Review, decisions};
decisions! {
    "DescribeJobFlows" => Review::summary("This API is no longer supported and will eventually be removed."),
    "DescribeReleaseLabel" => Review::summary("Provides Amazon EMR release label details, such as the releases available the Region where the API request is run, and the available applications for a specific Amazon EMR release label."),
    "GetBlockPublicAccessConfiguration" => Review::summary("Returns the Amazon EMR block public access configuration for your Amazon Web Services account in the current Region."),
    "ListReleaseLabels" => Review::summary("Retrieves release labels of Amazon EMR services in the Region where the API is called."),
}
