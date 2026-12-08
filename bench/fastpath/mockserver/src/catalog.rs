//! What the synth-driven mock serves: the services, the items each operation returns in each
//! region, and the rows a sweep must load for them. `expected` and the server read the same
//! numbers, so a test can compare the database with what the mock promised.

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use synth::{Model, Protocol};

/// Model directories under the models root. The same set `fastpath/build.rs` generates from.
pub const SERVICE_DIRS: &[&str] = &[
    "ec2",
    "iam",
    "sts",
    "dynamodb",
    "sqs",
    "sns",
    "kms",
    "ecs",
    "cloudwatch-logs",
    "cloudformation",
    "rds",
    "elastic-load-balancing-v2",
    "secrets-manager",
    "ssm",
    "ecr",
    "sfn",
    "kinesis",
    "elasticache",
    "resource-explorer-2",
    "s3",
    "route-53",
    "cloudfront",
    "lambda",
    "eks",
    "efs",
    "api-gateway",
];

/// Regions the mock knows, in the order `--regions-count` takes a prefix of.
pub const REGIONS: &[&str] = &[
    "us-east-1",
    "us-east-2",
    "us-west-1",
    "us-west-2",
    "eu-west-1",
    "eu-west-2",
    "eu-west-3",
    "eu-central-1",
    "eu-north-1",
    "ap-south-1",
    "ap-northeast-1",
    "ap-northeast-2",
    "ap-northeast-3",
    "ap-southeast-1",
    "ap-southeast-2",
    "ca-central-1",
    "sa-east-1",
];

/// Account GetCallerIdentity reports.
pub const ACCOUNT: &str = "123456789012";

/// Region column of global operations, as the sweep writes it.
pub const GLOBAL_REGION: &str = "global";

/// Operations that carry most of the resources. Weight 10; every other operation weighs 1.
const HEAVY: &[(&str, &str)] = &[
    ("ec2", "DescribeInstances"),
    ("ec2", "DescribeSecurityGroups"),
    ("ec2", "DescribeNetworkInterfaces"),
    ("ec2", "DescribeVolumes"),
    ("ec2", "DescribeSubnets"),
    ("iam", "ListRoles"),
    ("iam", "ListPolicies"),
    ("s3", "ListBuckets"),
    ("lambda", "ListFunctions"),
    ("logs", "DescribeLogGroups"),
    ("ssm", "DescribeParameters"),
];

/// Items paths the generated decoders use in place of the model's own paginated path.
/// Mirrors the `op_items` entries in `fastpath/build.rs`.
const ITEMS_PATHS: &[(&str, &str, &str)] = &[
    ("ec2", "DescribeRegions", "Regions"),
    ("ec2", "DescribeKeyPairs", "KeyPairs"),
    ("ec2", "DescribeAddresses", "Addresses"),
    ("sts", "GetCallerIdentity", ""),
    ("secretsmanager", "ListSecrets", "SecretList"),
    ("ssm", "DescribeParameters", "Parameters"),
    ("kinesis", "ListStreams", "StreamSummaries"),
];

/// Where a request carries a pagination member on the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wire {
    /// A key of a JSON request body.
    Json(String),
    /// A field of a form-encoded body (awsQuery, ec2Query).
    Form(String),
    /// A query string parameter (REST bindings).
    Query(String),
}

/// One service model and the endpoint prefix its hosts use.
pub struct Service {
    pub prefix: String,
    pub model: Model,
}

/// One served operation of the registry.
pub struct Op {
    pub service: usize,
    pub name: String,
    pub table: &'static str,
    pub global: bool,
    pub paginated: bool,
    /// Largest page the service serves, derived from the model or a documented service cap.
    pub max_page: Option<usize>,
    /// Page size when the request names none.
    pub default_page: usize,
    pub items_path: Option<&'static str>,
    pub token: Option<Wire>,
    pub page_size: Option<Wire>,
    /// Constant item count, for operations that are not weighted.
    pub fixed: Option<u64>,
    pub weight: u64,
    /// Items per region index (regional operations).
    pub items: Vec<u64>,
    /// Items of a global operation.
    pub global_items: u64,
    /// Sharded listing, from `OpMeta::shard`.
    pub shard: Option<fastpath::shard::Shard>,
}

