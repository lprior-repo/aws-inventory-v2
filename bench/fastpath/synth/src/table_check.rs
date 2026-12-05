//! Table test: every operation of the fastsweep table is synthesized with the real models,
//! read back through the oracle, and compared cell by cell with the generator's own value
//! tree. Runs only under `cargo test`; needs `FASTPATH_MODELS`.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::base64;
use crate::generate::{V, get_member};
use crate::model::{Kind, Model, Protocol, str_trait, target_of, trait_of};
use crate::oracle::{Expected, Row, expected_rows, expected_token, snake};
use crate::respond::{SynthParams, build_output, respond};
use crate::time::{format_imf, format_iso};

/// `(model directory, operation, items path override)`, as in the fastsweep spec.
/// `Some("")` marks an operation whose output is a single row.
const TABLE: &[(&str, &str, Option<&str>)] = &[
    ("ec2", "DescribeRegions", Some("Regions")),
    ("ec2", "DescribeInstances", None),
    ("ec2", "DescribeVpcs", None),
    ("ec2", "DescribeSubnets", None),
    ("ec2", "DescribeSecurityGroups", None),
    ("ec2", "DescribeVolumes", None),
    ("ec2", "DescribeNetworkInterfaces", None),
    ("ec2", "DescribeRouteTables", None),
    ("ec2", "DescribeInternetGateways", None),
    ("ec2", "DescribeNatGateways", None),
    ("ec2", "DescribeSnapshots", None),
    ("ec2", "DescribeImages", None),
    ("ec2", "DescribeKeyPairs", Some("KeyPairs")),
    ("ec2", "DescribeLaunchTemplates", None),
    ("ec2", "DescribeAddresses", Some("Addresses")),
    ("iam", "ListRoles", None),
    ("iam", "ListUsers", None),
    ("iam", "ListPolicies", None),
    ("iam", "ListGroups", None),
    ("iam", "ListInstanceProfiles", None),
    ("sts", "GetCallerIdentity", Some("")),
    ("s3", "ListBuckets", None),
    ("route-53", "ListHostedZones", None),
    ("cloudfront", "ListDistributions", None),
    ("lambda", "ListFunctions", None),
    ("dynamodb", "ListTables", None),
    ("sqs", "ListQueues", None),
    ("sns", "ListTopics", None),
    ("sns", "ListSubscriptions", None),
    ("kms", "ListKeys", None),
    ("kms", "ListAliases", None),
    ("ecs", "ListClusters", None),
    ("cloudwatch-logs", "DescribeLogGroups", None),
    ("cloudformation", "DescribeStacks", None),
    ("rds", "DescribeDBInstances", None),
    ("rds", "DescribeDBClusters", None),
    ("elastic-load-balancing-v2", "DescribeLoadBalancers", None),
    ("elastic-load-balancing-v2", "DescribeTargetGroups", None),
    ("eks", "ListClusters", None),
    ("secrets-manager", "ListSecrets", Some("SecretList")),
    ("ssm", "DescribeParameters", Some("Parameters")),
    ("ecr", "DescribeRepositories", None),
    ("sfn", "ListStateMachines", None),
    ("kinesis", "ListStreams", Some("StreamSummaries")),
    ("elasticache", "DescribeCacheClusters", None),
    ("efs", "DescribeFileSystems", None),
    ("api-gateway", "GetRestApis", None),
    ("resource-explorer-2", "ListViews", None),
    ("resource-explorer-2", "ListResources", None),
];

const SEEDS: std::ops::RangeInclusive<u64> = 1..=5;
const ITEM_COUNTS: [usize; 3] = [0, 1, 17];
/// Large page, checked for one seed per operation to keep runtime down.
const LARGE_ITEMS: usize = 250;

fn models_dir() -> String {
    std::env::var("FASTPATH_MODELS").expect("FASTPATH_MODELS must name the models directory")
}

