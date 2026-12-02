use super::server::{TestResult, target};

const ITEMS: &str = r#"{"Items":[{"Id":"one"},{"Id":"two"}],"NextToken":"do-not-fetch"}"#;
pub(super) const UNSUPPORTED: &str = r#"{"__type":"UnsupportedOperation","message":"not served"}"#;

pub(super) fn response(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListUserPools" => Ok((200, r#"{"UserPools":[{"Id":"pool-1","Name":"pool"}]}"#)),
        "ListUserPoolClients" => Ok((
            200,
            r#"{"UserPoolClients":[{"ClientId":"client-1","ClientName":"client"}]}"#,
        )),
        "ListParents0" => Ok((200, ITEMS)),
        "ListParents1" => Ok((200, r#"{"Items":[]}"#)),
        "ListParents2" => Ok((400, UNSUPPORTED)),
        "ListParents3" => Ok((200, "malformed JSON")),
        "ListChildren" => Ok((
            200,
            r#"{"Items":[{"Id":"child"}],"NextToken":"do-not-fetch"}"#,
        )),
        _ => Err("unexpected probe operation".into()),
    }
}
