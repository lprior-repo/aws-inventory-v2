use super::support::Review;

service_policy! {
    "directory-service-data", Vec::new();
    defer {
        AddGroupMember => Review::Directory("Adds an existing user, group, or computer as a group member."),
        CreateGroup => Review::Directory("Creates a new group."),
        CreateUser => Review::Directory("Creates a new user."),
        DeleteGroup => Review::Directory("Deletes a group."),
        DeleteUser => Review::Directory("Deletes a user."),
        DescribeGroup => Review::Directory("Returns information about a specific group."),
        DescribeUser => Review::Directory("Returns information about a specific user."),
        DisableUser => Review::Directory("Deactivates an active user account."),
        ListGroupMembers => Review::Directory("Returns member information for the specified group."),
        ListGroups => Review::Directory("Returns group information for the specified directory."),
        ListGroupsForMember => Review::Directory("Returns group information for the specified member."),
        ListUsers => Review::Directory("Returns user information for the specified directory."),
        RemoveGroupMember => Review::Directory("Removes a member from a group."),
        SearchGroups => Review::Directory("Searches the specified directory for a group."),
        SearchUsers => Review::Directory("Searches the specified directory for a user."),
        UpdateGroup => Review::Directory("Updates group information."),
        UpdateUser => Review::Directory("Updates user information."),
    }
}
