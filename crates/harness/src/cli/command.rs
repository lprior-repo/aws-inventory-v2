use std::path::PathBuf;

pub(super) const USAGE: &str = "usage:\n  inventory-harness install <destination> [--root <dir>]\n  \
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
inventory-harness head-to-head --work <dir> --ours <binary> --tool <name>=<definition.toml> ... [--runs 3] [--catalog <file>] [--seeds <dir>] [--service <name>]...\n  \
inventory-harness e2e run --work <empty-dir> [--postgres-url <admin-url>] [--seeds <dir>] [--service <service[:Operation]>]... [--collector <binary>] [--keep]\n  \
inventory-harness postgres up [--runtime docker|podman] | down [--volumes] | url | prune | fixture -- COMMAND [ARG ...]";

pub(super) enum Command {
    #[cfg(unix)]
    HeadToHead(inventory_harness::head_to_head::Args),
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
    SeedS3 {
        bucket: String,
    },
    SeedCloudControl {
        prefix: String,
        count: usize,
    },
}

#[cfg(all(test, unix))]
mod tests {
    use super::USAGE;
    use inventory_harness::head_to_head::FLAGS;

    #[test]
    fn head_to_head_usage_documents_every_flag_accepted_by_the_parser() {
        let line = USAGE
            .lines()
            .find(|line| line.contains("inventory-harness head-to-head"))
            .unwrap_or("");
        for flag in FLAGS {
            assert!(
                line.contains(flag),
                "head-to-head usage must document {flag}"
            );
        }
        for flag in documented_flags(line) {
            assert!(
                FLAGS.contains(&flag.as_str()),
                "head-to-head usage documents unknown flag {flag}"
            );
        }
    }

    fn documented_flags(line: &str) -> Vec<String> {
        let bytes = line.as_bytes();
        let mut flags = Vec::new();
        let mut index = 0_usize;
        while index < bytes.len() {
            let dash = bytes.get(index) == Some(&b'-')
                && bytes.get(index.saturating_add(1)) == Some(&b'-');
            if !dash {
                index = index.saturating_add(1);
                continue;
            }
            let mut end = index.saturating_add(2);
            while end < bytes.len()
                && bytes
                    .get(end)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric())
            {
                end = end.saturating_add(1);
            }
            if end > index.saturating_add(2) {
                if let Some(raw) = bytes.get(index..end) {
                    if let Ok(flag) = std::str::from_utf8(raw) {
                        flags.push(flag.to_owned());
                    }
                }
            }
            index = end;
        }
        flags
    }
}
