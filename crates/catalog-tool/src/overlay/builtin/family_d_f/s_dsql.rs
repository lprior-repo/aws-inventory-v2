use super::support::{Review, arn, bound, entries, listed, next};

service_policy! {
    "dsql", entries(&[
        listed(
            "ListClusters",
            "clusters",
            &arn(),
            &next(),
            &["arn", "identifier"],
        ),
        bound(
            "ListStreams",
            "streams",
            &arn(),
            &next(),
            &[("clusterIdentifier", "ListClusters", "identifier")],
            &["arn", "clusterIdentifier", "streamIdentifier"],
        ),
    ])?;
    defer {
        CreateCluster => Review::Summary("The CreateCluster API allows you to create both single-Region clusters and multi-Region clusters."),
        CreateStream => Review::Requires("clusterIdentifier, targetDefinition, ordering, format", "Creates a new change data capture (CDC) stream for a cluster."),
        DeleteCluster => Review::Requires("identifier", "Deletes a cluster in Amazon Aurora DSQL."),
        DeleteClusterPolicy => Review::Requires("identifier", "Deletes the resource-based policy attached to a cluster."),
        DeleteStream => Review::Requires("clusterIdentifier, streamIdentifier", "Deletes a stream from a cluster."),
        GetCluster => Review::Requires("identifier", "Retrieves information about a cluster."),
        GetClusterPolicy => Review::Requires("identifier", "Retrieves the resource-based policy document attached to a cluster."),
        GetStream => Review::Requires("clusterIdentifier, streamIdentifier", "Retrieves information about a stream."),
        GetVpcEndpointServiceName => Review::Requires("identifier", "Retrieves the VPC endpoint service name."),
        ListTagsForResource => Review::Requires("resourceArn", "Lists all of the tags for a resource."),
        PutClusterPolicy => Review::Requires("identifier, policy", "Attaches a resource-based policy to a cluster."),
        TagResource => Review::Requires("resourceArn, tags", "Tags a resource with a map of key and value pairs."),
        UntagResource => Review::Requires("resourceArn, tagKeys", "Removes a tag from a resource."),
        UpdateCluster => Review::Requires("identifier", "The UpdateCluster API allows you to modify both single-Region and multi-Region cluster configurations."),
    }
}
