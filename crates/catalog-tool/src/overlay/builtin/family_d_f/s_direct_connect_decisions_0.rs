use super::support::{Review, decisions};
decisions! {
    "ConfirmCustomerAgreement" => Review::summary("The confirmation of the terms of agreement when creating the connection/link aggregation group (LAG)."),
    "CreateBGPPeer" => Review::summary("Creates a BGP peer on the specified virtual interface."),
    "DeleteBGPPeer" => Review::summary("Deletes the specified BGP peer on the specified virtual interface with the specified customer address and ASN."),
    "DeleteDirectConnectGatewayAssociation" => Review::summary("Deletes the association between the specified Direct Connect gateway and virtual private gateway."),
}