/// Where a request is served.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Global,
    Region(usize),
}

/// The slice of a result set one response holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Page {
    pub index: u64,
    pub pages: u64,
    pub items: u64,
}

/// Items per page for an operation whose request asks for `requested` items (`None`: it names
/// none). Clamped to the service maximum and to the mock's `--page-cap`.
pub fn page_size(op: &Op, requested: Option<u64>, cap: Option<u64>) -> u64 {
    let mut size = requested.unwrap_or(op.default_page as u64);
    if let Some(max) = op.max_page {
        size = size.min(max as u64);
    }
    if let Some(cap) = cap {
        size = size.min(cap);
    }
    size.max(1)
}

/// Pages a result set of `total` items takes at `size` items a page. An empty set is one page.
pub fn page_count(total: u64, size: u64) -> u64 {
    total.div_ceil(size.max(1)).max(1)
}

/// Page `index` (of `pages`) of a result set of `total` items, `size` items a page.
pub fn page_of(total: u64, size: u64, index: u64, pages: u64) -> Page {
    let items = if index + 1 < pages {
        size
    } else {
        total - index * size
    };
    Page {
        index,
        pages,
        items,
    }
}

/// The whole served world for one configuration.
pub struct Catalog {
    pub services: Vec<Service>,
    pub ops: Vec<Op>,
    pub regions: Vec<String>,
    /// Largest page the mock serves (`--page-cap`), if any.
    pub page_cap: Option<u64>,
    index: HashMap<(String, String), usize>,
}

impl Catalog {
    /// Loads the models under `models` and distributes `resources` items over the operations
    /// and the first `regions_count` regions. `page_cap` caps every page at that many items.
    pub fn load(
        models: &Path,
        regions_count: usize,
        resources: u64,
        page_cap: Option<u64>,
        hot: Option<&Hot>,
    ) -> Result<Self, String> {
        if !(1..=REGIONS.len()).contains(&regions_count) {
            return Err(format!(
                "--regions-count must be between 1 and {}",
                REGIONS.len()
            ));
        }
        if page_cap == Some(0) {
            return Err("--page-cap must be at least 1".into());
        }
        let regions: Vec<String> = REGIONS[..regions_count]
            .iter()
            .map(|r| (*r).to_owned())
            .collect();
        let mut services = Vec::new();
        let mut ops = Vec::new();
        for dir in SERVICE_DIRS {
            let path = model_path(models, dir)?;
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let root: Value =
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            let model = Model::from_root(&root).map_err(|e| format!("{dir}: {e}"))?;
            let prefix = model.endpoint_prefix().to_owned();
            let service = services.len();
            for entry in fastpath::ops::ALL {
                if entry.meta.service_endpoint_prefix == prefix {
                    ops.push(make_op(service, &model, &root, entry, regions_count)?);
                }
            }
            services.push(Service { prefix, model });
        }
        if ops.len() != fastpath::ops::ALL.len() {
            return Err("some registry operations have no model in SERVICE_DIRS".into());
        }
        let mut index = HashMap::new();
        for (i, op) in ops.iter().enumerate() {
            let prefix = services[op.service].prefix.clone();
            index.insert((prefix, op.name.clone()), i);
        }
        let mut catalog = Self {
            services,
            ops,
            regions,
            page_cap,
            index,
        };
        catalog.distribute(resources, hot)?;
        Ok(catalog)
    }

    /// Registry operation index for an endpoint prefix and operation name.
    pub fn find(&self, prefix: &str, op: &str) -> Option<usize> {
        self.index.get(&(prefix.to_owned(), op.to_owned())).copied()
    }

    /// Service index for an endpoint prefix.
    pub fn service(&self, prefix: &str) -> Option<usize> {
        self.services.iter().position(|s| s.prefix == prefix)
    }

