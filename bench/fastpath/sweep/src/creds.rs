//! Credential loading, following the AWS SDK default chain: environment keys, web
//! identity from the environment, shared profiles (static keys, web identity,
//! assume-role, `credential_process`), container endpoints, then instance metadata.
//! Values are never printed; errors name only files, profiles, keys and STS error codes.
//! The sweep binds expiring credentials to its initial account lookup before refreshes
//! are allowed to publish new generations.

mod refresh;
mod remote;
#[cfg(test)]
mod role_tests;
mod sts;
#[cfg(test)]
mod testkit;

pub use refresh::{CredentialsHandle, Current};

/// Open the refreshing source with an identity binding shared by the sweep scheduler.
pub(crate) fn open_bound(
    profile: Option<&str>,
    provider_opts: Options,
    verifier_opts: Options,
    identity: Arc<std::sync::OnceLock<String>>,
) -> Result<CredentialsHandle> {
    let get: Arc<dyn Fn(&str) -> Option<String> + Send + Sync> = Arc::new(env_var);
    let paths = Paths::from_env(&env_var);
    let validator: refresh::AccountValidator = Arc::new(move |credentials| {
        sts::caller_identity(
            &verifier_opts,
            crate::endpoints::IDENTITY_REGION,
            credentials,
        )
    });
    refresh::open_with_identity_state(
        profile.map(str::to_owned),
        get,
        paths,
        provider_opts,
        identity,
        validator,
    )
}

use crate::{Error, Result};
use fastpath::sigv4::Credentials;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// Shared config files larger than this are refused.
const MAX_FILE: u64 = 1 << 20;
/// How long a `credential_process` may run before the sweep gives up on it.
const PROCESS_TIMEOUT: Duration = Duration::from_secs(30);
/// A `credential_process` answer larger than this is refused.
const MAX_PROCESS_OUTPUT: usize = 64 << 10;
/// How long to wait for the output after the child exits.
const READER_JOIN_TIMEOUT: Duration = Duration::from_secs(2);
/// Credentials that expire sooner than this are refused at load time.
const MIN_LIFETIME_SECS: i64 = 60;
/// Seconds before expiry at which credentials are renewed, by default.
pub const REFRESH_MARGIN_SECS: i64 = 300;
/// Deepest chain of profiles that `source_profile` may build, the first profile included.
const MAX_PROFILE_DEPTH: usize = 4;
/// Session length bounds for `duration_seconds`, as STS accepts them.
const MIN_SESSION_SECS: u32 = 900;
const MAX_SESSION_SECS: u32 = 43_200;

/// Where the credentials came from, for the report. Never contains a secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Environment,
    /// Web identity from `AWS_WEB_IDENTITY_TOKEN_FILE` and `AWS_ROLE_ARN`.
    WebIdentity,
    Profile(String),
    /// A role assumed for the named profile, through STS.
    AssumedRole(String),
    /// ECS or EKS Pod Identity container endpoint.
    Container,
    /// EC2 instance metadata (IMDSv2).
    InstanceMetadata,
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Environment => write!(f, "environment"),
            Source::WebIdentity => write!(f, "web identity from the environment"),
            Source::Profile(p) => write!(f, "profile {p}"),
            Source::AssumedRole(p) => write!(f, "role assumed for profile {p}"),
            Source::Container => write!(f, "container credentials"),
            Source::InstanceMetadata => write!(f, "instance metadata"),
        }
    }
}

pub struct Loaded {
    pub credentials: Credentials,
    pub source: Source,
    /// Unix time the credentials expire, when the source says so.
    pub expires_at: Option<i64>,
}

/// Settings for the STS calls of the chain and for the background refresher.
#[derive(Clone)]
pub struct Options {
    /// Test hook: an `http://` or `https://` URL that receives every STS call in place
    /// of `sts.{region}.amazonaws.com`. [`load`] and [`open`] never set it.
    pub sts_endpoint: Option<String>,
    /// Optional network dial authority. The request keeps the AWS STS Host, TLS name
    /// and SigV4 signature, matching the sweep's endpoint override behavior.
    pub sts_connect_authority: Option<String>,
    /// TLS setting for the optional dial override.
    pub sts_override_tls: Option<bool>,
    /// TLS configuration for STS. `None` uses the system roots.
    pub tls: Option<Arc<rustls::ClientConfig>>,
    /// Seconds before expiry at which credentials are renewed.
    pub refresh_margin_secs: i64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            sts_endpoint: None,
            sts_connect_authority: None,
            sts_override_tls: None,
            tls: None,
            refresh_margin_secs: REFRESH_MARGIN_SECS,
        }
    }
}

/// Shared credential and config file locations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    pub credentials: Option<PathBuf>,
    pub config: Option<PathBuf>,
}

impl Paths {
    /// `AWS_SHARED_CREDENTIALS_FILE` and `AWS_CONFIG_FILE`, else `~/.aws/{credentials,config}`.
    pub fn from_env(get: &impl Fn(&str) -> Option<String>) -> Self {
        let home = get("HOME").map(|h| Path::new(&h).join(".aws"));
        let pick = |var: &str, file: &str| {
            get(var)
                .map(PathBuf::from)
                .or_else(|| home.as_ref().map(|h| h.join(file)))
        };
        Self {
            credentials: pick("AWS_SHARED_CREDENTIALS_FILE", "credentials"),
            config: pick("AWS_CONFIG_FILE", "config"),
        }
    }
}

