use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

#[cfg(test)]
use aws_credential_types::provider::ProvideCredentials;
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};

const MAX_CONFIG_BYTES: u64 = 65_536;
const MAX_CREDENTIAL_BYTES: u64 = 16_384;
const MAX_REGIONS: usize = 256;

#[derive(Clone)]
pub struct RegionalEmulator {
    endpoint: String,
    ca_bundle: PathBuf,
    credentials_file: PathBuf,
    credentials: Credentials,
}

impl std::fmt::Debug for RegionalEmulator {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RegionalEmulator")
            .finish_non_exhaustive()
    }
}
impl RegionalEmulator {
    #[must_use]
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    #[must_use]
    pub fn ca_bundle(&self) -> &Path {
        &self.ca_bundle
    }

    #[must_use]
    pub fn credentials_file(&self) -> &Path {
        &self.credentials_file
    }

    #[must_use]
    pub fn credentials_provider(&self) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(self.credentials.clone())
    }
}

#[derive(Clone)]
pub struct RegionalEmulators {
    routes: BTreeMap<String, RegionalEmulator>,
    home: String,
    home_credentials: SharedCredentialsProvider,
}

impl std::fmt::Debug for RegionalEmulators {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RegionalEmulators")
            .field("route_count", &self.routes.len())
            .finish_non_exhaustive()
    }
}
impl RegionalEmulators {
    pub fn load_with_home(path: &Path, home_region: Option<&str>) -> Result<Self, &'static str> {
        let routes = Self::load(path)?;
        if home_region.is_some_and(|region| routes.home_region() != region) {
            return Err("regional emulator home region does not match selected home region");
        }
        Ok(routes)
    }

    pub fn load(path: &Path) -> Result<Self, &'static str> {
        let file = File::open(path).map_err(|_| "regional emulator config could not be read")?;
        let mut bytes = Vec::new();
        file.take(MAX_CONFIG_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "regional emulator config could not be read")?;
        if u64::try_from(bytes.len()).map_or(true, |length| length > MAX_CONFIG_BYTES) {
            return Err("regional emulator config exceeds 65536 bytes");
        }
        let text = String::from_utf8(bytes).map_err(|_| "regional emulator config is not UTF-8")?;
        let base = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        Self::parse(&text, base)
    }

    pub fn parse(text: &str, base: &Path) -> Result<Self, &'static str> {
        if u64::try_from(text.len()).map_or(true, |length| length > MAX_CONFIG_BYTES) {
            return Err("regional emulator config exceeds 65536 bytes");
        }
        let inner_base = base
            .canonicalize()
            .map_err(|_| "regional emulator config directory is missing")?;
        let mut routes = BTreeMap::new();
        let mut home = None;
        for line in text.lines() {
            if let Some(region) = line.strip_prefix("home\t") {
                home = Some(parse_home(home, region)?);
                continue;
            }
            let route = parse_route(line, &inner_base, &routes)?;
            routes.insert(route.0, route.1);
        }
        if routes.is_empty() {
            return Err("regional emulator config contains no regions");
        }
        let resolved_home = home.ok_or("regional emulator config omitted home region")?;
        let home_credentials = routes
            .get(&resolved_home)
            .map(RegionalEmulator::credentials_provider)
            .ok_or("regional emulator config home region has no route")?;
        Ok(Self {
            routes,
            home: resolved_home,
            home_credentials,
        })
    }

    #[must_use]
    pub fn home_region(&self) -> &str {
        &self.home
    }

    pub fn ca_bundle_paths(&self) -> impl Iterator<Item = &Path> {
        self.routes.values().map(RegionalEmulator::ca_bundle)
    }

    pub fn home_emulator(&self) -> Result<&RegionalEmulator, &'static str> {
        self.for_signing_region(&self.home)
    }

    pub fn all(&self) -> impl Iterator<Item = (&str, &RegionalEmulator)> {
        self.routes
            .iter()
            .map(|(region, route)| (region.as_str(), route))
    }

    pub fn for_signing_region(&self, region: &str) -> Result<&RegionalEmulator, &'static str> {
        self.routes
            .get(region)
            .ok_or("regional emulator config has no route for signing region")
    }

    pub fn validate_enabled_regions(
        &self,
        regions: &[inventory_core::inventory::Region],
    ) -> Result<(), &'static str> {
        if regions.is_empty() {
            return Err(
                "regional emulator routes cannot be validated against an empty region list",
            );
        }
        if regions.len() != self.routes.len() {
            return Err("regional emulator routes do not match enabled regions");
        }
        let mut seen = BTreeSet::new();
        for region in regions {
            let name = region.as_str();
            if self.for_signing_region(name).is_err() || !seen.insert(name) {
                return Err("regional emulator routes do not match enabled regions");
            }
        }
        Ok(())
    }
}

