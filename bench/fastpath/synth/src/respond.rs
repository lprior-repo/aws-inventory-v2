//! Synthesizes one response page for an operation, with the wire format of its protocol.

use crate::base64;
use crate::error::{Error, Result, model_err, wire_err};
use crate::generate::{Gen, V, remove_member, set_member};
use crate::json_out;
use crate::model::{Model, Operation, Protocol, str_trait, target_of, trait_of};
use crate::rng::Rng;
use crate::support::check_operation;
use crate::time::{format_imf, format_iso};
use crate::wire::{TsFormat, token_for, ts_format};
use crate::xml_out;

/// Largest item count one page may hold.
pub(crate) const MAX_ITEMS: usize = 100_000;
/// Largest page count one sequence may have.
pub(crate) const MAX_PAGES: usize = 10_000;

/// Parameters for one synthesized response page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SynthParams<'a> {
    /// Items on this page (at most 100,000).
    pub items: usize,
    /// Zero-based index of this page.
    pub page: usize,
    /// Total pages (at most 10,000). A token is returned while `page + 1 < pages`.
    pub pages: usize,
    /// Seed for every generated value.
    pub seed: u64,
    /// Dotted member path to the items list. `Some("")` makes the whole output one row.
    /// Overrides the path from `smithy.api#paginated`.
    pub items_path_override: Option<&'a str>,
}

/// A synthesized HTTP response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The pagination token written to the body, unescaped.
    pub next_token: Option<String>,
}

/// The generated output tree of one page, before it is encoded.
pub(crate) struct Built {
    pub(crate) out: V,
    pub(crate) out_shape: Option<String>,
    /// Items path in effect, if any (`Some("")` means the output is one row). Read by tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) items_path: Option<String>,
    pub(crate) next_token: Option<String>,
}

/// Builds the output tree for `op` under `p`, placing items and the token.
pub(crate) fn build_output(
    model: &Model,
    op: &str,
    p: &SynthParams<'_>,
    ids: Option<&[String]>,
) -> Result<Built> {
    if p.items > MAX_ITEMS {
        return Err(model_err(format!(
            "{} items exceeds the cap of {MAX_ITEMS}",
            p.items
        )));
    }
    if p.pages > MAX_PAGES {
        return Err(model_err(format!(
            "{} pages exceeds the cap of {MAX_PAGES}",
            p.pages
        )));
    }
    if p.page >= p.pages {
        return Err(model_err(format!(
            "page {} is not below {}",
            p.page, p.pages
        )));
    }
    let operation = model.operation(op)?;
    check_operation(model, operation)?;
    let out_shape = model.output_shape(operation)?;
    let paged = model.paginated(operation)?;
    let generator = Gen {
        model,
        seed: p.seed,
    };
    let mut out = match out_shape.as_deref() {
        Some(shape) => generator.value(shape, op, 0)?,
        None => V::Struct(Vec::new()),
    };

    let items_path = p
        .items_path_override
        .or(paged.as_ref().and_then(|x| x.items.as_deref()))
        .map(str::to_owned);
    match items_path.as_deref() {
        Some("") => {}
        Some(path) => {
            let out_id = out_shape
                .as_deref()
                .ok_or_else(|| model_err(format!("{op} has no output to hold items")))?;
            let segs: Vec<&str> = path.split('.').collect();
            let list_shape = member_target(model, out_id, &segs)?;
            let item_shape = target_of(model.list_member(&list_shape)?)?;
            // The page index is part of each item's key, so pages differ.
            let items = (0..p.items)
                .map(|i| {
                    let item_generator =
                        ids.and_then(|values| values.get(i))
                            .map_or(generator, |id| Gen {
                                model,
                                seed: stable_seed(p.seed, id),
                            });
                    let key = ids.and_then(|values| values.get(i)).map_or_else(
                        || format!("{path}#p{}[{i}]", p.page),
                        |id| format!("{path}#id[{id}]"),
                    );
                    item_generator.item(item_shape, &key)
                })
                .collect::<Result<Vec<_>>>()?;
            set_member(&mut out, &segs, V::List(items))?;
        }
        None if paged.is_some() => {
            return Err(model_err(format!(
                "{op} is paginated but has no items path; pass items_path_override"
            )));
        }
        None => {}
    }

    let mut next_token = None;
    if let Some(token_path) = paged.as_ref().and_then(|x| x.output_token.as_deref()) {
        let segs: Vec<&str> = token_path.split('.').collect();
        match p.page.checked_add(1).filter(|next| *next < p.pages) {
            Some(next) => {
                let token = token_for(next);
                set_member(&mut out, &segs, V::Str(token.clone()))?;
                next_token = Some(token);
            }
            None => remove_member(&mut out, &segs),
        }
    }
    Ok(Built {
        out,
        out_shape,
        items_path,
        next_token,
    })
}

