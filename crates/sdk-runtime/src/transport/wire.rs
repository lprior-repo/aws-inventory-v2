use http::header::{AUTHORIZATION, USER_AGENT};
use http::{HeaderMap, HeaderValue};

const AGENT: &str = "aws-inventory";

pub(super) fn trim(headers: &mut HeaderMap) {
    headers.remove("amz-sdk-invocation-id");
    headers.remove("amz-sdk-request");
    headers.insert(USER_AGENT, HeaderValue::from_static(AGENT));
    if let Some(token) = headers.get_mut("x-amz-security-token") {
        token.set_sensitive(true);
    }
    if let Some(authorization) = headers.get_mut(AUTHORIZATION) {
        authorization.set_sensitive(true);
    }
}

#[cfg(test)]
mod tests;