fn parse_home(home: Option<String>, region: &str) -> Result<String, &'static str> {
    if home.is_some() || inventory_core::inventory::RegionId::parse(region).is_err() {
        return Err("regional emulator config has an invalid or duplicate home region");
    }
    Ok(region.to_owned())
}

fn parse_route(
    line: &str,
    base: &Path,
    routes: &BTreeMap<String, RegionalEmulator>,
) -> Result<(String, RegionalEmulator), &'static str> {
    if line.is_empty() {
        return Err("regional emulator config contains an empty row");
    }
    let [region, endpoint, ca_bundle, credentials_file] = columns(line)?;
    if inventory_core::inventory::RegionId::parse(region).is_err() {
        return Err("regional emulator config contains an invalid region");
    }
    if routes.contains_key(region) {
        return Err("regional emulator config contains a duplicate region");
    }
    if routes.len() == MAX_REGIONS {
        return Err("regional emulator config exceeds 256 regions");
    }
    validate_loopback_endpoint(endpoint)?;
    let resolved_ca_bundle = local_file(base, ca_bundle)?;
    let resolved_credentials_file = local_file(base, credentials_file)?;
    let credentials = read_credentials(&resolved_credentials_file)?;
    Ok((
        region.to_owned(),
        RegionalEmulator {
            endpoint: endpoint.to_owned(),
            ca_bundle: resolved_ca_bundle,
            credentials_file: resolved_credentials_file,
            credentials,
        },
    ))
}

impl crate::CredentialSource for RegionalEmulators {
    fn region(&self) -> &str {
        &self.home
    }

    fn credentials_provider(&self) -> SharedCredentialsProvider {
        self.home_credentials.clone()
    }
}

fn columns(line: &str) -> Result<[&str; 4], &'static str> {
    let mut fields = line.split('\t');
    let region = fields.next().ok_or("regional emulator row is malformed")?;
    let endpoint = fields.next().ok_or("regional emulator row is malformed")?;
    let ca_bundle = fields.next().ok_or("regional emulator row is malformed")?;
    let credentials_file = fields.next().ok_or("regional emulator row is malformed")?;
    if fields.next().is_some()
        || [region, endpoint, ca_bundle, credentials_file]
            .into_iter()
            .any(str::is_empty)
    {
        return Err("regional emulator row is malformed");
    }
    Ok([region, endpoint, ca_bundle, credentials_file])
}

fn local_file(base: &Path, value: &str) -> Result<PathBuf, &'static str> {
    let path = Path::new(value);
    let inner_path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let canonical = inner_path
        .canonicalize()
        .map_err(|_| "regional emulator local file is missing")?;
    if !canonical.is_file() {
        return Err("regional emulator local file is missing");
    }
    if !canonical.starts_with(base) {
        return Err("regional emulator files must be inside the config directory");
    }
    Ok(canonical)
}

fn validate_loopback_endpoint(value: &str) -> Result<(), &'static str> {
    let uri = value
        .parse::<http::Uri>()
        .map_err(|_| "regional emulator endpoint is malformed")?;
    let authority = uri
        .authority()
        .ok_or("regional emulator endpoint authority is missing")?;
    if uri.scheme_str() != Some("https")
        || authority.as_str().contains('@')
        || authority.port_u16().is_none()
        || !loopback(authority.host())
        || uri
            .path_and_query()
            .is_some_and(|path| path.as_str() != "/")
    {
        return Err("regional emulator endpoint must be HTTPS loopback with an explicit port");
    }
    Ok(())
}

fn loopback(host: &str) -> bool {
    let inner_host = host
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(host);
    inner_host.eq_ignore_ascii_case("localhost")
        || inner_host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|address| address.is_loopback())
        || inner_host
            .parse::<std::net::Ipv6Addr>()
            .is_ok_and(|address| address.is_loopback())
}

