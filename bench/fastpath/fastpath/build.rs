//! Generate decoders from the pinned Smithy models at build time.
//!
//! Models default to the repository's `.local/aws-models` submodule; set
//! `FASTPATH_MODELS` to another checkout of aws/api-models-aws `models/`.
//! Each service's model is the newest `service/<date>/` version directory.

use fastpath_codegen::{
    FixedValue, OpSpec, ShardSpec, entry_path, generate, generate_with_warnings,
};
use std::path::{Path, PathBuf};

struct Service {
    /// Directory under `models/`.
    dir: &'static str,
    /// Rust module name.
    module: &'static str,
    ops: &'static [OpSpec],
}

const fn op(name: &'static str) -> OpSpec {
    OpSpec {
        name,
        items: None,
        fixed: &[],
        page_size: None,
        omit: &[],
        shard: None,
    }
}

const fn op_items(name: &'static str, items: &'static str) -> OpSpec {
    OpSpec {
        name,
        items: Some(items),
        fixed: &[],
        page_size: None,
        omit: &[],
        shard: None,
    }
}

/// An operation whose page-size member is sent as `size`, the operation's documented maximum.
/// The model's range can be wider (a shape shared with other operations) and is then not used.
const fn sized(name: &'static str, member: &'static str, size: i64) -> OpSpec {
    OpSpec {
        name,
        items: None,
        fixed: &[],
        page_size: Some((member, size)),
        omit: &[],
        shard: None,
    }
}

/// An operation whose pagination chain is split into shards by the first hex digits of its
/// resource IDs: `filter` is the EC2 filter name, `prefix` the ID prefix without the dash.
const fn sharded(
    name: &'static str,
    filter: &'static str,
    prefix: &'static str,
    member: &'static str,
    size: i64,
) -> OpSpec {
    OpSpec {
        name,
        items: None,
        fixed: &[],
        page_size: Some((member, size)),
        omit: &[],
        shard: Some(ShardSpec::Filter {
            name: filter,
            prefix,
        }),
    }
}

/// An operation whose chain is split by a name prefix or a `BeginsWith` filter (awsJson).
const fn named(name: &'static str, items: Option<&'static str>, shard: ShardSpec) -> OpSpec {
    OpSpec {
        name,
        items,
        fixed: &[],
        page_size: None,
        omit: &[],
        shard: Some(shard),
    }
}

