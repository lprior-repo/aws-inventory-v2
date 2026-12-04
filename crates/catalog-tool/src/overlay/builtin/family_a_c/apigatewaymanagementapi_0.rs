use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "DeleteConnection",
            &["ConnectionId"],
            "Delete the connection with the provided id.",
        ),
        reviewed_missing_binding(
            "GetConnection",
            &["ConnectionId"],
            "Get information about the connection with the provided id.",
        ),
        reviewed_missing_binding(
            "PostToConnection",
            &["Data", "ConnectionId"],
            "Sends the provided data to the specified connection.",
        ),
    ])
}
