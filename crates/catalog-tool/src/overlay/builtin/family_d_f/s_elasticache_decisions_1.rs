use super::support::{Review, decisions};
decisions! {
    "DescribeReservedCacheNodesOfferings" => Review::summary("Lists available reserved cache node offerings."),
    "DescribeServiceUpdates" => Review::summary("Returns details of the service updates"),
    "DescribeUpdateActions" => Review::summary("Returns details of the update actions"),
    "ListAllowedNodeTypeModifications" => Review::summary("Lists all available node types that you can scale with your cluster's replication group's current node type."),
    "StartMigration" => Review::summary("Starts the migration of data."),
}
