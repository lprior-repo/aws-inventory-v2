//! SDK baseline adapter: typed SDK output -> the same PGCOPY tuples the
//! generated decoder writes. This is the work any SDK-based collector must do
//! to get rows into PostgreSQL.

use aws_sdk_resourceexplorer2::types::{Resource, ResourceProperty};
use aws_smithy_types::{DateTime, Document, Number, date_time::Format};
use fastpath::copy::CopyBuf;
use fastpath::json::write_string;

const PG_EPOCH_UNIX: i64 = 946_684_800;

fn text(out: &mut CopyBuf, v: Option<&str>) {
    match v {
        Some(s) => out.bytes(s.as_bytes()).expect("field fits"),
        None => out.null(),
    }
}

fn timestamp(out: &mut CopyBuf, v: Option<&DateTime>) {
    match v {
        Some(t) => out.timestamptz_us(
            (t.secs() - PG_EPOCH_UNIX) * 1_000_000 + i64::from(t.subsec_nanos() / 1000),
        ),
        None => out.null(),
    }
}

pub fn views(out: &mut CopyBuf, prefix: &[u8], views: &[String]) {
    for v in views {
        out.begin_prefixed_row(prefix, 1);
        out.bytes(v.as_bytes()).expect("field fits");
    }
}

pub fn resources(out: &mut CopyBuf, prefix: &[u8], resources: &[Resource], scratch: &mut Vec<u8>) {
    for r in resources {
        out.begin_prefixed_row(prefix, 8);
        text(out, r.arn());
        text(out, r.owning_account_id());
        text(out, r.region());
        text(out, r.resource_type());
        text(out, r.service());
        text(out, r.cfn_resource_type());
        timestamp(out, r.last_reported_at());
        // The SDK collapses a missing list and an empty one; fixtures always send it.
        scratch.clear();
        scratch.push(1); // jsonb version byte
        properties_json(scratch, r.properties());
        out.bytes(scratch).expect("field fits");
    }
}

fn properties_json(out: &mut Vec<u8>, props: &[ResourceProperty]) {
    out.push(b'[');
    for (i, p) in props.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.push(b'{');
        let mut first = true;
        let mut key = |out: &mut Vec<u8>, k: &[u8]| {
            if !first {
                out.push(b',');
            }
            first = false;
            out.extend_from_slice(k);
        };
        if let Some(d) = p.data() {
            key(out, b"\"Data\":");
            document(out, d);
        }
        if let Some(t) = p.last_reported_at() {
            key(out, b"\"LastReportedAt\":");
            write_string(
                out,
                t.fmt(Format::DateTime).expect("formattable").as_bytes(),
            );
        }
        if let Some(n) = p.name() {
            key(out, b"\"Name\":");
            write_string(out, n.as_bytes());
        }
        out.push(b'}');
    }
    out.push(b']');
}

fn document(out: &mut Vec<u8>, d: &Document) {
    match d {
        Document::Object(map) => {
            out.push(b'{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_string(out, k.as_bytes());
                out.push(b':');
                document(out, v);
            }
            out.push(b'}');
        }
        Document::Array(items) => {
            out.push(b'[');
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                document(out, v);
            }
            out.push(b']');
        }
        Document::Number(Number::PosInt(v)) => out.extend_from_slice(v.to_string().as_bytes()),
        Document::Number(Number::NegInt(v)) => out.extend_from_slice(v.to_string().as_bytes()),
        Document::Number(Number::Float(v)) => out.extend_from_slice(v.to_string().as_bytes()),
        Document::String(s) => write_string(out, s.as_bytes()),
        Document::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Document::Null => out.extend_from_slice(b"null"),
    }
}
