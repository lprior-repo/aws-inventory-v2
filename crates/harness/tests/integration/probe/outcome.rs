use super::{
    responses::UNSUPPORTED,
    server::{TestResult, target},
};

pub fn outcome_response(request: &str) -> TestResult<(u16, &'static str)> {
    match target(request)? {
        "ListIdentityProviders" => Ok((200, "malformed JSON")),
        "ListResourceServers" => Ok((400, UNSUPPORTED)),
        "ListUserPoolClients" => Ok((200, r#"{"UserPoolClients":[]}"#)),
        "ListUserPools" => Ok((200, r#"{"UserPools":[{"Id":"pool-1"},{"Id":"pool-2"}]}"#)),
        _ => Err("unexpected Cognito outcome operation".into()),
    }
}
