use http::header::USER_AGENT;
use http::{HeaderMap, HeaderValue};

const AGENT: &str = "aws-inventory";

pub(super) fn trim(headers: &mut HeaderMap) {
    headers.remove("amz-sdk-invocation-id");
    headers.remove("amz-sdk-request");
    if let Some(agent) = headers.get_mut(USER_AGENT) {
        *agent = HeaderValue::from_static(AGENT);
    }

}


