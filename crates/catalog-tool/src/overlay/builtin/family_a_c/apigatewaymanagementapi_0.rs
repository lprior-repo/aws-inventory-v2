use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteConnection",
            deferred_missing_binding(
                &["ConnectionId"],
                "Delete the connection with the provided id.",
            ),
        ),
        (
            "GetConnection",
            deferred_missing_binding(
                &["ConnectionId"],
                "Get information about the connection with the provided id.",
            ),
        ),
        (
            "PostToConnection",
            deferred_missing_binding(
                &["Data", "ConnectionId"],
                "Sends the provided data to the specified connection.",
            ),
        ),
    ])
}
