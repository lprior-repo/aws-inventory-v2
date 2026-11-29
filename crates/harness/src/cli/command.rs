use std::path::PathBuf;

pub(super) const USAGE: &str = "usage:\n  inventory-harness snapshot freeze --evidence <dir> --output <file> \
--binary <file> [--root <dir>]\n  inventory-harness install <destination> [--root <dir>]\n  \
inventory-harness install-graph <destination> [--jobs N]\n  \
inventory-harness catalog bootstrap [--root <dir>]\n  \
inventory-harness catalog universal --root <dir> [--check]\n  \
inventory-harness probe --catalog <file> --endpoint <https-loopback> \
--ca-bundle <file> --region <name> --report <file> [--child-samples <1..64>] [--service <name>]...\n  \
inventory-harness probe --catalog <file> --endpoint <https-loopback> \
--ca-bundle <file> --region <name> --report <file> --compare-pair <service/list/describe>... --compared-at <date>\n  \
inventory-harness seed validate --seeds <dir> --catalog <file> [--service <name>]...\n  \
inventory-harness seed draft --service <name> [--catalog <file>] [--output <file>]\n  \
inventory-harness seed run --seeds <dir> --catalog <file> --endpoint <https-loopback> \
--ca-bundle <file> --region <name> [--service <name>]... [--concurrency <1..64>] --oracle <file> --matrix <file>\n  \
inventory-harness seed s3 --bucket <name>\n  \
inventory-harness seed cloud-control --prefix <inventory-page-...> --count <n>\n  \
inventory-harness verify cloud-control --database <URL> --endpoint <https-loopback> \
--ca-bundle <file> --region <name> --report <file> [--account <id>] [--oracle <file>] [--root <dir>] \
[--universal <file>] [--differences <file>] [--seeds <dir>]\n  \
inventory-harness assert cloud-control --db <file> --scan-id <id> [--seed-results <file>] \
[--root <dir>]\n  \
inventory-harness assert-global --db <file> --scan-id <id> [--seed-results <file>] \
[--root <dir>]\n  \
inventory-harness assert-parents --db <file> --scan-id <id> [--seed-results <file>] \
[--root <dir>]\n  \
inventory-harness assert-regional --db <file> --scan-id <id> [--seed-results <file>] \
[--root <dir>] [--region <region>]\n  \
inventory-harness head-to-head --work <dir> --ours <binary> --tool <name>=<definition.toml> ... [--runs 3]\n  \
inventory-harness postgres up [--runtime docker|podman] | down [--volumes] | url | prune | fixture -- COMMAND [ARG ...]";

pub(super) enum Command {
    HeadToHead(inventory_harness::head_to_head::Args),
    Freeze {
        evidence: PathBuf,
        output: PathBuf,
        binary: PathBuf,
        root: PathBuf,
    },
    Install {
        destination: PathBuf,
        root: PathBuf,
    },
    CatalogBootstrap {
        root: PathBuf,
    },
    InstallGraph {
        destination: PathBuf,
        jobs: usize,
    },
    CatalogUniversal {
        root: PathBuf,
        check: bool,
    },
    AssertCloudControl {
        database: PathBuf,
        scan_id: String,
        seed_results: Option<PathBuf>,
        root: PathBuf,
    },
    AssertGlobal {
        database: PathBuf,
        scan_id: String,
        seed_results: Option<PathBuf>,
        root: PathBuf,
    },
    AssertParents {
        database: PathBuf,
        scan_id: String,
        seed_results: Option<PathBuf>,
        root: PathBuf,
    },
    AssertRegional {
        database: PathBuf,
        scan_id: String,
        seed_results: Option<PathBuf>,
        root: PathBuf,
        region: Option<String>,
    },
    SeedS3 {
        bucket: String,
    },
    SeedCloudControl {
        prefix: String,
        count: usize,
    },
    Mutate {
        emulator: PathBuf,
        binary: PathBuf,
        branch_probe: PathBuf,
        output: PathBuf,
        workspace: PathBuf,
        redis_server: Option<PathBuf>,
        falkor_module: Option<PathBuf>,
        command_deadline: i64,
        command: Vec<String>,
    },
    VerifyDelivery {
        binary: PathBuf,
        redis_cli: PathBuf,
        database: PathBuf,
        output: PathBuf,
    },
    CatalogOperations {
        root: PathBuf,
        emulator_summary: Option<PathBuf>,
        check_additions: bool,
        output: PathBuf,
    },
}