/// The A1 operation set. Skipped for A1 (restJson1 GET or restXml, or no
/// model support yet): S3 ListBuckets, Route 53 ListHostedZones, CloudFront
/// ListDistributions, Lambda ListFunctions, EKS ListClusters, EFS
/// DescribeFileSystems, API Gateway GetRestApis.
const SERVICES: &[Service] = &[
    Service {
        dir: "ec2",
        module: "ec2",
        ops: &[
            op_items("DescribeRegions", "Regions"),
            sharded(
                "DescribeInstances",
                "reservation-id",
                "r",
                "MaxResults",
                1000,
            ),
            sized("DescribeVpcs", "MaxResults", 1000),
            sharded("DescribeSubnets", "subnet-id", "subnet", "MaxResults", 1000),
            sharded(
                "DescribeSecurityGroups",
                "group-id",
                "sg",
                "MaxResults",
                1000,
            ),
            sharded("DescribeVolumes", "volume-id", "vol", "MaxResults", 500),
            sharded(
                "DescribeNetworkInterfaces",
                "network-interface-id",
                "eni",
                "MaxResults",
                1000,
            ),
            sharded(
                "DescribeRouteTables",
                "route-table-id",
                "rtb",
                "MaxResults",
                100,
            ),
            sized("DescribeInternetGateways", "MaxResults", 1000),
            sized("DescribeNatGateways", "MaxResults", 1000),
            OpSpec {
                name: "DescribeSnapshots",
                items: None,
                fixed: &[("OwnerIds", FixedValue::List(&["self"]))],
                page_size: Some(("MaxResults", 1000)),
                omit: &[],
                shard: Some(ShardSpec::Filter {
                    name: "snapshot-id",
                    prefix: "snap",
                }),
            },
            OpSpec {
                name: "DescribeImages",
                items: None,
                fixed: &[("Owners", FixedValue::List(&["self"]))],
                page_size: Some(("MaxResults", 1000)),
                omit: &[],
                shard: Some(ShardSpec::Filter {
                    name: "image-id",
                    prefix: "ami",
                }),
            },
            op_items("DescribeKeyPairs", "KeyPairs"),
            sized("DescribeLaunchTemplates", "MaxResults", 200),
            op_items("DescribeAddresses", "Addresses"),
        ],
    },
    Service {
        dir: "iam",
        module: "iam",
        ops: &[
            op("ListRoles"),
            op("ListUsers"),
            OpSpec {
                name: "ListPolicies",
                items: None,
                fixed: &[("Scope", FixedValue::Str("Local"))],
                page_size: None,
                omit: &[],
                shard: None,
            },
            op("ListGroups"),
            op("ListInstanceProfiles"),
        ],
    },
    Service {
        dir: "sts",
        module: "sts",
        ops: &[op_items("GetCallerIdentity", "")],
    },
    Service {
        dir: "dynamodb",
        module: "dynamodb",
        ops: &[op("ListTables")],
    },
    Service {
        dir: "sqs",
        module: "sqs",
        // Without MaxResults, SQS returns no NextToken and at most 1000 queues.
        ops: &[sized("ListQueues", "MaxResults", 1000)],
    },
    Service {
        dir: "sns",
        module: "sns",
        ops: &[op("ListTopics"), op("ListSubscriptions")],
    },
    Service {
        dir: "kms",
        module: "kms",
        // KMS documents Limit as 1-1000 for ListKeys and 1-100 for ListAliases. The model's
        // LimitType is 1-1000 for both, so ListAliases sets its own maximum.
        ops: &[
            sized("ListKeys", "Limit", 1000),
            sized("ListAliases", "Limit", 100),
        ],
    },
    Service {
        dir: "ecs",
        module: "ecs",
        ops: &[op("ListClusters")],
    },
    Service {
        dir: "cloudwatch-logs",
        module: "cloudwatch_logs",
        ops: &[named(
            "DescribeLogGroups",
            None,
            ShardSpec::Prefix {
                member: "logGroupNamePrefix",
                column: "log_group_name",
                chars: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-/.#",
            },
        )],
    },
    Service {
        dir: "cloudformation",
        module: "cloudformation",
        ops: &[op("DescribeStacks")],
    },
    Service {
        dir: "rds",
        module: "rds",
        ops: &[
            sized("DescribeDBInstances", "MaxRecords", 100),
            sized("DescribeDBClusters", "MaxRecords", 100),
        ],
    },
    Service {
        dir: "elastic-load-balancing-v2",
        module: "elastic_load_balancing_v2",
        ops: &[
            sized("DescribeLoadBalancers", "PageSize", 400),
            sized("DescribeTargetGroups", "PageSize", 400),
        ],
    },
    Service {
        dir: "secrets-manager",
        module: "secrets_manager",
        ops: &[op_items("ListSecrets", "SecretList")],
    },
    Service {
        dir: "ssm",
        module: "ssm",
        ops: &[named(
            "DescribeParameters",
            Some("Parameters"),
            ShardSpec::BeginsWith {
                column: "name",
                chars: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-/",
            },
        )],
    },
    Service {
        dir: "ecr",
        module: "ecr",
        ops: &[op("DescribeRepositories")],
    },
    Service {
        dir: "sfn",
        module: "sfn",
        ops: &[op("ListStateMachines")],
    },
    Service {
        dir: "kinesis",
        module: "kinesis",
        ops: &[op_items("ListStreams", "StreamSummaries")],
    },
    Service {
        dir: "elasticache",
        module: "elasticache",
        ops: &[sized("DescribeCacheClusters", "MaxRecords", 100)],
    },
    Service {
        dir: "resource-explorer-2",
        module: "resource_explorer_2",
        ops: &[op("ListViews"), op("ListResources")],
    },
    Service {
        dir: "s3",
        module: "s3",
        ops: &[op("ListBuckets")],
    },
    Service {
        dir: "route-53",
        module: "route_53",
        ops: &[op("ListHostedZones")],
    },
    Service {
        dir: "cloudfront",
        module: "cloudfront",
        ops: &[op("ListDistributions")],
    },
    Service {
        dir: "lambda",
        module: "lambda",
        // Environment variables are often secrets: never stored.
        ops: &[OpSpec {
            name: "ListFunctions",
            items: None,
            fixed: &[],
            page_size: None,
            omit: &["Environment"],
            shard: None,
        }],
    },
    Service {
        dir: "eks",
        module: "eks",
        ops: &[op("ListClusters")],
    },
    Service {
        dir: "efs",
        module: "efs",
        ops: &[op("DescribeFileSystems")],
    },
    Service {
        dir: "api-gateway",
        module: "api_gateway",
        // Documented: limit defaults to 25 and its maximum is 500.
        ops: &[sized("GetRestApis", "limit", 500)],
    },
];