fn load_services() -> BTreeMap<&'static str, Model> {
    let dir = models_dir();
    let mut models = BTreeMap::new();
    for (svc, _, _) in TABLE {
        if !models.contains_key(svc) {
            let model =
                Model::load_service(&dir, svc).unwrap_or_else(|e| panic!("loading {svc}: {e}"));
            models.insert(*svc, model);
        }
    }
    models
}

#[test]
fn every_table_op_matches_the_generator_and_the_oracle() {
    let models = load_services();
    let mut failures = Vec::new();
    let mut cases = 0usize;
    let mut hits = BTreeMap::new();
    for &(svc, op, items) in TABLE {
        let model = &models[svc];
        let mut op_non_null = 0;
        let mut plan: Vec<(u64, usize)> = SEEDS
            .flat_map(|seed| ITEM_COUNTS.map(|n| (seed, n)))
            .collect();
        plan.push((1, LARGE_ITEMS));
        for (seed, n) in plan {
            cases += 1;
            if let Err(why) = check_case(model, op, items, seed, n, &mut hits, &mut op_non_null) {
                failures.push(format!("{svc} {op} seed={seed} items={n}: {why}"));
            }
        }
        // A single item may legitimately have every member omitted, but an operation over all
        // its cases must yield data.
        if op_non_null == 0 {
            failures.push(format!("{svc} {op}: no non-null cell in any case"));
        }
    }
    eprintln!(
        "checked {cases} cases over {} operations; hard-case hits: {hits:?}",
        TABLE.len()
    );
    assert!(
        failures.is_empty(),
        "{} failing cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
    for needle in [
        "ampersand",
        "angle",
        "quote",
        "backslash",
        "astral",
        "tab",
        "newline",
        "empty",
    ] {
        assert!(
            hits.get(needle).copied().unwrap_or(0) > 0,
            "no {needle} string reached the oracle"
        );
    }
}

/// Checks one case over two pages. Adds the non-null cells it read to `non_null`.
fn check_case(
    model: &Model,
    op: &str,
    items: Option<&str>,
    seed: u64,
    n: usize,
    hits: &mut BTreeMap<&'static str, usize>,
    non_null: &mut usize,
) -> Result<(), String> {
    let pages = 2;
    let mut page_rows = Vec::new();
    for page in 0..pages {
        let p = SynthParams {
            items: n,
            page,
            pages,
            seed,
            items_path_override: items,
        };
        let resp = respond(model, op, &p).map_err(|e| format!("respond: {e}"))?;
        check_well_formed(model, &resp.body)?;
        let rows = expected_rows(model, op, &resp, items).map_err(|e| format!("oracle: {e}"))?;
        let want = if items == Some("") { 1 } else { n };
        if rows.len() != want {
            return Err(format!("page {page}: {} rows, want {want}", rows.len()));
        }
        compare_with_tree(model, op, &p, &rows).map_err(|e| format!("page {page}: {e}"))?;
        for row in &rows {
            for (_, v) in row {
                if *v != Expected::Null {
                    *non_null += 1;
                }
                count_hard_cases(v, hits);
            }
        }
        check_token(model, op, &resp, page, pages)?;
        let again = respond(model, op, &p).map_err(|e| format!("respond again: {e}"))?;
        if again != resp {
            return Err(format!("page {page}: not deterministic"));
        }
        page_rows.push(rows);
    }
    if items != Some("") && n > 0 && page_rows[0] == page_rows[1] {
        return Err("pages 0 and 1 produced identical rows".into());
    }
    Ok(())
}

fn check_token(
    model: &Model,
    op: &str,
    resp: &crate::respond::Response,
    page: usize,
    pages: usize,
) -> Result<(), String> {
    let token = expected_token(model, op, resp).map_err(|e| format!("token: {e}"))?;
    let wants_token = page + 1 < pages && has_output_token(model, op)?;
    match (&token, wants_token) {
        (Some(t), true) => {
            if crate::wire::parse_token(t) != Some(page + 1) {
                return Err(format!("token {t:?} does not decode to page {}", page + 1));
            }
            if resp.next_token.as_deref() != Some(t.as_str()) {
                return Err("next_token disagrees with the body token".into());
            }
            Ok(())
        }
        (None, false) if resp.next_token.is_none() => Ok(()),
        (got, want) => Err(format!("page {page}: token {got:?}, want token: {want}")),
    }
}

/// Compares every row cell with the generator's value tree for the same parameters.
fn compare_with_tree(
    model: &Model,
    op: &str,
    p: &SynthParams<'_>,
    rows: &[Row],
) -> Result<(), String> {
    let built = build_output(model, op, p, None).map_err(|e| e.to_string())?;
    let proto = model.protocol();
    let Some(out_shape) = built.out_shape.as_deref() else {
        return Ok(());
    };
    match built.items_path.as_deref() {
        Some(path) if !path.is_empty() => {
            let segs: Vec<&str> = path.split('.').collect();
            let items: Vec<&V> = match get_member(&built.out, &segs) {
                Some(V::List(items)) => items.iter().collect(),
                _ => Vec::new(),
            };
            if items.len() != rows.len() {
                return Err(format!(
                    "generated {} items, oracle read {}",
                    items.len(),
                    rows.len()
                ));
            }
            let list_shape = list_shape_at(model, out_shape, &segs)?;
            let lm = model.list_member(&list_shape).map_err(|e| e.to_string())?;
            let item_shape = target_of(lm).map_err(|e| e.to_string())?;
            for (i, (item, row)) in items.iter().zip(rows).enumerate() {
                let scalar = !matches!(
                    model.kind(item_shape).map_err(|e| e.to_string())?,
                    Kind::Structure | Kind::Union
                );
                if scalar {
                    let want = tree_expected(model, proto, item_shape, Some(lm), Some(item))?;
                    check_cell(&row_value(row, "value")?, &want)
                        .map_err(|e| format!("item {i}: {e}"))?;
                } else {
                    compare_row(model, proto, item_shape, Some(item), row)
                        .map_err(|e| format!("item {i}: {e}"))?;
                }
            }
            Ok(())
        }
        _ => {
            let (shape, value) = match model.payload_member(out_shape).map_err(|e| e.to_string())? {
                Some((name, member)) => (
                    target_of(member).map_err(|e| e.to_string())?,
                    get_member(&built.out, &[name]),
                ),
                None => (out_shape, Some(&built.out)),
            };
            compare_row(model, proto, shape, value, &rows[0])
        }
    }
}

/// The list shape reached by walking a dotted member path from `shape`.
fn list_shape_at(model: &Model, shape: &str, segs: &[&str]) -> Result<String, String> {
    let mut cur = shape.to_owned();
    for seg in segs {
        let member = model.member(&cur, seg).map_err(|e| e.to_string())?;
        cur = target_of(member).map_err(|e| e.to_string())?.to_owned();
    }
    Ok(cur)
}

fn row_value(row: &Row, column: &str) -> Result<Expected, String> {
    row.iter()
        .find(|(c, _)| c == column)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| format!("no column {column}"))
}

