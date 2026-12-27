use super::support::{Review, decisions};
decisions! {
    "UpdateAgent" => Review::requires("AgentArn", "Updates the name of an DataSync agent."),
    "UpdateLocationAzureBlob" => Review::requires("LocationArn", "Modifies the following configurations of the Microsoft Azure Blob Storage transfer location that you're using with DataSync."),
    "UpdateLocationEfs" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Amazon EFS transfer location that you're using with DataSync."),
    "UpdateLocationFsxLustre" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Amazon FSx for Lustre transfer location that you're using with DataSync."),
    "UpdateLocationFsxOntap" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Amazon FSx for NetApp ONTAP transfer location that you're using with DataSync."),
    "UpdateLocationFsxOpenZfs" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Amazon FSx for OpenZFS transfer location that you're using with DataSync."),
    "UpdateLocationFsxWindows" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Amazon FSx for Windows File Server transfer location that you're using with DataSync."),
    "UpdateLocationHdfs" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Hadoop Distributed File System (HDFS) transfer location that you're using with DataSync."),
    "UpdateLocationNfs" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Network File System (NFS) transfer location that you're using with DataSync."),
    "UpdateLocationObjectStorage" => Review::requires("LocationArn", "Modifies the following configuration parameters of the object storage transfer location that you're using with DataSync."),
    "UpdateLocationS3" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Amazon S3 transfer location that you're using with DataSync."),
    "UpdateLocationSmb" => Review::requires("LocationArn", "Modifies the following configuration parameters of the Server Message Block (SMB) transfer location that you're using with DataSync."),
    "UpdateTask" => Review::requires("TaskArn", "Updates the configuration of a task , which defines where and how DataSync transfers your data."),
    "UpdateTaskExecution" => Review::requires("TaskExecutionArn, Options", "Updates the configuration of a running DataSync task execution."),
}