/// The process environment, with empty values treated as unset.
fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Load credentials from the process environment and the shared files, once.
pub fn load(profile: Option<&str>) -> Result<Loaded> {
    let paths = Paths::from_env(&env_var);
    load_with(profile, &env_var, &paths, &run_process)
}

/// Same as [`load`] with the environment, files and process runner injected.
pub fn load_with(
    profile: Option<&str>,
    get: &impl Fn(&str) -> Option<String>,
    paths: &Paths,
    run: &impl Fn(&[String]) -> Result<String>,
) -> Result<Loaded> {
    load_with_options(profile, get, paths, run, &Options::default())
}

/// The whole chain with every input injected. [`open`] and the refresher call this too.
fn load_with_options(
    profile: Option<&str>,
    get: &dyn Fn(&str) -> Option<String>,
    paths: &Paths,
    run: &dyn Fn(&[String]) -> Result<String>,
    opts: &Options,
) -> Result<Loaded> {
    let ctx = Ctx {
        get,
        paths,
        run,
        opts,
    };
    let loaded = load_unchecked(profile, &ctx)?;
    check_lifetime(&loaded)?;
    Ok(loaded)
}

fn check_lifetime(loaded: &Loaded) -> Result<()> {
    if let Some(expires) = loaded.expires_at {
        let left = expires - now_unix();
        if left < MIN_LIFETIME_SECS {
            return Err(Error::Credentials(format!(
                "credentials from {} expire in {left} seconds; need at least {MIN_LIFETIME_SECS}",
                loaded.source
            )));
        }
    }
    Ok(())
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// What one walk of the chain reads: environment, shared files, process runner, options.
struct Ctx<'a> {
    get: &'a dyn Fn(&str) -> Option<String>,
    paths: &'a Paths,
    run: &'a dyn Fn(&[String]) -> Result<String>,
    opts: &'a Options,
}

fn load_unchecked(profile: Option<&str>, ctx: &Ctx) -> Result<Loaded> {
    if let Some(name) = profile {
        return from_profile(name, ctx, &mut Vec::new());
    }
    if let Some(keys) = env_keys(ctx.get)? {
        return Ok(Loaded {
            credentials: keys,
            source: Source::Environment,
            expires_at: None,
        });
    }
    // As in the AWS SDK default chain: web identity from the environment, then a profile
    // named by AWS_PROFILE (or a `default` profile that exists), then the container
    // endpoint and instance metadata, in that order.
    if let Some(loaded) = env_web_identity(ctx)? {
        return Ok(loaded);
    }
    let (name, named) = match (ctx.get)("AWS_PROFILE") {
        Some(name) => (name, true),
        None => ("default".to_owned(), false),
    };
    if named || profile_defined(&name, ctx)? {
        return from_profile(&name, ctx, &mut Vec::new());
    }
    if let Some(loaded) = remote::container_credentials(ctx.get)? {
        return Ok(loaded);
    }
    if let Some(loaded) = remote::instance_credentials(ctx.get)? {
        return Ok(loaded);
    }
    Err(Error::Credentials(
        "no credentials found: set AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY, pass --profile, \
         define a profile in ~/.aws/config, or run where a container or instance role provides them"
            .into(),
    ))
}

/// Web identity from `AWS_WEB_IDENTITY_TOKEN_FILE` and `AWS_ROLE_ARN` (as the SDK reads
/// them, both required). The token file is read on every call, since EKS rotates it.
fn env_web_identity(ctx: &Ctx) -> Result<Option<Loaded>> {
    let token_file = (ctx.get)("AWS_WEB_IDENTITY_TOKEN_FILE");
    let role_arn = (ctx.get)("AWS_ROLE_ARN");
    let incomplete = token_file.is_some() != role_arn.is_some();
    let (Some(token_file), Some(role_arn)) = (token_file, role_arn) else {
        if incomplete {
            return Err(Error::Credentials(
                "incomplete web identity configuration: web identity requires both AWS_WEB_IDENTITY_TOKEN_FILE and AWS_ROLE_ARN"
                    .into(),
            ));
        }
        return Ok(None);
    };
    let profile = (ctx.get)("AWS_PROFILE").unwrap_or_else(|| "default".to_owned());
    let files = Files::read(ctx.paths)?;
    let region = region_for(ctx, &files, &profile)?;
    let session = session_name((ctx.get)("AWS_ROLE_SESSION_NAME").as_deref());
    let token = sts::read_token_file(Path::new(&token_file))?;
    let issued =
        sts::assume_role_with_web_identity(ctx.opts, &region, &role_arn, &session, &token)?;
    Ok(Some(issued.into_loaded(Source::WebIdentity)))
}

