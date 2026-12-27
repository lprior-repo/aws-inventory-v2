use super::support::{Review, decisions};
decisions! {
    "CreateBackup" => Review::summary("Creates a backup of an existing Amazon FSx for Windows File Server file system, Amazon FSx for Lustre file system, Amazon FSx for NetApp ONTAP volume, or Amazon FSx for OpenZFS file system."),
    "DescribeSharedVpcConfiguration" => Review::summary("Indicates whether participant accounts in your organization can create Amazon FSx for NetApp ONTAP Multi-AZ file systems in subnets that are shared by a virtual private cloud (VPC) owner."),
}
