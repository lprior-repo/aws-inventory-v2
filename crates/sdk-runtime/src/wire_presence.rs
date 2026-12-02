use std::sync::{Arc, Mutex};

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::{
    interceptors::{Intercept, context::BeforeDeserializationInterceptorContextRef},
    runtime_components::RuntimeComponents,
};
use aws_smithy_types::config_bag::ConfigBag;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireProtocol {
    Json,
    Xml,
    QueryXml,
}

#[derive(Clone, Debug)]
pub struct WirePresence {
    names: Arc<[String]>,
    present: Arc<Mutex<Vec<bool>>>,
}

impl WirePresence {
    pub fn contains(&self, member: &str) -> bool {
        let Some(index) = self.names.iter().position(|name| name == member) else {
            return false;
        };
        match self.present.lock() {
            Ok(present) => present.get(index).copied().unwrap_or(false),
            Err(poisoned) => poisoned.into_inner().get(index).copied().unwrap_or(false),
        }
    }
}

#[derive(Debug)]
pub struct WirePresenceInterceptor {
    protocol: WireProtocol,
    names: Arc<[String]>,
    present: Arc<Mutex<Vec<bool>>>,
}

pub fn wire_presence(
    protocol: WireProtocol,
    members: &[&str],
) -> (WirePresence, WirePresenceInterceptor) {
    let names: Arc<[String]> = members.iter().map(|name| (*name).to_owned()).collect();
    let present = Arc::new(Mutex::new(vec![false; names.len()]));
    (
        WirePresence {
            names: Arc::clone(&names),
            present: Arc::clone(&present),
        },
        WirePresenceInterceptor {
            protocol,
            names,
            present,
        },
    )
}

impl Intercept for WirePresenceInterceptor {
    fn name(&self) -> &'static str {
        "inventory-wire-member-presence"
    }

    fn read_before_deserialization(
        &self,
        context: &BeforeDeserializationInterceptorContextRef<'_>,
        _runtime_components: &RuntimeComponents,
        _cfg: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        let body = context
            .response()
            .body()
            .bytes()
            .map_or(&[][..], |bytes| bytes);
        let present = match self.protocol {
            WireProtocol::Json => json_members(body, &self.names),
            WireProtocol::Xml => xml_members(body, &self.names, false),
            WireProtocol::QueryXml => xml_members(body, &self.names, true),
        };
        match self.present.lock() {
            Ok(mut captured) => *captured = present,
            Err(poisoned) => *poisoned.into_inner() = present,
        }
        Ok(())
    }
}

fn json_members(body: &[u8], names: &[String]) -> Vec<bool> {
    let mut found = vec![false; names.len()];
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut token_start = 0usize;
    body.iter().copied().enumerate().for_each(|(index, byte)| {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
                if depth == 1 && is_object_key(body, index.saturating_add(1)) {
                    mark_json_key(body, token_start, index, names, &mut found);
                }
            }
        } else {
            match byte {
                b'"' => {
                    in_string = true;
                    token_start = index.saturating_add(1);
                }
                b'{' | b'[' => depth = depth.saturating_add(1),
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    });
    found
}

fn is_object_key(body: &[u8], mut index: usize) -> bool {
    while body.get(index).is_some_and(u8::is_ascii_whitespace) {
        index = index.saturating_add(1);
    }
    body.get(index) == Some(&b':')
}

fn mark_json_key(body: &[u8], start: usize, end: usize, names: &[String], found: &mut [bool]) {
    if let Some(key) = body
        .get(start..end)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
    {
        names
            .iter()
            .zip(found.iter_mut())
            .for_each(|(name, present)| {
                if key == name {
                    *present = true;
                }
            });
    }
}

fn xml_members(body: &[u8], names: &[String], query_wrapped: bool) -> Vec<bool> {
    let mut found = vec![false; names.len()];
    let mut depth = 0usize;
    let mut result_depth = None;
    let mut index = 0usize;
    while index < body.len() {
        if body.get(index) != Some(&b'<') {
            index = index.saturating_add(1);
            continue;
        }
        let Some(end) = body
            .get(index..)
            .and_then(|tail| tail.iter().position(|byte| *byte == b'>'))
        else {
            break;
        };
        let tag_end = index.saturating_add(end);
        let tag = body
            .get(index.saturating_add(1)..tag_end)
            .map_or(&[][..], |bytes| bytes);
        if tag.starts_with(b"!") || tag.starts_with(b"?") {
            index = tag_end.saturating_add(1);
            continue;
        }
        let closing = tag.starts_with(b"/");
        let self_closing = tag.last() == Some(&b'/');
        let name_start = usize::from(closing);
        let name_end = tag
            .iter()
            .position(|byte| byte.is_ascii_whitespace() || *byte == b'/')
            .map_or(tag.len(), |index| index);
        let name = tag
            .get(name_start..name_end)
            .map_or(&[][..], |bytes| bytes)
            .rsplit(|byte| *byte == b':')
            .next()
            .map_or(&[][..], |bytes| bytes);
        if closing {
            if query_wrapped && result_depth == Some(depth) && local_name_ends_result(name) {
                result_depth = None;
            }
            depth = depth.saturating_sub(1);
        } else {
            let member_depth = if query_wrapped { result_depth } else { Some(1) };
            if member_depth == Some(depth) {
                names
                    .iter()
                    .zip(found.iter_mut())
                    .for_each(|(member, present)| {
                        if name == member.as_bytes() {
                            *present = true;
                        }
                    });
            }
            if query_wrapped && depth == 1 && local_name_ends_result(name) {
                result_depth = Some(depth.saturating_add(1));
            }
            if !self_closing {
                depth = depth.saturating_add(1);
            }
        }
        index = tag_end.saturating_add(1);
    }
    found
}

fn local_name_ends_result(name: &[u8]) -> bool {
    name.ends_with(b"Result")
}

#[cfg(test)]
mod tests {
    use super::{WireProtocol, json_members, wire_presence, xml_members};

    #[test]
    fn json_scans_only_root_members() {
        let names = vec!["Tags".to_owned(), "IsTruncated".to_owned()];
        assert_eq!(
            json_members(br#"{"Nested":{"Tags":[]},"IsTruncated":false}"#, &names),
            vec![false, true]
        );
    }

    #[test]
    fn xml_scans_root_and_query_result_members() {
        let names = vec!["Tags".to_owned()];
        assert_eq!(
            xml_members(
                b"<Response><Nested><Tags/></Nested></Response>",
                &names,
                false
            ),
            vec![false]
        );
        assert_eq!(xml_members(b"<ListRoleTagsResponse><ListRoleTagsResult><Tags/></ListRoleTagsResult></ListRoleTagsResponse>", &names, true), vec![true]);
    }

    #[test]
    fn capture_starts_absent() {
        let (presence, _interceptor) = wire_presence(WireProtocol::Json, &["Tags"]);
        assert!(!presence.contains("Tags"));
    }
}
