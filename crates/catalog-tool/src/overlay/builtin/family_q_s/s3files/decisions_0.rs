service_decisions! {
    defer {}
    deny {
        Mutating => [
            CreateAccessPoint, CreateFileSystem, CreateMountTarget, CreateMountSession,
            DeleteAccessPoint, DeleteFileSystem, DeleteFileSystemPolicy, DeleteMountTarget,
            PutFileSystemPolicy, PutSynchronizationConfiguration, TagResource, UntagResource,
            UpdateMountTarget,
        ],
    }
}