fn check_cell(got: &Expected, want: &Expected) -> Result<(), String> {
    if same(want, got) {
        Ok(())
    } else {
        Err(format!("got {got:?}, want {want:?}"))
    }
}

fn compare_row(
    model: &Model,
    proto: Protocol,
    shape: &str,
    value: Option<&V>,
    row: &Row,
) -> Result<(), String> {
    let members = model.members(shape).map_err(|e| e.to_string())?;
    if row.len() != members.len() {
        return Err(format!(
            "{shape}: {} columns, want {}",
            row.len(),
            members.len()
        ));
    }
    let fields: &[(String, V)] = match value {
        Some(V::Struct(fields)) => fields,
        None => &[],
        Some(other) => return Err(format!("{shape}: value is not a structure: {other:?}")),
    };
    for (name, member) in members {
        let generated = fields.iter().find(|(n, _)| n == name).map(|(_, v)| v);
        let target = target_of(member).map_err(|e| e.to_string())?;
        let want = tree_expected(model, proto, target, Some(member), generated)?;
        let got = row_value(row, &snake(name))?;
        check_cell(&got, &want).map_err(|e| format!("{shape}.{name}: {e}"))?;
    }
    Ok(())
}

/// What a generated value must read back as.
fn tree_expected(
    model: &Model,
    proto: Protocol,
    shape: &str,
    member: Option<&Value>,
    v: Option<&V>,
) -> Result<Expected, String> {
    let Some(v) = v else {
        return Ok(Expected::Null);
    };
    // A flattened collection with no elements is absent on the wire; so is an empty prefix map.
    if let Some(m) = member {
        let empty =
            matches!(v, V::List(x) if x.is_empty()) || matches!(v, V::Map(x) if x.is_empty());
        if empty && proto.is_xml() && trait_of(m, "smithy.api#xmlFlattened").is_some() {
            return Ok(Expected::Null);
        }
        if empty && str_trait(m, "smithy.api#httpPrefixHeaders").is_some() {
            return Ok(Expected::Null);
        }
    }
    let kind = model.kind(shape).map_err(|e| e.to_string())?;
    match kind {
        Kind::Structure | Kind::Union | Kind::List | Kind::Map | Kind::Document => {
            Ok(Expected::Json(tree_json(model, proto, shape, member, v)?))
        }
        _ => scalar_expected(model, shape, member, v),
    }
}

