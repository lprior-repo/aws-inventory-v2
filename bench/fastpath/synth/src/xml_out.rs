//! XML bodies for awsQuery, ec2Query and restXml.

use crate::base64;
use crate::error::{Error, Result, wire_err};
use crate::generate::V;
use crate::model::{Model, Protocol, str_trait, target_of, trait_of};
use crate::time::{format_imf, format_iso};
use crate::wire::{TsFormat, is_body_member, is_flattened, ts_format, xml_list_item, xml_name};
use serde_json::Value;

/// Appends `s` with XML text escaping (`& < > " '`).
pub(crate) fn escape_into(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
}

/// Writes one response document for an XML protocol.
struct XmlWriter<'a> {
    model: &'a Model,
    proto: Protocol,
    out: String,
}

/// Names and targets of a map's key and value members.
struct MapParts<'a> {
    key: &'a Value,
    value: &'a Value,
    key_name: &'a str,
    value_name: &'a str,
}

fn map_parts<'a>(model: &'a Model, shape: &str) -> Result<MapParts<'a>> {
    let (key, value) = model.map_members(shape)?;
    Ok(MapParts {
        key,
        value,
        key_name: str_trait(key, "smithy.api#xmlName").unwrap_or("key"),
        value_name: str_trait(value, "smithy.api#xmlName").unwrap_or("value"),
    })
}

impl XmlWriter<'_> {
    fn element(
        &mut self,
        name: &str,
        shape: &str,
        member: Option<&Value>,
        v: &V,
        attrs: &str,
    ) -> Result<()> {
        self.out.push('<');
        self.out.push_str(name);
        self.out.push_str(attrs);
        self.out.push('>');
        self.contents(shape, member, v)?;
        self.out.push_str("</");
        self.out.push_str(name);
        self.out.push('>');
        Ok(())
    }

    fn contents(&mut self, shape: &str, member: Option<&Value>, v: &V) -> Result<()> {
        match v {
            V::Str(s) => escape_into(s, &mut self.out),
            V::Int(i) => self.out.push_str(&i.to_string()),
            V::Float(f) if f.is_finite() => self.out.push_str(&f.to_string()),
            V::Float(f) => return Err(wire_err(format!("non-finite number {f}"))),
            V::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            V::Ts(micros) => {
                let text = match ts_format(TsFormat::DateTime, member, self.model.shape_opt(shape))
                {
                    TsFormat::Epoch => (micros / 1_000_000).to_string(),
                    TsFormat::DateTime => format_iso(*micros),
                    TsFormat::HttpDate => format_imf(*micros),
                };
                escape_into(&text, &mut self.out);
            }
            V::Blob(bytes) => self.out.push_str(&base64::encode(bytes)),
            V::Doc(_) => return Err(Error::Unsupported("document member in an XML body".into())),
            V::Struct(fields) => self.fields(shape, fields)?,
            V::List(items) => {
                let lm = self.model.list_member(shape)?;
                let target = target_of(lm)?;
                let item = xml_list_item(self.proto, lm);
                for it in items {
                    self.element(&item, target, Some(lm), it, "")?;
                }
            }
            V::Map(entries) => {
                let parts = map_parts(self.model, shape)?;
                let (key_t, value_t) = (target_of(parts.key)?, target_of(parts.value)?);
                for (k, val) in entries {
                    self.out.push_str("<entry>");
                    self.element(
                        parts.key_name,
                        key_t,
                        Some(parts.key),
                        &V::Str(k.clone()),
                        "",
                    )?;
                    self.element(parts.value_name, value_t, Some(parts.value), val, "")?;
                    self.out.push_str("</entry>");
                }
            }
        }
        Ok(())
    }

    fn fields(&mut self, shape: &str, fields: &[(String, V)]) -> Result<()> {
        for (name, v) in fields {
            let member = self.model.member(shape, name)?;
            if !is_body_member(member) {
                continue;
            }
            let target = target_of(member)?;
            let wire = xml_name(self.proto, name, member);
            match v {
                V::List(items) if is_flattened(member) => {
                    let lm = self.model.list_member(target)?;
                    let item_target = target_of(lm)?;
                    for item in items {
                        self.element(&wire, item_target, Some(lm), item, "")?;
                    }
                }
                V::Map(entries) if is_flattened(member) => {
                    // Each entry is its own element named after the member.
                    let parts = map_parts(self.model, target)?;
                    let (key_t, value_t) = (target_of(parts.key)?, target_of(parts.value)?);
                    for (k, val) in entries {
                        self.out.push('<');
                        self.out.push_str(&wire);
                        self.out.push('>');
                        self.element(
                            parts.key_name,
                            key_t,
                            Some(parts.key),
                            &V::Str(k.clone()),
                            "",
                        )?;
                        self.element(parts.value_name, value_t, Some(parts.value), val, "")?;
                        self.out.push_str("</");
                        self.out.push_str(&wire);
                        self.out.push('>');
                    }
                }
                _ => self.element(&wire, target, Some(member), v, "")?,
            }
        }
        Ok(())
    }
}