/// Builds the response for `op` under `p`.
pub fn respond(model: &Model, op: &str, p: &SynthParams<'_>) -> Result<Response> {
    respond_inner(model, op, p, None)
}

/// [`respond`], with the top-level member `id_member` of item `j` on the page set to `ids[j]`.
/// Everything else is generated as `respond` generates it, so the response is as real as
/// `respond`'s. `ids` must hold one entry per item of the page.
pub fn respond_with_ids(
    model: &Model,
    op: &str,
    p: &SynthParams<'_>,
    id_member: &str,
    ids: &[String],
) -> Result<Response> {
    respond_inner(model, op, p, Some((id_member, ids)))
}

fn respond_inner(
    model: &Model,
    op: &str,
    p: &SynthParams<'_>,
    ids: Option<(&str, &[String])>,
) -> Result<Response> {
    let operation = model.operation(op)?;
    let built = build_output(model, op, p, ids)?;
    let protocol = model.protocol();
    let request_id = request_id(p.seed);
    let status_code = status_default(operation);
    let out_shape = built.out_shape.as_deref();
    let mut out = built.out;
    if let Some((member, ids)) = ids {
        set_item_ids(&mut out, built.items_path.as_deref(), member, ids)?;
    }
    if let Some(shape) = out_shape {
        for (name, member) in model.members(shape)? {
            if trait_of(member, "smithy.api#httpResponseCode").is_some() {
                crate::generate::set_member(&mut out, &[name], V::Int(i64::from(status_code)))?;
            }
        }
    }

    let mut headers = vec![("Content-Type".to_owned(), content_type(protocol).to_owned())];
    match protocol {
        Protocol::AwsJson10 | Protocol::AwsJson11 | Protocol::RestJson1 => {
            headers.push(("x-amzn-RequestId".to_owned(), request_id.clone()));
        }
        Protocol::RestXml => headers.push(("x-amz-request-id".to_owned(), request_id.clone())),
        Protocol::AwsQuery | Protocol::Ec2Query => {}
    }
    let (bound, status) = bound_values(model, out_shape, &out)?;
    headers.extend(bound);
    let body = if protocol.is_xml() {
        xml_out::body(model, protocol, op, out_shape, &out, &request_id)?
    } else {
        json_out::body(model, protocol, out_shape, &out)?
    };
    Ok(Response {
        status: status.unwrap_or(status_code),
        headers,
        body,
        next_token: built.next_token,
    })
}

/// Stable per-resource seed for mock fields.  Sharded and unsharded pages then carry the
/// same payload for an ID instead of generating fields from its page ordinal.
fn stable_seed(seed: u64, id: &str) -> u64 {
    id.bytes().fold(seed ^ 0x9e37_79b9_7f4a_7c15, |h, b| {
        h.wrapping_mul(1_099_511_628_211).wrapping_add(u64::from(b))
    })
}

fn status_default(operation: &Operation) -> u16 {
    operation.http.as_ref().map_or(200, |h| h.code)
}

/// Sets `member` of each item of the items list at `items_path` to the matching entry of
/// `ids`. The list must hold exactly one item per id. A missing member is added at the end.
fn set_item_ids(out: &mut V, items_path: Option<&str>, member: &str, ids: &[String]) -> Result<()> {
    let path = items_path
        .filter(|p| !p.is_empty())
        .ok_or_else(|| model_err("item ids need an items path"))?;
    let mut node: &mut V = out;
    for seg in path.split('.') {
        let V::Struct(fields) = node else {
            return Err(model_err(format!("items path {path} leaves the structure")));
        };
        node = match fields.iter_mut().find(|(n, _)| n == seg) {
            Some((_, v)) => v,
            None => return Err(model_err(format!("items path {path} is missing"))),
        };
    }
    let V::List(items) = node else {
        return Err(model_err(format!("items path {path} is not a list")));
    };
    if items.len() != ids.len() {
        return Err(model_err(format!(
            "{} items for {} ids",
            items.len(),
            ids.len()
        )));
    }
    for (item, id) in items.iter_mut().zip(ids) {
        let V::Struct(fields) = item else {
            return Err(model_err("an item is not a structure"));
        };
        match fields.iter_mut().find(|(n, _)| n == member) {
            Some((_, v)) => *v = V::Str(id.clone()),
            None => fields.push((member.to_owned(), V::Str(id.clone()))),
        }
    }
    Ok(())
}

