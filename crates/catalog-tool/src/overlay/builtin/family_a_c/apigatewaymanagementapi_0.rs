use super::support::*;

reviewed_deferrals! {
    "DeleteConnection" => Requires(&["ConnectionId"], "Delete the connection with the provided id."),
    "GetConnection" => Requires(&["ConnectionId"], "Get information about the connection with the provided id."),
    "PostToConnection" => Requires(&["Data", "ConnectionId"], "Sends the provided data to the specified connection."),
}