/// The XML document of a response. `out_shape` and `out` are `None`/empty for an operation
/// without output.
pub(crate) fn body(
    model: &Model,
    proto: Protocol,
    op_name: &str,
    out_shape: Option<&str>,
    out: &V,
    request_id: &str,
) -> Result<Vec<u8>> {
    let V::Struct(fields) = out else {
        return Err(wire_err("output is not a structure"));
    };
    let mut w = XmlWriter {
        model,
        proto,
        out: String::new(),
    };
    let shape = out_shape.unwrap_or("");
    match proto {
        Protocol::AwsQuery => {
            let ns = format!(
                "https://{}.amazonaws.com/doc/{}/",
                model.endpoint_prefix(),
                model.version()
            );
            w.out
                .push_str(&format!("<{op_name}Response xmlns=\"{ns}\">"));
            if out_shape.is_some() {
                w.out.push_str(&format!("<{op_name}Result>"));
                w.fields(shape, fields)?;
                w.out.push_str(&format!("</{op_name}Result>"));
            }
            w.out.push_str(&format!(
                "<ResponseMetadata><RequestId>{request_id}</RequestId></ResponseMetadata></{op_name}Response>"
            ));
        }
        Protocol::Ec2Query => {
            let ns = format!("http://ec2.amazonaws.com/doc/{}/", model.version());
            w.out.push_str(&format!(
                "<{op_name}Response xmlns=\"{ns}\"><requestId>{request_id}</requestId>"
            ));
            w.fields(shape, fields)?;
            w.out.push_str(&format!("</{op_name}Response>"));
        }
        Protocol::RestXml => {
            let Some(out_id) = out_shape else {
                // restXml sends an empty body for an operation without output.
                return Ok(Vec::new());
            };
            w.out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
            let attrs = model
                .xml_namespace()
                .map(|uri| {
                    let mut a = String::from(" xmlns=\"");
                    escape_into(uri, &mut a);
                    a.push('"');
                    a
                })
                .unwrap_or_default();
            match model.payload_member(out_id)? {
                Some((payload_name, payload)) => {
                    let target = target_of(payload)?;
                    if let Some((_, v)) = fields.iter().find(|(n, _)| n == payload_name) {
                        // Root element name: the member's xmlName, else the target's xmlName,
                        // else the target shape name. Real services sometimes differ, so
                        // decoders must not validate the root name.
                        let root = str_trait(payload, "smithy.api#xmlName")
                            .map_or_else(|| shape_xml_name(model, target), str::to_owned);
                        w.element(&root, target, Some(payload), v, &attrs)?;
                    }
                }
                None => {
                    let root = shape_xml_name(model, out_id);
                    w.out.push('<');
                    w.out.push_str(&root);
                    w.out.push_str(&attrs);
                    w.out.push('>');
                    w.fields(out_id, fields)?;
                    w.out.push_str("</");
                    w.out.push_str(&root);
                    w.out.push('>');
                }
            }
        }
        _ => return Err(wire_err("body requested for a JSON protocol")),
    }
    Ok(w.out.into_bytes())
}

/// Root element name of a shape: its `xmlName` trait, else the shape name.
fn shape_xml_name(model: &Model, id: &str) -> String {
    model
        .shape_opt(id)
        .and_then(|s| trait_of(s, "smithy.api#xmlName"))
        .and_then(Value::as_str)
        .map_or_else(|| crate::model::shape_name(id).to_owned(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::escape_into;

    #[test]
    fn escapes_markup_and_quotes_but_not_unicode() {
        let mut out = String::new();
        escape_into("a&b <c> \"d\" 'e' caf\u{e9} \u{1F600}", &mut out);
        assert_eq!(
            out,
            "a&amp;b &lt;c&gt; &quot;d&quot; &apos;e&apos; caf\u{e9} \u{1F600}"
        );
        let mut twice = String::new();
        escape_into("&amp;", &mut twice);
        assert_eq!(twice, "&amp;amp;", "existing entities are escaped again");
    }
}
