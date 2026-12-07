#![forbid(unsafe_code)]
use std::{
    env, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::Instant,
};

const REPO: &str = "lprior-repo/aws-inventory-v2";
const BASE: &str = "refs/remotes/origin/main";
const HELP: &str = "inventory-pr [--package NAME] [--test] [--open]\n\
    Run from your AWS Inventory v2 checkout, on a clean feature branch.\n\
    Default: git diff check and locked cargo check for inventory-core.\n\
    --package NAME  Select the changed Cargo package instead of inventory-core.\n\
    --test          Also run that package's locked tests in the test profile.\n\
    --open          After checks, push the tested commit and open a draft GitHub PR.\n\
    Without --open: no push, no PR. Nothing here does a release build or merges.";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Options {
    package: String,
    test: bool,
    open: bool,
}

fn options(args: &[String]) -> Result<Options> {
    if args.len() > 4 {
        return Err("Too many arguments; see --help.".into());
    }
    let mut opts = Options {
        package: "inventory-core".into(),
        test: false,
        open: false,
    };
    let mut package_set = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--open" if !opts.open => opts.open = true,
            "--test" if !opts.test => opts.test = true,
            "--package" if !package_set => {
                let value = iter.next().ok_or("--package requires a name")?;
                if value.is_empty()
                    || value.len() > 100
                    || value.starts_with('-')
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err("Use a plain Cargo package name.".into());
                }
                opts.package.clone_from(value);
                package_set = true;
            }
            _ => return Err(format!("Unknown or repeated argument: {arg}").into()),
        }
    }
    Ok(opts)
}

fn output(cwd: &Path, program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).current_dir(cwd).output()?;
    if !out.status.success() {
        let reason = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "{program} {} failed ({}): {}",
            args.join(" "),
            out.status,
            reason.trim()
        )
        .into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn run(cwd: &Path, program: &str, args: &[&str]) -> Result<()> {
    let timer = Instant::now();
    println!("> {program} {}", args.join(" "));
    let status = Command::new(program).args(args).current_dir(cwd).status()?;
    if !status.success() {
        return Err(format!("{program} {} failed ({status}); stopping.", args.join(" ")).into());
    }
    println!("  {:.1}s", timer.elapsed().as_secs_f64());
    Ok(())
}

fn expected_remote(url: &str) -> bool {
    [
        "https://github.com/lprior-repo/aws-inventory-v2",
        "git@github.com:lprior-repo/aws-inventory-v2",
        "ssh://git@github.com/lprior-repo/aws-inventory-v2",
    ]
    .iter()
    .any(|expected| url == *expected || url.strip_suffix(".git") == Some(*expected))
}

fn require_clean(root: &Path) -> Result<()> {
    if !output(
        root,
        "git",
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ],
    )?
    .is_empty()
    {
        return Err("Commit your intended changes and move any untracked files out of the checkout before running this helper.".into());
    }
    Ok(())
}

fn branch_head(root: &Path) -> Result<(String, String)> {
    let branch = output(root, "git", &["branch", "--show-current"])?;
    if branch.is_empty() || branch == "main" || branch.starts_with('-') {
        return Err("Check out a feature branch, not main or a detached HEAD.".into());
    }
    Ok((
        branch,
        output(root, "git", &["rev-parse", "--verify", "HEAD"])?,
    ))
}

fn publish(root: &Path, branch: &str, head: &str) -> Result<()> {
    run(root, "gh", &["auth", "status", "--hostname", "github.com"])?;
    let push_url = output(
        root,
        "git",
        &["remote", "get-url", "--push", "--all", "origin"],
    )?;
    if !expected_remote(&push_url) {
        return Err("The push remote must point only to AWS Inventory v2 on GitHub.".into());
    }
    let refspec = format!("{head}:refs/heads/{branch}");
    run(root, "git", &["push", "origin", &refspec])?;
    let query_head = format!("head=lprior-repo:{branch}");
    let existing = output(
        root,
        "gh",
        &[
            "api",
            "--hostname",
            "github.com",
            "--method",
            "GET",
            "repos/lprior-repo/aws-inventory-v2/pulls",
            "-f",
            &query_head,
            "-f",
            "base=main",
            "-f",
            "state=open",
            "--jq",
            ".[0].html_url // empty",
        ],
    )?;
    if !existing.is_empty() {
        println!("Updated existing PR: {existing}");
        return Ok(());
    }
    run(
        root,
        "gh",
        &[
            "pr", "create", "--repo", REPO, "--base", "main", "--head", branch, "--fill", "--draft",
        ],
    )
}

fn execute(opts: Options) -> Result<()> {
    let cwd = env::current_dir()?;
    let root = PathBuf::from(output(&cwd, "git", &["rev-parse", "--show-toplevel"])?);
    let fetch_url = output(&root, "git", &["remote", "get-url", "origin"])?;
    if !expected_remote(&fetch_url) {
        return Err("Run this helper from lprior-repo/aws-inventory-v2 with the GitHub repository as origin.".into());
    }
    require_clean(&root)?;
    let (branch, head) = branch_head(&root)?;
    run(
        &root,
        "git",
        &[
            "fetch",
            "--no-tags",
            "origin",
            "refs/heads/main:refs/remotes/origin/main",
        ],
    )?;
    let base = output(&root, "git", &["rev-parse", "--verify", BASE])?;
    let merge_base = output(&root, "git", &["merge-base", &base, &head])?;
    if merge_base != base || base == head {
        return Err("The branch needs commits on top of current origin/main. Update it yourself, then rerun.".into());
    }
    let range = format!("{base}...{head}");
    run(&root, "git", &["diff", "--check", &range])?;
    run(&root, "cargo", &["check", "--locked", "-p", &opts.package])?;
    if opts.test {
        run(&root, "cargo", &["test", "--locked", "-p", &opts.package])?;
    }
    require_clean(&root)?;
    if branch_head(&root)? != (branch.clone(), head.clone()) {
        return Err("The checked-out branch or commit changed during preflight; rerun it.".into());
    }
    println!(
        "Preflight passed for {head} (package: {}). Native release checks were not run.",
        opts.package
    );
    if opts.open {
        publish(&root, &branch, &head)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let result = (|| -> Result<()> {
        let args = env::args_os()
            .skip(1)
            .take(5)
            .map(|arg| {
                arg.into_string().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, "Arguments must be UTF-8.")
                })
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if matches!(args.as_slice(), [arg] if arg == "--help" || arg == "-h") {
            println!("{HELP}");
            return Ok(());
        }
        execute(options(&args)?)
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("inventory-pr: {error}");
            ExitCode::FAILURE
        }
    }
}