fn read_credentials(path: &Path) -> Result<Credentials, &'static str> {
    let file = File::open(path).map_err(|_| "regional emulator credentials could not be read")?;
    let mut bytes = Vec::new();
    file.take(MAX_CREDENTIAL_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "regional emulator credentials could not be read")?;
    if u64::try_from(bytes.len()).map_or(true, |length| length > MAX_CREDENTIAL_BYTES) {
        return Err("regional emulator credentials exceed 16384 bytes");
    }
    let text =
        String::from_utf8(bytes).map_err(|_| "regional emulator credentials are not UTF-8")?;
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        let trimmed_line = line.trim();
        if trimmed_line.is_empty() || trimmed_line.starts_with('#') || trimmed_line.starts_with(';')
        {
            continue;
        }
        if trimmed_line.starts_with('[') && trimmed_line.ends_with(']') && trimmed_line.len() > 2 {
            continue;
        }
        let (key, value) = trimmed_line
            .split_once('=')
            .ok_or("regional emulator credentials row is malformed")?;
        if fields.insert(key.trim(), value.trim()).is_some() {
            return Err("regional emulator credentials contain duplicate fields");
        }
    }
    let access = fields
        .get("aws_access_key_id")
        .copied()
        .ok_or("regional emulator credentials omitted access key")?;
    let secret = fields
        .get("aws_secret_access_key")
        .copied()
        .ok_or("regional emulator credentials omitted secret key")?;
    let token = fields.get("aws_session_token").copied();
    let resolved_access = validate_credential_component(access)?;
    let resolved_secret = validate_credential_component(secret)?;
    let inner_token = token
        .map(validate_credential_component)
        .transpose()?
        .map(str::to_owned);
    Ok(Credentials::new(
        resolved_access,
        resolved_secret,
        inner_token,
        None,
        "regional-local-emulator",
    ))
}

fn validate_credential_component(value: &str) -> Result<&str, &'static str> {
    if value.is_empty() || value.len() > 8192 || value.bytes().any(|byte| byte.is_ascii_control()) {
        return Err("regional emulator credentials contain an invalid field");
    }
    Ok(value)
}

