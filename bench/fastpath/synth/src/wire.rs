//! Wire naming rules shared by the writers and the oracle, and pagination tokens.

use crate::model::{Protocol, str_trait, trait_of};
use serde_json::Value;

/// Key of a structure member in a JSON body. Only restJson1 honors `jsonName`.
pub(crate) fn json_key(proto: Protocol, name: &str, member: &Value) -> String {
    if proto == Protocol::RestJson1
        && let Some(json_name) = str_trait(member, "smithy.api#jsonName")
    {
        return json_name.to_owned();
    }
    name.to_owned()
}

/// Element name of a structure member in an XML body: `xmlName`, else the member name,
/// with the first letter lower-cased for ec2Query.
pub(crate) fn xml_name(proto: Protocol, name: &str, member: &Value) -> String {
    if let Some(xml) = str_trait(member, "smithy.api#xmlName") {
        return xml.to_owned();
    }
    if proto == Protocol::Ec2Query {
        return lower_first(name);
    }
    name.to_owned()
}

/// Name a member is found under in a body of this protocol.
pub(crate) fn member_wire(proto: Protocol, name: &str, member: &Value) -> String {
    if proto.is_xml() {
        xml_name(proto, name, member)
    } else {
        json_key(proto, name, member)
    }
}

/// Element name of each item of a list in an XML body (`item` for ec2Query, else `member`).
pub(crate) fn xml_list_item(proto: Protocol, list_member: &Value) -> String {
    str_trait(list_member, "smithy.api#xmlName").map_or_else(
        || {
            if proto == Protocol::Ec2Query {
                "item"
            } else {
                "member"
            }
            .to_owned()
        },
        str::to_owned,
    )
}

/// True when a list or map member carries `smithy.api#xmlFlattened`.
pub(crate) fn is_flattened(member: &Value) -> bool {
    trait_of(member, "smithy.api#xmlFlattened").is_some()
}

/// True when a member is carried outside the body (headers, status, or the payload itself).
pub(crate) fn is_body_member(member: &Value) -> bool {
    const NOT_BODY: [&str; 4] = [
        "smithy.api#httpHeader",
        "smithy.api#httpPrefixHeaders",
        "smithy.api#httpResponseCode",
        "smithy.api#httpPayload",
    ];
    !NOT_BODY.iter().any(|k| trait_of(member, k).is_some())
}

/// Timestamp encodings a value can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TsFormat {
    /// Epoch seconds, possibly fractional, as a JSON number.
    Epoch,
    /// ISO 8601 UTC, as text.
    DateTime,
    /// IMF-fixdate, as text (the default for headers).
    HttpDate,
}

/// The format for a timestamp: `timestampFormat` on the member or its target, else `default`.
pub(crate) fn ts_format(
    default: TsFormat,
    member: Option<&Value>,
    target: Option<&Value>,
) -> TsFormat {
    let explicit = member
        .and_then(|m| str_trait(m, "smithy.api#timestampFormat"))
        .or_else(|| target.and_then(|t| str_trait(t, "smithy.api#timestampFormat")));
    match explicit {
        Some("epoch-seconds") => TsFormat::Epoch,
        Some("date-time") => TsFormat::DateTime,
        Some("http-date") => TsFormat::HttpDate,
        _ => default,
    }
}

const TOKEN_PREFIX: &str = "tok/+=&<\"page-";
const TOKEN_SUFFIX: &str = "\"";

/// The pagination token for page `page`. It contains characters that must be escaped in
/// JSON and XML, so callers must not assume it is URL-safe.
pub fn token_for(page: usize) -> String {
    format!("{TOKEN_PREFIX}{page}{TOKEN_SUFFIX}")
}

/// Page index encoded in a token from [`token_for`].
pub fn parse_token(token: &str) -> Option<usize> {
    token
        .strip_prefix(TOKEN_PREFIX)?
        .strip_suffix(TOKEN_SUFFIX)?
        .parse()
        .ok()
}

fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn token_round_trips() {
        for page in [0, 1, 3, 250] {
            assert_eq!(parse_token(&token_for(page)), Some(page));
        }
        assert_eq!(parse_token("page-3"), None);
        assert!(token_for(3).contains('&') && token_for(3).contains('"'));
    }

    #[test]
    fn ec2_names_fall_back_to_lower_first() {
        let member = json!({});
        assert_eq!(
            xml_name(Protocol::Ec2Query, "ReservationSet", &member),
            "reservationSet"
        );
        assert_eq!(xml_name(Protocol::AwsQuery, "Roles", &member), "Roles");
        let named = json!({"traits": {"smithy.api#xmlName": "item"}});
        assert_eq!(xml_name(Protocol::Ec2Query, "Reservation", &named), "item");
    }

    #[test]
    fn json_name_only_for_rest_json() {
        let member = json!({"traits": {"smithy.api#jsonName": "item"}});
        assert_eq!(json_key(Protocol::RestJson1, "items", &member), "item");
        assert_eq!(json_key(Protocol::AwsJson11, "items", &member), "items");
    }
}
