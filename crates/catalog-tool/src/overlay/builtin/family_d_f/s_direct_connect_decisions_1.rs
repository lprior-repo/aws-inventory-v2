use super::support::{Review, decisions};
decisions! {
    "DescribeCustomerMetadata" => Review::summary("Get and view a list of customer agreements, along with their signed status and whether the customer is an NNIPartner, NNIPartnerV2, or a nonPartner."),
    "DescribeLocations" => Review::summary("Lists the Direct Connect locations in the current Amazon Web Services Region."),
    "DescribeVirtualGateways" => Review::summary("Deprecated."),
    "ListVirtualInterfaceRoutes" => Review::summary("Lists the routes for the specified virtual interface."),
    "ListVirtualInterfaceTestHistory" => Review::summary("Lists the virtual interface failover test history."),
    "UpdateDirectConnectGatewayAssociation" => Review::summary("Updates the specified attributes of the Direct Connect gateway association."),
}