pub fn select_regional_emulator<'a>(
    routes: Option<&'a RegionalEmulators>,
    signing_region: &str,
) -> Result<Option<&'a RegionalEmulator>, &'static str> {
    routes
        .map(|item_routes| item_routes.for_signing_region(signing_region))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    type TestResult = Result<(), Box<dyn Error>>;

    fn route(region: &str, port: u16) -> String {
        format!("{region}\thttps://127.0.0.1:{port}\tca-{region}.pem\tcredentials-{region}")
    }

    fn files(base: &Path, region: &str) -> TestResult {
        std::fs::write(base.join(format!("ca-{region}.pem")), b"local test CA")?;
        std::fs::write(
            base.join(format!("credentials-{region}")),
            format!(
                "[default]\naws_access_key_id = KEY-{region}\naws_secret_access_key = secret-{region}\n"
            ),
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn exact_enabled_region_mapping_selects_only_its_route() -> TestResult {
        let directory = tempfile::tempdir()?;
        for region in ["us-east-1", "us-west-2"] {
            files(directory.path(), region)?;
        }
        let config = format!(
            "home\tus-east-1\n{}\n{}\n",
            route("us-east-1", 19001),
            route("us-west-2", 19002)
        );
        let routes = RegionalEmulators::parse(&config, directory.path())?;
        let enabled = vec![
            inventory_core::inventory::Region::Regional(
                inventory_core::inventory::RegionId::parse("us-west-2")?,
            ),
            inventory_core::inventory::Region::Regional(
                inventory_core::inventory::RegionId::parse("us-east-1")?,
            ),
        ];
        routes.validate_enabled_regions(&enabled)?;
        assert_eq!(
            routes.for_signing_region("us-west-2")?.endpoint(),
            "https://127.0.0.1:19002"
        );
        assert_eq!(
            routes.for_signing_region("us-east-1")?.endpoint(),
            "https://127.0.0.1:19001"
        );
        assert_eq!(routes.home_region(), "us-east-1");
        let credentials = routes
            .for_signing_region("us-west-2")?
            .credentials_provider()
            .provide_credentials()
            .await?;
        assert_eq!(credentials.access_key_id(), "KEY-us-west-2");
        Ok(())
    }

    #[test]
    fn home_row_after_its_route_row_is_accepted() {
        let parsed = tempfile::tempdir()
            .map_err(Box::<dyn Error>::from)
            .and_then(|directory| {
                files(directory.path(), "us-east-1")?;
                let config = format!("{}\nhome\tus-east-1\n", route("us-east-1", 19001));
                Ok(RegionalEmulators::parse(&config, directory.path())
                    .map(|routes| routes.home_region().to_owned()))
            });
        assert!(
            matches!(&parsed, Ok(Ok(home)) if home == "us-east-1"),
            "{parsed:?}"
        );
    }

    #[test]
    fn absent_mapping_preserves_the_real_endpoint_path() {
        assert!(select_regional_emulator(None, "us-east-1").is_ok_and(|route| route.is_none()));
    }

    #[test]
    fn missing_duplicate_and_mismatched_regions_fail_closed() -> TestResult {
        let directory = tempfile::tempdir()?;
        for region in ["us-east-1", "us-west-2"] {
            files(directory.path(), region)?;
        }
        let east_only = RegionalEmulators::parse(
            &format!("home\tus-east-1\n{}\n", route("us-east-1", 19001)),
            directory.path(),
        )?;
        assert_eq!(
            east_only.for_signing_region("us-west-2").err(),
            Some("regional emulator config has no route for signing region")
        );
        assert_eq!(
            east_only.validate_enabled_regions(&[]),
            Err("regional emulator routes cannot be validated against an empty region list")
        );
        assert_eq!(
            east_only.validate_enabled_regions(&[
                inventory_core::inventory::Region::Regional(
                    inventory_core::inventory::RegionId::parse("us-east-1")?
                ),
                inventory_core::inventory::Region::Regional(
                    inventory_core::inventory::RegionId::parse("us-west-2")?
                ),
            ]),
            Err("regional emulator routes do not match enabled regions")
        );
        let duplicate = format!(
            "home\tus-east-1\n{}\n{}\n",
            route("us-east-1", 19001),
            route("us-east-1", 19002)
        );
        assert_eq!(
            RegionalEmulators::parse(&duplicate, directory.path()).err(),
            Some("regional emulator config contains a duplicate region")
        );
        let wrong = RegionalEmulators::parse(
            &format!("home\tus-west-2\n{}\n", route("us-west-2", 19002)),
            directory.path(),
        )?;
        assert_eq!(
            wrong.validate_enabled_regions(&[inventory_core::inventory::Region::Regional(
                inventory_core::inventory::RegionId::parse("us-east-1")?,
            )]),
            Err("regional emulator routes do not match enabled regions")
        );
        Ok(())
    }

    #[test]
    fn non_loopback_or_credential_bearing_endpoints_are_rejected() -> TestResult {
        let directory = tempfile::tempdir()?;
        files(directory.path(), "us-east-1")?;
        for endpoint in [
            "https://example.com:19001",
            "https://user@127.0.0.1:19001",
            "http://127.0.0.1:19001",
            "https://127.0.0.1/path",
            "https://127.0.0.1",
        ] {
            let config = format!(
                "home\tus-east-1\nus-east-1\t{endpoint}\tca-us-east-1.pem\tcredentials-us-east-1\n"
            );
            assert!(
                RegionalEmulators::parse(&config, directory.path()).is_err(),
                "{endpoint}"
            );
        }
        Ok(())
    }

    #[test]
    fn bounded_config_read_rejects_oversize_and_invalid_rows() -> TestResult {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("regional.tsv");
        std::fs::write(&path, vec![b'x'; usize::try_from(MAX_CONFIG_BYTES + 1)?])?;
        assert_eq!(
            RegionalEmulators::load(&path).err(),
            Some("regional emulator config exceeds 65536 bytes")
        );
        assert_eq!(
            RegionalEmulators::parse("not-a-route\n", directory.path()).err(),
            Some("regional emulator row is malformed")
        );
        Ok(())
    }

    #[test]
    fn files_outside_the_local_config_directory_are_rejected() -> TestResult {
        let directory = tempfile::tempdir()?;
        let outside = tempfile::NamedTempFile::new()?;
        let config = format!(
            "home\tus-east-1\nus-east-1\thttps://127.0.0.1:19001\t{}\t{}\n",
            outside.path().display(),
            outside.path().display()
        );
        assert_eq!(
            RegionalEmulators::parse(&config, directory.path()).err(),
            Some("regional emulator files must be inside the config directory")
        );
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;