/// Synthetic models (checked in under `testdata/`) for codegen features that
/// no A1 operation uses: nested pagination paths, root rows, scalar lists in
/// XML, query list inputs. Generated into their own modules, not in the registry.
const LOCAL: &[(&str, &str, &[OpSpec])] = &[
    (
        "testdata/synth_json.json",
        "synth_json",
        &[
            OpSpec {
                name: "ListThings",
                items: None,
                fixed: &[
                    ("Owners", FixedValue::List(&["self"])),
                    ("Scope", FixedValue::Str("Local")),
                ],
                page_size: None,
                omit: &[],
                shard: None,
            },
            op_items("ListNames", "Names"),
            op_items("GetOne", ""),
        ],
    ),
    (
        "testdata/synth_query.json",
        "synth_query",
        &[
            OpSpec {
                name: "ListThingsQ",
                items: None,
                fixed: &[("Owners", FixedValue::List(&["self"]))],
                page_size: None,
                omit: &[],
                shard: None,
            },
            op_items("ListNamesQ", "Names"),
            op_items("GetOneQ", ""),
        ],
    ),
    (
        "testdata/synth_rest.json",
        "synth_rest",
        &[op_items("GetThing", "")],
    ),
];

/// The service model of one directory: `<dir>/service/<version>/<dir>-<version>.json`.
/// The newest version directory (sorted by name) is used. Exactly one `<dir>-*.json` must
/// exist in it; zero or several is a build error, so the choice never depends on read order.
fn model_file(models: &Path, dir: &str) -> PathBuf {
    let service = models.join(dir).join("service");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&service)
        .unwrap_or_else(|e| panic!("read {}: {e}", service.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    let latest = versions
        .pop()
        .unwrap_or_else(|| panic!("{} has no version directory", service.display()));
    let prefix = format!("{dir}-");
    let mut found: Vec<PathBuf> = std::fs::read_dir(&latest)
        .unwrap_or_else(|e| panic!("read {}: {e}", latest.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json"))
        })
        .collect();
    found.sort();
    match found.len() {
        1 => found.remove(0),
        n => panic!(
            "{}: expected one {prefix}*.json model file, found {n}",
            latest.display()
        ),
    }
}

fn main() {
    let manifest =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let models = std::env::var_os("FASTPATH_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../../../.local/aws-models/models"));
    println!("cargo:rerun-if-env-changed=FASTPATH_MODELS");
    let mut code = String::new();
    let mut registry = Vec::new();
    for svc in SERVICES {
        let file = model_file(&models, svc.dir);
        println!("cargo:rerun-if-changed={}", file.display());
        let json = std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        let (generated, warnings) = generate_with_warnings(&json, svc.module, svc.ops)
            .unwrap_or_else(|e| panic!("{}: {e}", svc.dir));
        for w in warnings {
            println!("cargo:warning={}: {w}", svc.dir);
        }
        code.push_str(&generated);
        registry.extend(svc.ops.iter().map(|op| entry_path(svc.module, op.name)));
    }
    for (file, module, ops) in LOCAL {
        let path = manifest.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        let json = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        code.push_str(&generate(&json, module, ops).unwrap_or_else(|e| panic!("{file}: {e}")));
    }
    code.push_str(&format!("pub mod ops {{\n    /// Number of generated operations, equal to the length of `ALL`.\n    pub const COUNT: usize = {};\n", registry.len()));
    code.push_str("    /// Every generated operation, for drivers that do not name the module.\n    pub static ALL: &[&crate::OpEntry] = &[\n");
    for entry in &registry {
        code.push_str(&format!(
            "        {},\n",
            entry.replacen("&", "&crate::", 1)
        ));
    }
    code.push_str("    ];\n}\n");
    let out =
        PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("generated.rs");
    std::fs::write(&out, code).unwrap_or_else(|e| panic!("write {}: {e}", out.display()));
}