fn scalar_expected(
    model: &Model,
    shape: &str,
    member: Option<&Value>,
    v: &V,
) -> Result<Expected, String> {
    Ok(match v {
        V::Str(s) => Expected::Text(s.clone()),
        V::Int(i) => Expected::Int(*i),
        V::Float(f) => Expected::Float(*f),
        V::Bool(b) => Expected::Bool(*b),
        // Header timestamps (IMF-fixdate) carry whole seconds only.
        V::Ts(micros) => {
            let header = member.is_some_and(|m| trait_of(m, "smithy.api#httpHeader").is_some());
            let explicit_iso = member
                .and_then(|m| str_trait(m, "smithy.api#timestampFormat"))
                .or_else(|| {
                    model
                        .shape_opt(shape)
                        .and_then(|s| str_trait(s, "smithy.api#timestampFormat"))
                })
                == Some("date-time");
            if header && !explicit_iso {
                Expected::TimestampMicrosUnix(micros - micros.rem_euclid(1_000_000))
            } else {
                Expected::TimestampMicrosUnix(*micros)
            }
        }
        V::Blob(bytes) => Expected::Text(base64::encode(bytes)),
        other => return Err(format!("unexpected scalar {other:?}")),
    })
}

/// The JSON form of a generated container, keyed by member names. Nested timestamps are in
/// wire form: a JSON number for JSON protocols, ISO 8601 for XML.
fn tree_json(
    model: &Model,
    proto: Protocol,
    shape: &str,
    member: Option<&Value>,
    v: &V,
) -> Result<Value, String> {
    let me = |e: crate::error::Error| e.to_string();
    Ok(match v {
        V::Struct(fields) => {
            let mut obj = Map::new();
            for (name, val) in fields {
                let m = model.member(shape, name).map_err(me)?;
                let target = target_of(m).map_err(me)?;
                if matches!(
                    tree_expected(model, proto, target, Some(m), Some(val))?,
                    Expected::Null
                ) {
                    continue;
                }
                obj.insert(name.clone(), tree_json(model, proto, target, Some(m), val)?);
            }
            Value::Object(obj)
        }
        V::List(items) => {
            let lm = model.list_member(shape).map_err(me)?;
            let target = target_of(lm).map_err(me)?;
            Value::Array(
                items
                    .iter()
                    .map(|it| tree_json(model, proto, target, Some(lm), it))
                    .collect::<Result<_, _>>()?,
            )
        }
        V::Map(entries) => {
            let (_, vm) = model.map_members(shape).map_err(me)?;
            let target = target_of(vm).map_err(me)?;
            let mut obj = Map::new();
            for (k, val) in entries {
                obj.insert(k.clone(), tree_json(model, proto, target, Some(vm), val)?);
            }
            Value::Object(obj)
        }
        V::Ts(micros) => ts_json(proto, member, model.shape_opt(shape), *micros),
        V::Str(s) => Value::String(s.clone()),
        V::Int(i) => Value::from(*i),
        V::Float(f) => Value::from(*f),
        V::Bool(b) => Value::Bool(*b),
        V::Blob(b) => Value::String(base64::encode(b)),
        V::Doc(d) => d.clone(),
    })
}