/// Whether the shared files give the implicit default profile something to sign with:
/// keys, `credential_process`, or the role and SSO settings. A section that only sets
/// `region` does not count, so the chain goes on to the container and instance sources.
fn profile_defined(name: &str, ctx: &Ctx) -> Result<bool> {
    const CREDENTIAL_KEYS: &[&str] = &[
        "aws_access_key_id",
        "credential_process",
        "web_identity_token_file",
        "role_arn",
        "source_profile",
        "credential_source",
        "sso_session",
        "sso_start_url",
        "sso_account_id",
        "sso_role_name",
    ];
    let files = Files::read(ctx.paths)?;
    Ok(CREDENTIAL_KEYS
        .iter()
        .any(|key| files.value(name, key).is_some()))
}

fn env_keys(get: &dyn Fn(&str) -> Option<String>) -> Result<Option<Credentials>> {
    let access = get("AWS_ACCESS_KEY_ID");
    let secret = get("AWS_SECRET_ACCESS_KEY");
    match (access, secret) {
        (None, None) => Ok(None),
        (Some(access_key_id), Some(secret_access_key)) => Ok(Some(Credentials {
            access_key_id,
            secret_access_key,
            session_token: get("AWS_SESSION_TOKEN"),
        })),
        (Some(_), None) => Err(Error::Credentials(
            "AWS_ACCESS_KEY_ID is set but AWS_SECRET_ACCESS_KEY is not".into(),
        )),
        (None, Some(_)) => Err(Error::Credentials(
            "AWS_SECRET_ACCESS_KEY is set but AWS_ACCESS_KEY_ID is not".into(),
        )),
    }
}

/// The two shared files, read once per step of the profile walk.
struct Files {
    credentials: Ini,
    config: Ini,
}

impl Files {
    fn read(paths: &Paths) -> Result<Self> {
        Ok(Self {
            credentials: read_ini(paths.credentials.as_deref())?,
            config: read_ini(paths.config.as_deref())?,
        })
    }

    /// A profile key. The credentials file wins over the config file for the same profile.
    fn value(&self, profile: &str, key: &str) -> Option<&str> {
        self.credentials
            .get(profile, key)
            .or_else(|| self.config.get(&section_name(profile), key))
    }
}

/// The config-file section of a profile: `default`, or `profile NAME` for the others.
fn section_name(profile: &str) -> String {
    if profile == "default" {
        "default".to_owned()
    } else {
        format!("profile {profile}")
    }
}

fn from_profile(name: &str, ctx: &Ctx, chain: &mut Vec<String>) -> Result<Loaded> {
    if let Some(start) = chain.iter().position(|p| p == name) {
        let mut cycle = chain[start..].to_vec();
        cycle.push(name.to_owned());
        return Err(Error::Credentials(format!(
            "source_profile cycle: {}",
            cycle.join(" -> ")
        )));
    }
    if chain.len() == MAX_PROFILE_DEPTH {
        return Err(Error::Credentials(format!(
            "source_profile chain reaches profile {name} more than {MAX_PROFILE_DEPTH} profiles deep"
        )));
    }
    chain.push(name.to_owned());
    let out = profile_credentials(name, ctx, chain);
    chain.pop();
    out
}

fn profile_credentials(name: &str, ctx: &Ctx, chain: &mut Vec<String>) -> Result<Loaded> {
    let files = Files::read(ctx.paths)?;
    let source = Source::Profile(name.to_owned());
    if let (Some(access), Some(secret)) = (
        files.value(name, "aws_access_key_id"),
        files.value(name, "aws_secret_access_key"),
    ) {
        return Ok(Loaded {
            credentials: Credentials {
                access_key_id: access.to_owned(),
                secret_access_key: secret.to_owned(),
                session_token: files.value(name, "aws_session_token").map(str::to_owned),
            },
            source,
            expires_at: None,
        });
    }
    if let Some(token_file) = files.value(name, "web_identity_token_file") {
        let role_arn = files.value(name, "role_arn").ok_or_else(|| {
            Error::Credentials(format!(
                "profile {name} has web_identity_token_file but no role_arn"
            ))
        })?;
        let region = region_for(ctx, &files, name)?;
        let session = session_name(files.value(name, "role_session_name"));
        let token = sts::read_token_file(Path::new(token_file))?;
        let issued =
            sts::assume_role_with_web_identity(ctx.opts, &region, role_arn, &session, &token)?;
        return Ok(issued.into_loaded(Source::AssumedRole(name.to_owned())));
    }
    if let Some(role_arn) = files.value(name, "role_arn") {
        return assume_profile_role(name, role_arn, ctx, &files, chain);
    }
    if let Some(command) = files.value(name, "credential_process") {
        let argv = split_command(command)?;
        let output = (ctx.run)(&argv).map_err(|e| {
            Error::Credentials(format!("credential_process of profile {name} failed: {e}"))
        })?;
        let (credentials, expires_at) = parse_process_output(&output, name)?;
        return Ok(Loaded {
            credentials,
            source,
            expires_at,
        });
    }
    if ["sso_session", "sso_start_url"]
        .iter()
        .any(|k| files.value(name, k).is_some())
    {
        return Err(Error::Credentials(format!(
            "profile {name} uses SSO, which fastsweep does not run; \
             add credential_process = aws configure export-credentials --profile {name} --format process"
        )));
    }
    Err(Error::Credentials(format!(
        "profile {name} has no aws_access_key_id/aws_secret_access_key or credential_process"
    )))
}

