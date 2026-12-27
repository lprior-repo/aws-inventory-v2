use super::support::{Review, decisions};
decisions! {
    "CreateCluster" => Review::summary("The CreateCluster API allows you to create both single-Region clusters and multi-Region clusters."),
    "CreateStream" => Review::requires("clusterIdentifier, targetDefinition, ordering, format", "Creates a new change data capture (CDC) stream for a cluster."),
    "DeleteCluster" => Review::requires("identifier", "Deletes a cluster in Amazon Aurora DSQL."),
    "DeleteClusterPolicy" => Review::requires("identifier", "Deletes the resource-based policy attached to a cluster."),
    "DeleteStream" => Review::requires("clusterIdentifier, streamIdentifier", "Deletes a stream from a cluster."),
    "GetCluster" => Review::requires("identifier", "Retrieves information about a cluster."),
    "GetClusterPolicy" => Review::requires("identifier", "Retrieves the resource-based policy document attached to a cluster."),
    "GetStream" => Review::requires("clusterIdentifier, streamIdentifier", "Retrieves information about a stream."),
    "GetVpcEndpointServiceName" => Review::requires("identifier", "Retrieves the VPC endpoint service name."),
    "ListTagsForResource" => Review::requires("resourceArn", "Lists all of the tags for a resource."),
    "PutClusterPolicy" => Review::requires("identifier, policy", "Attaches a resource-based policy to a cluster."),
    "TagResource" => Review::requires("resourceArn, tags", "Tags a resource with a map of key and value pairs."),
    "UntagResource" => Review::requires("resourceArn, tagKeys", "Removes a tag from a resource."),
    "UpdateCluster" => Review::requires("identifier", "The UpdateCluster API allows you to modify both single-Region and multi-Region cluster configurations."),
}