fn ts_json(proto: Protocol, member: Option<&Value>, shape: Option<&Value>, micros: i64) -> Value {
    let explicit = member
        .and_then(|m| str_trait(m, "smithy.api#timestampFormat"))
        .or_else(|| shape.and_then(|s| str_trait(s, "smithy.api#timestampFormat")));
    match explicit.unwrap_or(if proto.is_xml() {
        "date-time"
    } else {
        "epoch-seconds"
    }) {
        "date-time" => Value::String(format_iso(micros)),
        "http-date" => Value::String(format_imf(micros)),
        _ if micros % 1_000_000 == 0 => Value::from(micros / 1_000_000),
        _ => Value::from(micros as f64 / 1e6),
    }
}

/// Equality with JSON numbers compared by value, so integer and float spellings agree.
fn same(want: &Expected, got: &Expected) -> bool {
    match (want, got) {
        (Expected::Json(a), Expected::Json(b)) => json_same(a, b),
        _ => want == got,
    }
}

fn json_same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_i64(), y.as_i64()) {
            (Some(i), Some(j)) => i == j,
            _ => x.as_f64() == y.as_f64(),
        },
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| json_same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, p)| y.get(k).is_some_and(|q| json_same(p, q)))
        }
        _ => a == b,
    }
}

fn has_output_token(model: &Model, op: &str) -> Result<bool, String> {
    let operation = model.operation(op).map_err(|e| e.to_string())?;
    let paged = model.paginated(operation).map_err(|e| e.to_string())?;
    Ok(paged.and_then(|p| p.output_token).is_some())
}

fn check_well_formed(model: &Model, body: &[u8]) -> Result<(), String> {
    if body.is_empty() {
        return Ok(());
    }
    let text = std::str::from_utf8(body).map_err(|e| e.to_string())?;
    if model.protocol().is_xml() {
        roxmltree::Document::parse(text).map_err(|e| format!("XML: {e}"))?;
    } else {
        serde_json::from_slice::<Value>(body).map_err(|e| format!("JSON: {e}"))?;
    }
    Ok(())
}

/// Records which hard-case strings the oracle actually read, so coverage is checkable.
fn count_hard_cases(v: &Expected, hits: &mut BTreeMap<&'static str, usize>) {
    match v {
        Expected::Text(s) => {
            for (name, needle) in [
                ("ampersand", "&"),
                ("angle", "<"),
                ("quote", "\""),
                ("backslash", "\\"),
                ("astral", "\u{1F600}"),
                ("tab", "\t"),
                ("newline", "\n"),
                ("empty", ""),
            ] {
                if (needle.is_empty() && s.is_empty()) || (!needle.is_empty() && s.contains(needle))
                {
                    *hits.entry(name).or_default() += 1;
                }
            }
        }
        Expected::Json(j) => count_json(j, hits),
        _ => {}
    }
}

fn count_json(j: &Value, hits: &mut BTreeMap<&'static str, usize>) {
    match j {
        Value::String(s) => count_hard_cases(&Expected::Text(s.clone()), hits),
        Value::Array(a) => a.iter().for_each(|x| count_json(x, hits)),
        Value::Object(o) => o.values().for_each(|x| count_json(x, hits)),
        _ => {}
    }
}