    /// Item count of operation `op` in `scope`.
    pub fn items(&self, op: &Op, scope: Scope) -> u64 {
        if let Some(fixed) = op.fixed {
            return fixed;
        }
        match scope {
            Scope::Global => op.global_items,
            Scope::Region(r) => op.items.get(r).copied().unwrap_or(0),
        }
    }

    /// Rows a sweep must store for every table and region: `{table: {region: rows}}`.
    ///
    /// With `--page-cap`, the object also carries `"__page_cap"` and `"__pages"`
    /// (`{table: {region: pages}}`) at the model's maximum page size, capped. Row totals are the
    /// same with or without the cap.
    pub fn expected(&self) -> Value {
        let mut tables = Map::new();
        let mut pages = Map::new();
        for op in &self.ops {
            let mut rows = Map::new();
            let mut op_pages = Map::new();
            let size = page_size(op, op.max_page.map(|m| m as u64), self.page_cap);
            for (name, _, items) in self.expected_cells(op) {
                let count = if op.paginated {
                    page_count(items, size)
                } else {
                    1
                };
                rows.insert(name.clone(), Value::from(items));
                op_pages.insert(name, Value::from(count));
            }
            tables.insert(op.table.to_owned(), Value::Object(rows));
            pages.insert(op.table.to_owned(), Value::Object(op_pages));
        }
        if let Some(cap) = self.page_cap {
            tables.insert("__page_cap".to_owned(), Value::from(cap));
            tables.insert("__pages".to_owned(), Value::Object(pages));
        }
        Value::Object(tables)
    }

    /// The (region label, scope, items) cells `expected` reports for `op`.
    fn expected_cells(&self, op: &Op) -> Vec<(String, Scope, u64)> {
        if op.fixed.is_some() {
            let scope = Scope::Region(0);
            vec![(self.regions[0].clone(), scope, self.items(op, scope))]
        } else if op.global {
            vec![(GLOBAL_REGION.to_owned(), Scope::Global, op.global_items)]
        } else {
            self.regions
                .iter()
                .enumerate()
                .map(|(r, name)| {
                    let scope = Scope::Region(r);
                    (name.clone(), scope, self.items(op, scope))
                })
                .collect()
        }
    }

    /// Every (scope, items) the mock can be asked about for `op`: one per region, or the global
    /// scope. The response bytes differ per scope, so the warm-up covers each of them.
    pub fn scopes(&self, op: &Op) -> Vec<(Scope, u64)> {
        if op.global {
            vec![(Scope::Global, self.items(op, Scope::Global))]
        } else {
            (0..self.regions.len())
                .map(|r| (Scope::Region(r), self.items(op, Scope::Region(r))))
                .collect()
        }
    }

    /// Spreads `resources` over the weighted (operation, region) cells, so the sum is exact.
    /// The hot region's named operations take their exact counts first; the rest is spread.
    fn distribute(&mut self, resources: u64, hot: Option<&Hot>) -> Result<(), String> {
        let k = self.regions.len();
        let mut fixed: Vec<(usize, usize, u64)> = Vec::new();
        if let Some(hot) = hot {
            if hot.region >= k {
                return Err("--hot-region is outside the regions the mock serves".into());
            }
            for (name, count) in &hot.items {
                let op = self
                    .ops
                    .iter()
                    .position(|o| o.name == *name && !o.global && o.fixed.is_none())
                    .ok_or_else(|| format!("--hot-items: no regional operation {name}"))?;
                fixed.push((op, hot.region, *count));
            }
        }
        let taken: u64 = fixed.iter().map(|f| f.2).sum();
        let left = resources
            .checked_sub(taken)
            .ok_or("--hot-items count more resources than --resources")?;
        // (operation, region index or None for global, weight)
        let mut cells: Vec<(usize, Option<usize>, u64)> = Vec::new();
        for (i, op) in self.ops.iter().enumerate() {
            if op.fixed.is_some() {
                continue;
            }
            if op.global {
                cells.push((i, None, op.weight));
            } else {
                for r in 0..k {
                    if fixed.iter().any(|f| f.0 == i && f.1 == r) {
                        continue;
                    }
                    cells.push((i, Some(r), op.weight * region_weight(r)));
                }
            }
        }
        for (op, region, count) in fixed {
            self.ops[op].items[region] = count;
        }
        let weights: Vec<u64> = cells.iter().map(|c| c.2).collect();
        let shares = distribute(left, &weights);
        for ((op, region, _), n) in cells.into_iter().zip(shares) {
            let op = &mut self.ops[op];
            match region {
                None => op.global_items = n,
                Some(r) => op.items[r] = n,
            }
        }
        Ok(())
    }
}