/// `role_arn` in a profile: the source credentials come from `source_profile` (walked
/// recursively) or `credential_source`, and STS AssumeRole is signed with them.
fn assume_profile_role(
    name: &str,
    role_arn: &str,
    ctx: &Ctx,
    files: &Files,
    chain: &mut Vec<String>,
) -> Result<Loaded> {
    if files.value(name, "mfa_serial").is_some() {
        return Err(Error::Credentials(format!(
            "profile {name} needs an MFA code (mfa_serial), which an unattended sweep cannot enter"
        )));
    }
    let base = role_source(name, files, ctx, chain)?;
    let region = region_for(ctx, files, name)?;
    let session = session_name(files.value(name, "role_session_name"));
    let duration = duration_for(name, files)?;
    let issued = sts::assume_role(
        ctx.opts,
        &region,
        &base.credentials,
        role_arn,
        &session,
        files.value(name, "external_id"),
        duration,
    )?;
    Ok(issued.into_loaded(Source::AssumedRole(name.to_owned())))
}

fn role_source(name: &str, files: &Files, ctx: &Ctx, chain: &mut Vec<String>) -> Result<Loaded> {
    match (
        files.value(name, "source_profile"),
        files.value(name, "credential_source"),
    ) {
        (Some(_), Some(_)) => Err(Error::Credentials(format!(
            "profile {name} sets both source_profile and credential_source"
        ))),
        (Some(source), None) => from_profile(source, ctx, chain),
        (None, Some(kind)) => credential_source(name, kind, ctx),
        (None, None) => Err(Error::Credentials(format!(
            "profile {name} has role_arn but neither source_profile nor credential_source"
        ))),
    }
}

/// The three `credential_source` values the SDK defines.
fn credential_source(name: &str, kind: &str, ctx: &Ctx) -> Result<Loaded> {
    let found = match kind {
        "Environment" => env_keys(ctx.get)?.map(|credentials| Loaded {
            credentials,
            source: Source::Environment,
            expires_at: None,
        }),
        "Ec2InstanceMetadata" => remote::instance_credentials(ctx.get)?,
        "EcsContainer" => remote::container_credentials(ctx.get)?,
        other => {
            return Err(Error::Credentials(format!(
                "profile {name} has an unsupported credential_source {other}"
            )));
        }
    };
    found.ok_or_else(|| {
        Error::Credentials(format!(
            "profile {name}: credential_source {kind} provided no credentials"
        ))
    })
}

/// Region for STS: `AWS_REGION`, then `AWS_DEFAULT_REGION`, then the profile's `region`,
/// else us-east-1. Only the aws partition is supported.
fn region_for(ctx: &Ctx, files: &Files, profile: &str) -> Result<String> {
    let region = (ctx.get)("AWS_REGION")
        .or_else(|| (ctx.get)("AWS_DEFAULT_REGION"))
        .or_else(|| files.value(profile, "region").map(str::to_owned))
        .unwrap_or_else(|| "us-east-1".to_owned());
    if !crate::endpoints::valid_region(&region) {
        return Err(Error::Credentials(
            "the region for STS is not a valid AWS region name (AWS_REGION, AWS_DEFAULT_REGION or the profile region)"
                .into(),
        ));
    }
    crate::endpoints::check_partition(&region)?;
    Ok(region)
}

/// The role session name: the configured one, else `fastsweep-<unix time>`.
fn session_name(configured: Option<&str>) -> String {
    match configured {
        Some(name) => name.to_owned(),
        None => format!("fastsweep-{}", now_unix()),
    }
}

fn duration_for(name: &str, files: &Files) -> Result<Option<u32>> {
    let Some(text) = files.value(name, "duration_seconds") else {
        return Ok(None);
    };
    let secs: u32 = text.parse().map_err(|_| {
        Error::Credentials(format!(
            "profile {name} has a duration_seconds that is not a number"
        ))
    })?;
    if !(MIN_SESSION_SECS..=MAX_SESSION_SECS).contains(&secs) {
        return Err(Error::Credentials(format!(
            "profile {name} duration_seconds must be between {MIN_SESSION_SECS} and {MAX_SESSION_SECS}"
        )));
    }
    Ok(Some(secs))
}

/// Parsed INI file: sections in file order, keys compared exactly.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Ini {
    sections: HashMap<String, HashMap<String, String>>,
}

impl Ini {
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections.get(section)?.get(key).map(String::as_str)
    }

    pub fn has_section(&self, section: &str) -> bool {
        self.sections.contains_key(section)
    }
}

/// Parses `[section]` headers and `key = value` lines. Any line that starts
/// with `[` is a header; one that does not parse resets the current section to
/// none, so its keys are dropped. `#` and `;` start a comment on their own line
/// or after whitespace on a header or value line. A repeated key keeps its first value.
pub fn parse_ini(text: &str) -> Ini {
    let mut ini = Ini::default();
    let mut current: Option<String> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            current = parse_header(line);
            if let Some(name) = &current {
                ini.sections.entry(name.clone()).or_default();
            }
            continue;
        }
        let (Some(section), Some((key, value))) = (&current, line.split_once('=')) else {
            continue;
        };
        let table = ini.sections.entry(section.clone()).or_default();
        table
            .entry(key.trim().to_owned())
            .or_insert_with(|| strip_comment(value.trim()).to_owned());
    }
    ini
}

