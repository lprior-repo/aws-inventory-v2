use super::support::{Review, decisions};
decisions! {
    "PutPermission" => Review::summary("Running PutPermission permits the specified Amazon Web Services account or Amazon Web Services organization to put events to the specified event bus ."),
    "RemovePermission" => Review::summary("Revokes the permission of another Amazon Web Services account to be able to put events to the specified event bus."),
    "UpdateEventBus" => Review::summary("Updates the specified event bus."),
}
