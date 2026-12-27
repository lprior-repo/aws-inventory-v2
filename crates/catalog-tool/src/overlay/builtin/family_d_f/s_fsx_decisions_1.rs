use super::support::{Review, decisions};
decisions! {
    "UpdateSharedVpcConfiguration" => Review::summary("Configures whether participant accounts in your organization can create Amazon FSx for NetApp ONTAP Multi-AZ file systems in subnets that are shared by a virtual private cloud (VPC) owner."),
}
