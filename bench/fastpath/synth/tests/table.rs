//! Synthesizes every operation of the fastsweep operation table with the real models, then
//! reads each response back through the oracle.

use std::collections::BTreeMap;

use synth::{Expected, Model, SynthParams, expected_rows, expected_token, parse_token, respond};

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

fn models_dir() -> String {
    std::env::var("FASTPATH_MODELS").expect("FASTPATH_MODELS must name the models directory")
}

/// Checks one response: body well-formed, row count, token round trip and determinism.
/// Checks one case. Adds the non-null cells it read to `non_null`.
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
    let params = |page| SynthParams {
        items: n,
        page,
        pages,
        seed,
        items_path_override: items,
    };
    let mut all_tokens_ok = true;
    for page in 0..pages {
        let p = params(page);
        let resp = respond(model, op, &p).map_err(|e| format!("respond: {e}"))?;
        check_well_formed(model, &resp.body)?;
        let rows = expected_rows(model, op, &resp, items).map_err(|e| format!("oracle: {e}"))?;
        let want = if items == Some("") { 1 } else { n };
        if rows.len() != want {
            return Err(format!("page {page}: {} rows, want {want}", rows.len()));
        }
        for row in &rows {
            for (_, v) in row {
                if *v != Expected::Null {
                    *non_null += 1;
                }
                count_hard_cases(v, hits);
            }
        }
        let token = expected_token(model, op, &resp).map_err(|e| format!("token: {e}"))?;
        let wants_token = page + 1 < pages && has_output_token(model, op)?;
        match (&token, wants_token) {
            (Some(t), true) => {
                if parse_token(t) != Some(page + 1) {
                    return Err(format!("token {t:?} does not decode to page {}", page + 1));
                }
                if resp.next_token.as_deref() != Some(t.as_str()) {
                    all_tokens_ok = false;
                }
            }
            (None, false) => {
                if resp.next_token.is_some() {
                    return Err(format!(
                        "page {page}: next_token set without a token in the body"
                    ));
                }
            }
            (got, want) => return Err(format!("page {page}: token {got:?}, want token: {want}")),
        }
        let again = respond(model, op, &p).map_err(|e| format!("respond again: {e}"))?;
        if again != resp {
            return Err(format!("page {page}: not deterministic"));
        }
    }
    if !all_tokens_ok {
        return Err("next_token disagrees with the body token".into());
    }
    Ok(())
}

fn has_output_token(model: &Model, op: &str) -> Result<bool, String> {
    let operation = model.operation(op).map_err(|e| e.to_string())?;
    let paged = model.paginated(operation).map_err(|e| e.to_string())?;
    Ok(paged.and_then(|p| p.output_token).is_some())
}

fn check_well_formed(model: &Model, body: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(body).map_err(|e| e.to_string())?;
    if model.protocol().is_xml() {
        roxmltree::Document::parse(text).map_err(|e| format!("XML: {e}"))?;
    } else {
        serde_json::from_slice::<serde_json::Value>(body).map_err(|e| format!("JSON: {e}"))?;
    }
    Ok(())
}

/// Records which hard-case strings the oracle actually saw, so coverage is checkable.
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

fn count_json(j: &serde_json::Value, hits: &mut BTreeMap<&'static str, usize>) {
    match j {
        serde_json::Value::String(s) => count_hard_cases(&Expected::Text(s.clone()), hits),
        serde_json::Value::Array(a) => a.iter().for_each(|x| count_json(x, hits)),
        serde_json::Value::Object(o) => o.values().for_each(|x| count_json(x, hits)),
        _ => {}
    }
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
fn every_table_op_round_trips_through_the_oracle() {
    let models = load_services();
    let mut failures = Vec::new();
    let mut cases = 0usize;
    let mut hits = BTreeMap::new();
    for &(svc, op, items) in TABLE {
        let model = &models[svc];
        let mut op_non_null = 0;
        for seed in SEEDS {
            for n in ITEM_COUNTS {
                cases += 1;
                if let Err(why) = check_case(model, op, items, seed, n, &mut hits, &mut op_non_null)
                {
                    failures.push(format!("{svc} {op} seed={seed} items={n}: {why}"));
                }
            }
        }
        // A single item may legitimately have every member omitted, but an operation
        // over all its cases must yield data.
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
