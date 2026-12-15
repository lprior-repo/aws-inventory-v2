mod query_tags;

use std::sync::{Arc, Mutex};

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::{
    interceptors::{Intercept, context::AfterDeserializationInterceptorContextRef},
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
            Ok(present) => present.get(index).copied() == Some(true),
            Err(poisoned) => poisoned.into_inner().get(index).copied() == Some(true),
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

pub(crate) const PRESENCE_INTERCEPTOR: &str = "inventory-wire-member-presence";

pub(crate) fn scan(
    protocol: WireProtocol,
    names: &[String],
    body: &[u8],
    success: bool,
) -> Result<Vec<bool>, BoxError> {
    let mut present = match protocol {
        WireProtocol::Json => json_members(body, names),
        WireProtocol::Xml => xml_members(body, names, false),
        WireProtocol::QueryXml => xml_members(body, names, true),
    };
    if protocol == WireProtocol::QueryXml && success && names.iter().any(|name| name == "Tags") {
        let evidence = query_tags::scan(body)?;
        for (name, found) in names.iter().zip(&mut present) {
            match name.as_str() {
                "Tags" => *found = evidence.tags,
                "IsTruncated" => *found = evidence.truncated,
                _ => {}
            }
        }
    }
    Ok(present)
}

impl Intercept for WirePresenceInterceptor {
    fn name(&self) -> &'static str {
        PRESENCE_INTERCEPTOR
    }

    fn read_after_deserialization(
        &self,
        context: &AfterDeserializationInterceptorContextRef<'_>,
        _runtime_components: &RuntimeComponents,
        _cfg: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        let body = context
            .response()
            .body()
            .bytes()
            .map_or(&[][..], |bytes| bytes);
        let present = scan(
            self.protocol,
            &self.names,
            body,
            context.output_or_error().is_ok(),
        )?;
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
    let mut bytes = body.iter().copied().enumerate();
    while let Some((start, byte)) = bytes.next() {
        match byte {
            b'"' => {
                let Some(end) = string_end(&mut bytes) else {
                    break;
                };
                if depth == 1
                    && is_object_key(body, end.saturating_add(1))
                    && let Some(key) = body.get(start.saturating_add(1)..end)
                    && mark_member(key, names, &mut found)
                {
                    break;
                }
            }
            b'{' | b'[' => depth = depth.saturating_add(1),
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    found
}

fn string_end(bytes: &mut impl Iterator<Item = (usize, u8)>) -> Option<usize> {
    while let Some((index, byte)) = bytes.next() {
        match byte {
            b'"' => return Some(index),
            b'\\' => {
                bytes.next()?;
            }
            _ => {}
        }
    }
    None
}

fn is_object_key(body: &[u8], mut index: usize) -> bool {
    while body.get(index).is_some_and(u8::is_ascii_whitespace) {
        index = index.saturating_add(1);
    }
    body.get(index) == Some(&b':')
}

/// Record every match, including duplicate names. Once all are present the body scan is complete.
fn mark_member(key: &[u8], names: &[String], found: &mut [bool]) -> bool {
    let mut complete = true;
    for (name, present) in names.iter().zip(found) {
        *present = *present || key == name.as_bytes();
        complete &= *present;
    }
    complete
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
            .get(name_start..)
            .and_then(|name| {
                name.iter()
                    .position(|byte| byte.is_ascii_whitespace() || *byte == b'/')
                    .map(|end| name_start.saturating_add(end))
            })
            .map_or(tag.len(), crate::transport::preserve);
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
            if member_depth == Some(depth) && mark_member(name, names, &mut found) {
                break;
            }
            if query_wrapped && depth == 1 && !self_closing && local_name_ends_result(name) {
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
    use aws_smithy_runtime_api::client::interceptors::Intercept;
    use aws_smithy_runtime_api::client::interceptors::context::{
        AfterDeserializationInterceptorContextRef, Input, InterceptorContext, Output,
    };
    use aws_smithy_runtime_api::client::runtime_components::RuntimeComponentsBuilder;
    use aws_smithy_runtime_api::http::{Response, StatusCode};
    use aws_smithy_types::{body::SdkBody, config_bag::ConfigBag};
    use bytes::Bytes;
    use http_body_util::{BodyExt, StreamBody};
    use std::error::Error;

    type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

    #[test]
    fn json_scans_only_root_members() {
        let names = vec!["Tags".to_owned(), "IsTruncated".to_owned()];
        assert_eq!(
            json_members(br#"{"Nested":{"Tags":[]},"IsTruncated":false}"#, &names),
            vec![false, true]
        );
    }

    #[test]
    fn json_escaped_and_truncated_strings_do_not_introduce_members() {
        let names = ["Tags", "Missing"].map(str::to_owned);
        for body in [
            br#"{"text":"\"Missing\":{}","path":"\\","Tags" : []}"#.as_slice(),
            br#"{"Tags":[],"text":"unfinished \"Missing\""#,
        ] {
            assert_eq!(json_members(body, &names), [true, false]);
        }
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
        assert_eq!(
            xml_members(
                b"<ListRoleTagsResponse><ListRoleTagsResult><Tags/></ListRoleTagsResult></ListRoleTagsResponse>",
                &names,
                true
            ),
            vec![true]
        );
    }

    #[test]
    fn query_result_scope_ends_at_namespaced_close_and_ignores_self_closing_metadata() {
        let names = vec!["Tags".to_owned()];
        assert_eq!(
            xml_members(
                b"<q:Response xmlns:q=\"urn:test\"><q:ListThingResult><q:Nested/></q:ListThingResult><q:Metadata><q:Tags/></q:Metadata></q:Response>",
                &names,
                true,
            ),
            vec![false],
            "a sibling metadata element must not inherit the closed Result scope",
        );
        assert_eq!(
            xml_members(
                b"<q:Response xmlns:q=\"urn:test\"><q:EmptyResult/><q:Metadata><q:Tags/></q:Metadata></q:Response>",
                &names,
                true,
            ),
            vec![false],
            "a self-closing Result element must not open a member scope",
        );
        assert_eq!(
            xml_members(
                b"<q:Response xmlns:q=\"urn:test\"><q:ListThingResult><q:Tags/></q:ListThingResult></q:Response>",
                &names,
                true,
            ),
            vec![true],
            "namespace prefixes must not hide the Result member",
        );
    }

    #[test]
    fn repeated_members_preserve_later_and_missing_flags() {
        let names = ["Tags", "IsTruncated", "Tags", "Missing"].map(str::to_owned);
        let expected = [true, true, true, false];
        assert_eq!(
            json_members(
                br#"{"Tags":[],"Tags":[],"Nested":{"Missing":1},"IsTruncated":false}"#,
                &names,
            ),
            expected
        );
        assert_eq!(
            xml_members(
                b"<Response><ListResult><Tags/><Tags/><Nested><Missing/></Nested><IsTruncated>false</IsTruncated></ListResult></Response>",
                &names,
                true,
            ),
            expected
        );
    }

    #[test]
    fn capture_starts_absent() {
        let (presence, _interceptor) = wire_presence(WireProtocol::Json, &["Tags"]);
        assert!(!presence.contains("Tags"));
    }

    #[test]
    fn query_tag_capture_uses_direct_wire_evidence_after_sdk_decoding() -> TestResult {
        let runtime = RuntimeComponentsBuilder::for_tests()
            .build()
            .map_err(std::io::Error::other)?;
        let (presence, interceptor) =
            wire_presence(WireProtocol::QueryXml, &["Tags", "IsTruncated"]);
        for (xml, tags, truncated) in [
            (
                "<Tags><member><Key>owner</Key><Value/></member></Tags><IsTruncated>false</IsTruncated>",
                true,
                true,
            ),
            (
                "<Tags><member><Key>owner</Key><!-- > <Value/> --></member></Tags><IsTruncated>false</IsTruncated>",
                false,
                true,
            ),
            (
                "<Tags/><!-- > <IsTruncated>false</IsTruncated> -->",
                true,
                false,
            ),
        ] {
            let body = format!(
                "<ListRoleTagsResponse><ListRoleTagsResult>{xml}</ListRoleTagsResult></ListRoleTagsResponse>"
            );
            let response = Response::new(StatusCode::try_from(200_u16)?, SdkBody::from(body));
            let mut context = InterceptorContext::new(Input::erase(()));
            context.set_response(response);
            context.set_output_or_error(Ok(Output::erase(())));
            interceptor.read_after_deserialization(
                &AfterDeserializationInterceptorContextRef::from(&context),
                &runtime,
                &mut ConfigBag::base(),
            )?;
            crate::check_eq(presence.contains("Tags"), tags)
                .map_err(|error| std::io::Error::other(format!("{xml} {error}")))?;
            crate::check_eq(presence.contains("IsTruncated"), truncated)
                .map_err(|error| std::io::Error::other(format!("{xml} {error}")))?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn streamed_response_presence_is_available_after_sdk_body_collection() -> TestResult {
        let chunks = [Ok::<_, std::convert::Infallible>(http_body::Frame::data(
            Bytes::from_static(br#"{"Tags":[]}"#),
        ))];
        let streaming = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
        let collected = streaming.collect().await?.to_bytes();
        let response = Response::new(StatusCode::try_from(200_u16)?, SdkBody::from(collected));
        let (presence, interceptor) = wire_presence(WireProtocol::Json, &["Tags"]);
        let mut context = InterceptorContext::new(Input::erase(()));
        context.set_response(response);
        context.set_output_or_error(Ok(Output::erase(())));
        let context = AfterDeserializationInterceptorContextRef::from(&context);
        let runtime_components = RuntimeComponentsBuilder::for_tests()
            .build()
            .map_err(std::io::Error::other)?;
        interceptor.read_after_deserialization(
            &context,
            &runtime_components,
            &mut ConfigBag::base(),
        )?;
        crate::check_eq(presence.contains("Tags"), true)?;
        Ok(())
    }
}