/// A region with fixed item counts for some operations, for big-account workloads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hot {
    /// Index into the regions the mock serves.
    pub region: usize,
    /// Operation name and its item count in that region. The rest of `--resources` is spread
    /// over the other cells.
    pub items: Vec<(String, u64)>,
}

/// Weight of region `index`: 1, 2 or 3, fixed per position.
pub fn region_weight(index: usize) -> u64 {
    1 + (index % 3) as u64
}

/// Integer shares of `total` proportional to `weights`, summing to exactly `total`. Remainders
/// go to the largest fractions, ties to the lower index.
pub fn distribute(total: u64, weights: &[u64]) -> Vec<u64> {
    let sum: u128 = weights.iter().map(|w| u128::from(*w)).sum();
    if sum == 0 {
        return vec![0; weights.len()];
    }
    let total = u128::from(total);
    let mut shares: Vec<u64> = weights
        .iter()
        .map(|w| u64::try_from(total * u128::from(*w) / sum).unwrap_or(u64::MAX))
        .collect();
    let given: u128 = shares.iter().map(|s| u128::from(*s)).sum();
    let mut left = total - given;
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(total * u128::from(weights[i]) % sum), i));
    for i in order {
        if left == 0 {
            break;
        }
        shares[i] += 1;
        left -= 1;
    }
    shares
}

/// Whether operations of `prefix` (or this one) are served from a global endpoint.
pub fn is_global(prefix: &str, op: &str) -> bool {
    matches!(prefix, "iam" | "route53" | "cloudfront") || (prefix == "s3" && op == "ListBuckets")
}

/// Lambda accepts `MaxItems` up to 10,000, but returns at most 50 functions per response.
fn largest_page(prefix: &str, op: &str, registry_max: Option<i64>) -> Option<usize> {
    if (prefix, op) == ("lambda", "ListFunctions") {
        return Some(50);
    }
    registry_max.and_then(|max| usize::try_from(max).ok())
}

fn make_op(
    service: usize,
    model: &Model,
    root: &Value,
    entry: &fastpath::OpEntry,
    regions: usize,
) -> Result<Op, String> {
    let meta = &entry.meta;
    let name = meta.operation;
    let prefix = meta.service_endpoint_prefix;
    let operation = model
        .operation(name)
        .map_err(|e| format!("{prefix}:{name}: {e}"))?;
    let paginated = model
        .paginated(operation)
        .map_err(|e| format!("{prefix}:{name}: {e}"))?;
    let (token, page_size) = match &paginated {
        Some(p) => (
            p.input_token
                .as_deref()
                .and_then(|m| input_wire(root, model.protocol(), &operation.id, m)),
            p.page_size
                .as_deref()
                .and_then(|m| input_wire(root, model.protocol(), &operation.id, m)),
        ),
        None => (None, None),
    };
    let fixed = match (prefix, name) {
        ("ec2", "DescribeRegions") => Some(regions as u64),
        ("sts", "GetCallerIdentity") => Some(1),
        _ => None,
    };
    let weight = if fixed.is_some() {
        0
    } else if HEAVY.contains(&(prefix, name)) {
        10
    } else {
        1
    };
    Ok(Op {
        service,
        name: name.to_owned(),
        table: meta.table,
        global: is_global(prefix, name),
        paginated: paginated.is_some(),
        max_page: largest_page(prefix, name, meta.max_page_size),
        default_page: if prefix == "ec2" { 1000 } else { 100 },
        items_path: ITEMS_PATHS
            .iter()
            .find(|(p, o, _)| *p == prefix && *o == name)
            .map(|(_, _, path)| *path),
        token,
        page_size,
        fixed,
        weight,
        items: vec![0; regions],
        global_items: 0,
        shard: meta.shard,
    })
}