/// `[name]` with an optional trailing comment. `None` when the line is not a valid header.
fn parse_header(line: &str) -> Option<String> {
    let close = line.find(']')?;
    let name = line.get(1..close)?.trim();
    let rest = line.get(close + 1..)?.trim();
    let comment_or_empty = rest.is_empty() || rest.starts_with('#') || rest.starts_with(';');
    (!name.is_empty() && comment_or_empty).then(|| name.to_owned())
}

/// Removes a trailing comment: `#` or `;` after whitespace.
fn strip_comment(value: &str) -> &str {
    let cut = value.char_indices().find(|&(i, c)| {
        c.is_whitespace() && matches!(value[i + c.len_utf8()..].chars().next(), Some('#' | ';'))
    });
    match cut {
        Some((i, _)) => value[..i].trim(),
        None => value,
    }
}

fn read_ini(path: Option<&Path>) -> Result<Ini> {
    let Some(path) = path else {
        return Ok(Ini::default());
    };
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Ini::default()),
        Err(e) => {
            return Err(Error::Credentials(format!(
                "cannot open {}: {}",
                path.display(),
                e.kind()
            )));
        }
    };
    let mut text = String::new();
    file.take(MAX_FILE + 1)
        .read_to_string(&mut text)
        .map_err(|e| Error::Credentials(format!("cannot read {}: {}", path.display(), e.kind())))?;
    if text.len() as u64 > MAX_FILE {
        return Err(Error::Credentials(format!(
            "{} is larger than 1 MiB",
            path.display()
        )));
    }
    Ok(parse_ini(&text))
}

/// Splits a `credential_process` command line: whitespace separates arguments,
/// single quotes keep text literally, double quotes allow `\"` and `\\`.
pub fn split_command(line: &str) -> Result<Vec<String>> {
    let mut argv = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if in_word {
                    argv.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => {
                            return Err(Error::Credentials(
                                "credential_process has an unterminated quote".into(),
                            ));
                        }
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\')) => word.push(c),
                            _ => {
                                return Err(Error::Credentials(
                                    "credential_process has a bad escape".into(),
                                ));
                            }
                        },
                        Some(c) => word.push(c),
                        None => {
                            return Err(Error::Credentials(
                                "credential_process has an unterminated quote".into(),
                            ));
                        }
                    }
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        argv.push(word);
    }
    if argv.is_empty() {
        return Err(Error::Credentials("credential_process is empty".into()));
    }
    Ok(argv)
}

/// Runs a `credential_process` argv directly (no shell) and returns its stdout.
///
/// The child starts in its own process group, so a timeout kills everything it
/// started. Output is read through a 64 KiB limit. The reader is joined with a
/// timeout: a grandchild that keeps the pipe open is killed with the group.
/// Errors carry the exit status only, never the output.
fn run_process(argv: &[String]) -> Result<String> {
    use std::os::unix::process::CommandExt;
    use std::sync::mpsc;
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Error::Credentials("credential_process is empty".into()))?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|e| Error::Credentials(format!("cannot start {program}: {}", e.kind())))?;
    let pid = child.id();
    let stdout = child.stdout.take();
    let (sent, received) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(out) = stdout {
            let _ = out
                .take(MAX_PROCESS_OUTPUT as u64 + 1)
                .read_to_end(&mut buf);
        }
        let _ = sent.send(buf);
    });
    let started = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < PROCESS_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                kill_group(pid);
                let _ = child.wait();
                return Err(Error::Credentials(format!(
                    "{program} did not finish in 30 seconds"
                )));
            }
            Err(e) => {
                kill_group(pid);
                return Err(Error::Credentials(format!(
                    "{program} could not be waited for: {}",
                    e.kind()
                )));
            }
        }
    };
    let out = match received.recv_timeout(READER_JOIN_TIMEOUT) {
        Ok(out) => out,
        Err(_) => {
            // Something it started still holds the output pipe open.
            kill_group(pid);
            return Err(Error::Credentials(format!(
                "{program} left its output open after exiting"
            )));
        }
    };
    if !status.success() {
        return Err(Error::Credentials(format!(
            "{program} exited with {status}"
        )));
    }
    if out.len() > MAX_PROCESS_OUTPUT {
        return Err(Error::Credentials(format!(
            "{program} printed more than 64 KiB"
        )));
    }
    String::from_utf8(out)
        .map_err(|_| Error::Credentials(format!("{program} printed output that is not UTF-8")))
}