/// Shape id of the member at a dotted path from `shape`.
fn member_target(model: &Model, shape: &str, segs: &[&str]) -> Result<String> {
    let mut cur = shape.to_owned();
    for seg in segs {
        cur = target_of(model.member(&cur, seg)?)?.to_owned();
    }
    Ok(cur)
}

/// Headers and status taken from the members bound to them.
type BoundValues = (Vec<(String, String)>, Option<u16>);

/// Header and status values taken from `httpHeader`, `httpPrefixHeaders` and
/// `httpResponseCode` members.
fn bound_values(model: &Model, out_shape: Option<&str>, out: &V) -> Result<BoundValues> {
    let (Some(shape), V::Struct(fields)) = (out_shape, out) else {
        return Ok((Vec::new(), None));
    };
    let mut headers = Vec::new();
    let mut status = None;
    for (name, member) in model.members(shape)? {
        let Some((_, v)) = fields.iter().find(|(n, _)| n == name) else {
            continue;
        };
        if let Some(header) = str_trait(member, "smithy.api#httpHeader") {
            headers.push((header.to_owned(), header_text(model, member, v)?));
        } else if let Some(prefix) = str_trait(member, "smithy.api#httpPrefixHeaders") {
            let V::Map(entries) = v else {
                return Err(wire_err(format!("{name} is not a map")));
            };
            for (k, item) in entries {
                headers.push((format!("{prefix}{k}"), header_text(model, member, item)?));
            }
        } else if trait_of(member, "smithy.api#httpResponseCode").is_some() {
            let V::Int(code) = v else {
                return Err(wire_err(format!("{name} is not an integer")));
            };
            let valid = u16::try_from(*code)
                .ok()
                .filter(|c| (100..=599).contains(c))
                .ok_or_else(|| wire_err(format!("status {code} out of range")))?;
            status = Some(valid);
        }
    }
    Ok((headers, status))
}

/// Text of a value bound to a header. Timestamps use the member's `timestampFormat`, with
/// IMF-fixdate as the default.
fn header_text(model: &Model, member: &serde_json::Value, v: &V) -> Result<String> {
    Ok(match v {
        V::Str(s) => s.clone(),
        V::Int(i) => i.to_string(),
        V::Bool(b) => b.to_string(),
        V::Float(f) => f.to_string(),
        V::Ts(micros) => {
            let target = target_of(member).ok().and_then(|t| model.shape_opt(t));
            match ts_format(TsFormat::HttpDate, Some(member), target) {
                TsFormat::HttpDate => format_imf(*micros),
                TsFormat::DateTime => format_iso(*micros),
                TsFormat::Epoch => (micros / 1_000_000).to_string(),
            }
        }
        V::Blob(bytes) => base64::encode(bytes),
        _ => return Err(Error::Unsupported("header value of this shape".into())),
    })
}

fn content_type(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::AwsJson10 => "application/x-amz-json-1.0",
        Protocol::AwsJson11 => "application/x-amz-json-1.1",
        Protocol::RestJson1 => "application/json",
        Protocol::AwsQuery | Protocol::Ec2Query => "text/xml",
        Protocol::RestXml => "application/xml",
    }
}

/// A deterministic UUID-shaped request id.
fn request_id(seed: u64) -> String {
    let mut rng = Rng::at(seed, "request-id");
    let mut hex = |digits: u32| {
        let mask = (1u64 << (digits * 4)) - 1;
        format!(
            "{:0width$x}",
            rng.next_u64() & mask,
            width = digits as usize
        )
    };
    format!("{}-{}-{}-{}-{}", hex(8), hex(4), hex(4), hex(4), hex(12))
}