/// Wire location of an input member, read from the raw model.
fn input_wire(root: &Value, protocol: Protocol, op_id: &str, member: &str) -> Option<Wire> {
    let input = root.pointer(&format!("/shapes/{}/input/target", json_pointer(op_id)))?;
    let input = input.as_str()?;
    let m = root
        .get("shapes")?
        .get(input)?
        .get("members")?
        .get(member)?;
    let query = m
        .pointer("/traits/smithy.api#httpQuery")
        .and_then(Value::as_str);
    let json_name = m
        .pointer("/traits/smithy.api#jsonName")
        .and_then(Value::as_str)
        .unwrap_or(member);
    match protocol {
        Protocol::RestJson1 => Some(match query {
            Some(q) => Wire::Query(q.to_owned()),
            None => Wire::Json(json_name.to_owned()),
        }),
        Protocol::RestXml => query.map(|q| Wire::Query(q.to_owned())),
        Protocol::AwsJson10 | Protocol::AwsJson11 => Some(Wire::Json(json_name.to_owned())),
        Protocol::AwsQuery | Protocol::Ec2Query => Some(Wire::Form(member.to_owned())),
    }
}

/// Shape ids are `namespace#Name`; the `#` must be escaped in a JSON pointer segment.
fn json_pointer(id: &str) -> String {
    id.replace('~', "~0").replace('/', "~1")
}

/// The newest version's first JSON file in `<models>/<dir>/service/<version>/`, as
/// `synth::Model::load_service` picks it.
fn model_path(models: &Path, dir: &str) -> Result<PathBuf, String> {
    let service = models.join(dir).join("service");
    let mut versions = sorted_entries(&service)?;
    let version = versions
        .drain(..)
        .rev()
        .find(|p| p.is_dir())
        .ok_or_else(|| format!("no service versions in {}", service.display()))?;
    sorted_entries(&version)?
        .into_iter()
        .find(|p| p.extension().is_some_and(|e| e == "json"))
        .ok_or_else(|| format!("no JSON model in {}", version.display()))
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let read = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distribute_sums_exactly_and_follows_weights() {
        for total in [0u64, 1, 7, 10_000] {
            let shares = distribute(total, &[10, 1, 1, 3]);
            assert_eq!(shares.iter().sum::<u64>(), total);
        }
        assert_eq!(distribute(10, &[1, 1]), vec![5, 5]);
        assert_eq!(distribute(3, &[1, 1, 1]), vec![1, 1, 1]);
        assert_eq!(distribute(4, &[1, 1, 1]), vec![2, 1, 1]);
        assert_eq!(distribute(5, &[0, 0]), vec![0, 0]);
    }

    #[test]
    fn region_weights_are_fixed_and_positive() {
        let w: Vec<u64> = (0..REGIONS.len()).map(region_weight).collect();
        assert!(w.iter().all(|x| (1..=3).contains(x)));
        assert_eq!(w[0], 1);
        assert_eq!(w[2], 3);
    }

    #[test]
    fn global_operations_are_the_known_set() {
        assert!(is_global("iam", "ListRoles"));
        assert!(is_global("route53", "ListHostedZones"));
        assert!(is_global("s3", "ListBuckets"));
        assert!(!is_global("s3", "ListObjects"));
        assert!(!is_global("ec2", "DescribeInstances"));
    }

    #[test]
    fn heavy_list_names_registry_operations() {
        for (prefix, op) in HEAVY {
            assert!(
                fastpath::ops::ALL
                    .iter()
                    .any(|e| e.meta.service_endpoint_prefix == *prefix && e.meta.operation == *op),
                "{prefix}:{op} is not in the registry"
            );
        }
    }
}