/// Kills every process in the group `pid` leads. Uses the `kill` utility, so the
/// crate needs no unsafe code or extra dependency. Failures are ignored: the
/// group may already be gone.
fn kill_group(pid: u32) {
    let _ = Command::new("kill")
        .arg("-KILL")
        .arg("--")
        .arg(format!("-{pid}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Parses the JSON a `credential_process` prints (`Version` 1, `AccessKeyId`,
/// `SecretAccessKey`, optional `SessionToken` and `Expiration`). Returns the
/// credentials and their expiry as Unix seconds.
pub fn parse_process_output(text: &str, profile: &str) -> Result<(Credentials, Option<i64>)> {
    let bad = || {
        Error::Credentials(format!(
            "credential_process of profile {profile} printed unusable JSON"
        ))
    };
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| bad())?;
    if value.get("Version").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(bad());
    }
    let field = |k: &str| {
        value
            .get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let access_key_id = field("AccessKeyId")
        .filter(|v| !v.is_empty())
        .ok_or_else(bad)?;
    let secret_access_key = field("SecretAccessKey")
        .filter(|v| !v.is_empty())
        .ok_or_else(bad)?;
    let expires_at = match field("Expiration") {
        Some(text) => Some(parse_expiration(&text).ok_or_else(bad)?),
        None => None,
    };
    let credentials = Credentials {
        access_key_id,
        secret_access_key,
        session_token: field("SessionToken").filter(|v| !v.is_empty()),
    };
    Ok((credentials, expires_at))
}

/// RFC 3339 instant as Unix seconds. Reuses the PostgreSQL timestamp parser
/// from fastpath, which takes the same format.
fn parse_expiration(text: &str) -> Option<i64> {
    let pg_us = fastpath::copy::rfc3339_to_pg_us(text.as_bytes())?;
    // Microseconds since 2000-01-01 to Unix seconds.
    Some(pg_us.div_euclid(1_000_000) + 946_684_800)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch directory removed on drop. The name includes the pid and a counter.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir()
                .join(format!("fastsweep-creds-{}-{tag}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("scratch dir");
            Self(dir)
        }
        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, text).expect("write fixture");
            path
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn incomplete_irsa_environment_fails_closed() {
        let paths = Paths {
            credentials: None,
            config: None,
        };
        let err = match load_with(
            None,
            &env(&[("AWS_ROLE_ARN", "arn:aws:iam::1:role/irsa")]),
            &paths,
            &run_process,
        ) {
            Ok(_) => panic!("partial IRSA must not fall through to another provider"),
            Err(err) => err,
        };
        assert!(err.to_string().contains("requires both"), "{err}");
    }

    fn no_process(_: &[String]) -> Result<String> {
        Err(Error::Credentials("unexpected process run".into()))
    }

    #[test]
    fn ini_parses_sections_comments_and_first_value() {
        let ini = parse_ini(
            "# top\nstray = 1\n[default]\nregion = us-east-1\n; note\nregion=eu\n[profile dev]\n aws_access_key_id =  AK \n",
        );
        assert_eq!(ini.get("default", "region"), Some("us-east-1"));
        assert_eq!(ini.get("profile dev", "aws_access_key_id"), Some("AK"));
        assert_eq!(ini.get("default", "stray"), None);
    }

    #[test]
    fn ini_headers_with_bad_syntax_reset_the_section_and_comments_are_stripped() {
        let ini = parse_ini(
            "[ok] # trailing comment\nkey = v1 # not part of it\n[broken\nlost = x\n[also] junk\nlost2 = y\n[fine]\nk=v;c\n",
        );
        assert_eq!(ini.get("ok", "key"), Some("v1"));
        assert_eq!(ini.get("ok", "lost"), None);
        assert_eq!(ini.get("broken", "lost"), None);
        assert_eq!(ini.get("also", "lost2"), None);
        assert_eq!(ini.get("fine", "k"), Some("v;c"));
    }

    #[test]
    fn an_implicit_default_profile_without_keys_falls_through_to_the_metadata_chain() {
        // `[default]` with only a region is not a credential source: the chain goes on.
        let dir = Scratch::new("implicit");
        let config = dir.write("config", "[default]\nregion = us-east-1\n");
        let paths = Paths {
            credentials: None,
            config: Some(config),
        };
        let get = env(&[("AWS_EC2_METADATA_DISABLED", "true")]);
        let err = match load_with(None, &get, &paths, &no_process) {
            Ok(_) => panic!("no source was expected"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("no credentials found"), "{err}");
    }

    #[test]
    fn irsa_variables_never_fall_back_to_ambient_metadata() {
        let paths = Paths {
            credentials: None,
            config: None,
        };
        let get = env(&[
            ("AWS_ROLE_ARN", "arn:aws:iam::123456789012:role/pod"),
            ("AWS_WEB_IDENTITY_TOKEN_FILE", "/var/run/secrets/token"),
            // If the ordering regresses, this would attempt the endpoint rather
            // than returning the unsupported-source error.
            (
                "AWS_CONTAINER_CREDENTIALS_FULL_URI",
                "http://127.0.0.1:1/creds",
            ),
        ]);
        // A complete pair is used (here the token file is missing), never the container.
        let err = match load_with(None, &get, &paths, &no_process) {
            Err(error) => error.to_string(),
            Ok(_) => panic!("IRSA must not fall through to container/IMDS"),
        };
        assert!(err.contains("web identity token file"), "{err}");
        // A partial pair is a misconfigured pod: also an error, never the container.
        for var in ["AWS_ROLE_ARN", "AWS_WEB_IDENTITY_TOKEN_FILE"] {
            let value = if var == "AWS_ROLE_ARN" {
                "arn:aws:iam::123456789012:role/pod"
            } else {
                "/var/run/secrets/token"
            };
            let get = env(&[
                (var, value),
                (
                    "AWS_CONTAINER_CREDENTIALS_FULL_URI",
                    "http://127.0.0.1:1/creds",
                ),
            ]);
            let err = match load_with(None, &get, &paths, &no_process) {
                Err(error) => error.to_string(),
                Ok(_) => panic!("a partial IRSA config must not fall through"),
            };
            assert!(err.contains("incomplete web identity"), "{var}: {err}");
        }
    }

    #[test]
    fn an_explicit_profile_without_keys_is_still_a_hard_error() {
        let dir = Scratch::new("explicit");
        let config = dir.write("config", "[default]\nregion = us-east-1\n");
        let paths = Paths {
            credentials: None,
            config: Some(config),
        };
        let get = env(&[("AWS_EC2_METADATA_DISABLED", "true")]);
        let err = match load_with(Some("default"), &get, &paths, &no_process) {
            Ok(_) => panic!("an explicit profile without keys must fail"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("has no aws_access_key_id"), "{err}");
        // AWS_PROFILE is explicit too.
        let get = env(&[
            ("AWS_PROFILE", "default"),
            ("AWS_EC2_METADATA_DISABLED", "true"),
        ]);
        assert!(load_with(None, &get, &paths, &no_process).is_err());
    }

    #[test]
    fn static_keys_come_from_the_credentials_file_for_a_named_profile() {
        let dir = Scratch::new("static");
        let creds = dir.write(
            "credentials",
            "[dev]\naws_access_key_id = AKIADEV\naws_secret_access_key = secretdev\naws_session_token = tok\n",
        );
        let config = dir.write("config", "[profile dev]\nregion = eu-west-1\n");
        let paths = Paths {
            credentials: Some(creds),
            config: Some(config),
        };
        let loaded = load_with(Some("dev"), &env(&[]), &paths, &no_process).unwrap();
        assert_eq!(loaded.credentials.access_key_id, "AKIADEV");
        assert_eq!(loaded.credentials.secret_access_key, "secretdev");
        assert_eq!(loaded.credentials.session_token.as_deref(), Some("tok"));
        assert_eq!(loaded.source, Source::Profile("dev".into()));
    }

    #[test]
    fn credentials_file_wins_over_config_for_the_same_profile() {
        let dir = Scratch::new("precedence");
        let creds = dir.write(
            "credentials",
            "[default]\naws_access_key_id = FROMFILE\naws_secret_access_key = s\n",
        );
        let config = dir.write(
            "config",
            "[default]\naws_access_key_id = FROMCONFIG\naws_secret_access_key = t\n",
        );
        let paths = Paths {
            credentials: Some(creds),
            config: Some(config),
        };
        let loaded = load_with(None, &env(&[]), &paths, &no_process).unwrap();
        assert_eq!(loaded.credentials.access_key_id, "FROMFILE");
    }

    #[test]
    fn environment_keys_beat_profiles_and_partial_keys_are_errors() {
        let paths = Paths {
            credentials: None,
            config: None,
        };
        let got = load_with(
            None,
            &env(&[
                ("AWS_ACCESS_KEY_ID", "AKIAENV"),
                ("AWS_SECRET_ACCESS_KEY", "s"),
                ("AWS_SESSION_TOKEN", "t"),
            ]),
            &paths,
            &no_process,
        )
        .unwrap();
        assert_eq!(got.source, Source::Environment);
        assert_eq!(got.credentials.session_token.as_deref(), Some("t"));
        let partial = load_with(
            None,
            &env(&[("AWS_ACCESS_KEY_ID", "AKIAENV")]),
            &paths,
            &no_process,
        );
        assert!(matches!(partial, Err(Error::Credentials(m)) if !m.contains("AKIAENV")));
    }

    #[test]
    fn aws_profile_selects_the_profile_when_no_environment_keys_are_set() {
        let dir = Scratch::new("awsprofile");
        let creds = dir.write(
            "credentials",
            "[ops]\naws_access_key_id = AKIAOPS\naws_secret_access_key = s\n",
        );
        let paths = Paths {
            credentials: Some(creds),
            config: None,
        };
        let loaded = load_with(None, &env(&[("AWS_PROFILE", "ops")]), &paths, &no_process).unwrap();
        assert_eq!(loaded.source, Source::Profile("ops".into()));
    }

    #[test]
    fn missing_profile_error_names_profile_but_no_key_material() {
        let dir = Scratch::new("missing");
        let creds = dir.write(
            "credentials",
            "[other]\naws_access_key_id = AKIASECRETLOOKING\naws_secret_access_key = hush\n",
        );
        let paths = Paths {
            credentials: Some(creds),
            config: None,
        };
        let err = load_with(Some("nope"), &env(&[]), &paths, &no_process)
            .err()
            .unwrap();
        let text = err.to_string();
        assert!(text.contains("nope"), "{text}");
        assert!(!text.contains("hush"), "{text}");
    }

    #[test]
    fn role_without_a_source_and_sso_profiles_get_clear_errors() {
        let dir = Scratch::new("assume");
        let config = dir.write(
            "config",
            "[profile role]\nrole_arn = arn:aws:iam::1:role/x\n\
             [profile sso]\nsso_session = corp\n",
        );
        let paths = Paths {
            credentials: None,
            config: Some(config),
        };
        let err = load_with(Some("role"), &env(&[]), &paths, &no_process)
            .err()
            .unwrap();
        assert!(err.to_string().contains("source_profile"), "{err}");
        let err = load_with(Some("sso"), &env(&[]), &paths, &no_process)
            .err()
            .unwrap();
        assert!(err.to_string().contains("credential_process"), "{err}");
    }

    #[test]
    fn oversized_shared_file_is_refused() {
        let dir = Scratch::new("big");
        let big = "# pad\n".repeat(300_000);
        let creds = dir.write("credentials", &big);
        let paths = Paths {
            credentials: Some(creds),
            config: None,
        };
        assert!(load_with(Some("x"), &env(&[]), &paths, &no_process).is_err());
    }

    #[test]
    fn credential_process_runs_and_its_json_is_parsed() {
        let dir = Scratch::new("process");
        let config = dir.write(
            "config",
            "[profile sso]\ncredential_process = printf '%s' '{\"Version\":1,\"AccessKeyId\":\"ASIAPROC\",\"SecretAccessKey\":\"sp\",\"SessionToken\":\"st\",\"Expiration\":\"2030-01-01T00:00:00Z\"}'\n",
        );
        let paths = Paths {
            credentials: None,
            config: Some(config),
        };
        let loaded = load_with(Some("sso"), &env(&[]), &paths, &run_process).unwrap();
        assert_eq!(loaded.credentials.access_key_id, "ASIAPROC");
        assert_eq!(loaded.credentials.session_token.as_deref(), Some("st"));
    }

    #[test]
    fn expiration_is_parsed_and_short_lived_credentials_are_refused() {
        let (_, at) = parse_process_output(
            r#"{"Version":1,"AccessKeyId":"A","SecretAccessKey":"S","Expiration":"2030-01-01T00:00:00Z"}"#,
            "p",
        )
        .unwrap();
        assert_eq!(at, Some(1_893_456_000));
        let (_, offset) = parse_process_output(
            r#"{"Version":1,"AccessKeyId":"A","SecretAccessKey":"S","Expiration":"2030-01-01T01:00:00+01:00"}"#,
            "p",
        )
        .unwrap();
        assert_eq!(offset, Some(1_893_456_000));
        assert!(
            parse_process_output(
                r#"{"Version":1,"AccessKeyId":"A","SecretAccessKey":"S","Expiration":"soon"}"#,
                "p"
            )
            .is_err()
        );

        let dir = Scratch::new("expired");
        let config = dir.write(
            "config",
            "[profile old]\ncredential_process = printf '%s' '{\"Version\":1,\"AccessKeyId\":\"A\",\"SecretAccessKey\":\"S\",\"Expiration\":\"2001-01-01T00:00:00Z\"}'\n",
        );
        let paths = Paths {
            credentials: None,
            config: Some(config),
        };
        let err = load_with(Some("old"), &env(&[]), &paths, &run_process)
            .err()
            .expect("expired");
        assert!(err.to_string().contains("expire"), "{err}");
    }

    #[test]
    fn process_output_needs_version_one_and_both_keys() {
        let ok = parse_process_output(
            r#"{"Version":1,"AccessKeyId":"A","SecretAccessKey":"S"}"#,
            "p",
        )
        .unwrap();
        assert!(ok.0.session_token.is_none());
        assert_eq!(ok.1, None);
        assert!(
            parse_process_output(
                r#"{"Version":2,"AccessKeyId":"A","SecretAccessKey":"S"}"#,
                "p"
            )
            .is_err()
        );
        assert!(parse_process_output(r#"{"Version":1,"AccessKeyId":"A"}"#, "p").is_err());
        assert!(parse_process_output("not json", "p").is_err());
    }

    #[test]
    fn command_lines_split_like_a_shell_word_list() {
        assert_eq!(
            split_command("aws configure export-credentials --profile sso --format process")
                .unwrap(),
            [
                "aws",
                "configure",
                "export-credentials",
                "--profile",
                "sso",
                "--format",
                "process"
            ]
        );
        assert_eq!(
            split_command(r#"a 'b c' "d \"e\"" f"#).unwrap(),
            ["a", "b c", "d \"e\"", "f"]
        );
        assert_eq!(split_command("x ''").unwrap(), ["x", ""]);
        assert!(split_command("x 'open").is_err());
        assert!(split_command("   ").is_err());
    }

    #[test]
    fn paths_follow_environment_overrides_then_home() {
        let p = Paths::from_env(&env(&[
            ("HOME", "/home/u"),
            ("AWS_CONFIG_FILE", "/x/config"),
        ]));
        assert_eq!(
            p.credentials,
            Some(PathBuf::from("/home/u/.aws/credentials"))
        );
        assert_eq!(p.config, Some(PathBuf::from("/x/config")));
    }

    /// A grandchild that keeps the output pipe open is killed with the group, and
    /// the read is reported instead of waited for.
    #[test]
    fn a_grandchild_holding_the_output_is_killed_and_reported() {
        let argv = vec![
            "sh".to_owned(),
            "-c".to_owned(),
            "sleep 30 & echo done".to_owned(),
        ];
        let err = run_process(&argv).expect_err("the output pipe stays open");
        assert!(err.to_string().contains("left its output open"), "{err}");
    }
}
