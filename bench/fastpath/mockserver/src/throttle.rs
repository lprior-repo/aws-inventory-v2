//! AWS-style token-bucket throttling, one bucket per (service, region, bucket class).
//!
//! Each request takes one token from its bucket. An empty bucket answers with the protocol's
//! throttling error. `--throttle-model aws` gives EC2, CloudWatch Logs, SSM and Lambda the
//! published limits and every other service a generous default. `--throttle-bucket
//! svc[:op]=C/R` replaces the class of matching requests with a bucket of its own.
//!
//! The clock is passed in (`Duration` since the mock started), so tests run the bucket with
//! fixed times. Only the entry points that serve requests read the real monotonic clock.

use crate::faults::normalise;
use crate::request::percent_decode;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A token bucket: at most `capacity` tokens, `rate` tokens added per second. It starts full.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bucket {
    capacity: f64,
    rate: f64,
    tokens: f64,
    last: Duration,
}

impl Bucket {
    pub fn new(capacity: f64, rate: f64) -> Self {
        Self {
            capacity,
            rate,
            tokens: capacity,
            last: Duration::ZERO,
        }
    }

    /// Refills up to `now`, then takes one token if there is one. Times that go backwards
    /// add nothing.
    pub fn take(&mut self, now: Duration) -> bool {
        if now > self.last {
            let added = (now - self.last).as_secs_f64() * self.rate;
            self.tokens = (self.tokens + added).min(self.capacity);
            self.last = now;
        }
        // The epsilon absorbs float error in the refill (0.1 s at 10/s is exactly one token).
        if self.tokens + 1e-9 >= 1.0 {
            self.tokens = (self.tokens - 1.0).max(0.0);
            true
        } else {
            false
        }
    }
}

/// The bucket a request draws from: its key, capacity and refill rate.
#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub key: String,
    pub capacity: f64,
    pub rate: f64,
}

impl Class {
    fn new(key: impl Into<String>, capacity: f64, rate: f64) -> Self {
        Self {
            key: key.into(),
            capacity,
            rate,
        }
    }
}

/// `--throttle-bucket svc[:op]=C/R`: the requests of a service (or one operation) share a
/// bucket of capacity C that refills at R tokens per second.
#[derive(Debug, Clone, PartialEq)]
pub struct Override {
    service: String,
    op: Option<String>,
    capacity: f64,
    rate: f64,
    index: usize,
}

const MAX_TOKEN_CAPACITY: f64 = 9_007_199_254_740_992.0; // 2^53

/// Parses `svc[:op]=C/R`. Names match as `--deny` names do: case and `-`/`_` do not count.
pub fn parse_override(text: &str, index: usize) -> Result<Override, String> {
    let bad = || format!("--throttle-bucket expects svc[:op]=C/R, got {text:?}");
    let (target, rates) = text.split_once('=').ok_or_else(bad)?;
    let (capacity, rate) = rates.split_once('/').ok_or_else(bad)?;
    let capacity: f64 = capacity.trim().parse().map_err(|_| bad())?;
    let rate: f64 = rate.trim().parse().map_err(|_| bad())?;
    if !(1.0..=MAX_TOKEN_CAPACITY).contains(&capacity) || !(rate > 0.0 && rate.is_finite()) {
        return Err(format!(
            "--throttle-bucket {text:?}: C must be finite and between 1 and {MAX_TOKEN_CAPACITY}, and R must be finite and above 0"
        ));
    }
    let (service, op) = match target.split_once(':') {
        Some((s, o)) if !s.is_empty() && !o.is_empty() => (s, Some(normalise(o))),
        Some(_) => return Err(bad()),
        None if !target.is_empty() => (target, None),
        None => return Err(bad()),
    };
    Ok(Override {
        service: normalise(service),
        op,
        capacity,
        rate,
        index,
    })
}

/// Admitted and throttled requests of one bucket.
#[derive(Debug, Default, Clone, Copy)]
struct Counts {
    admitted: u64,
    throttled: u64,
}

#[derive(Default)]
struct State {
    buckets: HashMap<(String, String, String), Bucket>,
    classes: BTreeMap<String, Counts>,
    scopes: BTreeMap<String, u64>,
}

/// The throttle of one mock: its configuration, buckets and counters.
pub struct Throttles {
    aws_model: bool,
    overrides: Vec<Override>,
    origin: Instant,
    state: Mutex<State>,
}

impl Throttles {
    /// `aws_model` turns on the published defaults. Overrides apply with or without it.
    pub fn new(aws_model: bool, overrides: &[String]) -> Result<Self, String> {
        let overrides = overrides
            .iter()
            .enumerate()
            .map(|(i, text)| parse_override(text, i))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            aws_model,
            overrides,
            origin: Instant::now(),
            state: Mutex::new(State::default()),
        })
    }

    /// Whether any bucket applies at all.
    pub fn enabled(&self) -> bool {
        self.aws_model || !self.overrides.is_empty()
    }

    /// The bucket class of one request: an override if one names it, else the AWS default
    /// when `--throttle-model aws` is on, else none.
    pub fn class_for(&self, svc: &str, op: &str, body: &[u8]) -> Option<Class> {
        let svc_n = normalise(svc);
        let op_n = normalise(op);
        let matching = self
            .overrides
            .iter()
            .find(|o| o.service == svc_n && o.op.as_deref() == Some(op_n.as_str()))
            .or_else(|| {
                self.overrides
                    .iter()
                    .find(|o| o.service == svc_n && o.op.is_none())
            });
        if let Some(o) = matching {
            return Some(Class::new(
                format!("override:{}", o.index),
                o.capacity,
                o.rate,
            ));
        }
        self.aws_model.then(|| aws_class(&svc_n, op, body))
    }

    /// Takes a token for one request at `now`. True when the bucket is empty, so the request
    /// must be throttled.
    pub fn limited_at(
        &self,
        svc: &str,
        region: &str,
        op: &str,
        body: &[u8],
        now: Duration,
    ) -> bool {
        if !self.enabled() {
            return false;
        }
        let Some(class) = self.class_for(svc, op, body) else {
            return false;
        };
        let mut st = lock(&self.state);
        let key = (svc.to_owned(), region.to_owned(), class.key.clone());
        let bucket = st
            .buckets
            .entry(key)
            .or_insert_with(|| Bucket::new(class.capacity, class.rate));
        let admitted = bucket.take(now);
        let counts = st
            .classes
            .entry(format!("{svc}/{region}/{}", class.key))
            .or_default();
        if admitted {
            counts.admitted += 1;
        } else {
            counts.throttled += 1;
        }
        !admitted
    }

    /// `limited_at` at the mock's own clock.
    pub fn limited(&self, svc: &str, region: &str, op: &str, body: &[u8]) -> bool {
        if !self.enabled() {
            return false;
        }
        self.limited_at(svc, region, op, body, self.origin.elapsed())
    }

    /// Counts one throttled response of `svc` in `region`, whatever threw it.
    pub fn record_throttled(&self, svc: &str, region: &str) {
        *lock(&self.state)
            .scopes
            .entry(format!("{svc}/{region}"))
            .or_insert(0) += 1;
    }

    /// The counters for `/__stats`.
    pub fn snapshot(&self) -> serde_json::Value {
        let st = lock(&self.state);
        let classes: serde_json::Map<String, serde_json::Value> = st
            .classes
            .iter()
            .map(|(k, c)| {
                (
                    k.clone(),
                    serde_json::json!({"admitted": c.admitted, "throttled": c.throttled}),
                )
            })
            .collect();
        serde_json::json!({
            "enabled": self.enabled(),
            "aws_model": self.aws_model,
            "throttled_by_scope": st.scopes,
            "buckets": classes,
        })
    }
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    // A poisoned lock only means another request panicked mid-update; the counts stay usable.
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// The published default class of a request to `svc` (normalised) for `op`.
/// Systems Manager lists `DescribeParameters` at 10 TPS by default, or 100 TPS when higher
/// throughput is enabled. Model the latter with `--throttle-bucket ssm:DescribeParameters=100/100`.
fn aws_class(svc: &str, op: &str, body: &[u8]) -> Class {
    match (svc, op) {
        ("ec2", _) => ec2_class(op, body),
        ("logs", "DescribeLogGroups") => Class::new("logs:DescribeLogGroups", 10.0, 10.0),
        ("ssm", "DescribeParameters") => Class::new("ssm:DescribeParameters", 10.0, 10.0),
        ("lambda", _) => Class::new("lambda:control", 15.0, 15.0),
        _ => Class::new("other", 100.0, 50.0),
    }
}

/// Non-mutating EC2 actions have one bucket each, per the EC2 throttling page. The
/// filtered-describe buckets are checked in the order that page gives: single ID, multiple
/// IDs, pagination, then an ID filter. A request that matches none of them and has no filter,
/// no pagination and no ID uses the small unfiltered bucket, if its action has one.
fn ec2_class(op: &str, body: &[u8]) -> Class {
    let non_mutating = ["Describe", "List", "Search", "Get"]
        .iter()
        .any(|p| op.starts_with(p));
    if !non_mutating {
        return Class::new(format!("ec2:{op}:other"), 100.0, 50.0);
    }
    let standard = || Class::new(format!("ec2:{op}:standard"), 100.0, 20.0);
    let pairs = form_pairs(body);
    if pairs.iter().any(|(k, _)| k == "DryRun") {
        return standard();
    }
    let paginated = pairs
        .iter()
        .any(|(k, _)| k == "MaxResults" || k == "NextToken");
    let filters = pairs.iter().any(|(k, _)| k.starts_with("Filter."));
    if let Some(table) = filtered_table(op) {
        let ids = count_prefixed(&pairs, &format!("{}.", table.id_member));
        let variant = |name: &str, (capacity, rate): (f64, f64)| {
            Class::new(format!("ec2:{op}:{name}"), capacity, rate)
        };
        if ids == 1 {
            return variant("single-id", table.single);
        }
        if ids > 1 {
            return variant("multi-id", table.multi);
        }
        if paginated {
            return variant("pagination", table.page);
        }
        if id_filter_applies(&pairs, table.id_filters) {
            return variant("id-filter", table.id_filter);
        }
    }
    if !filters && !paginated && UNFILTERED_ACTIONS.contains(&op) {
        return Class::new(format!("ec2:{op}:unfiltered"), 50.0, 10.0);
    }
    standard()
}

/// Actions with the unfiltered and unpaginated bucket (50 / 10).
const UNFILTERED_ACTIONS: &[&str] = &[
    "DescribeInstances",
    "DescribeInstanceStatus",
    "DescribeNetworkInterfaces",
    "DescribeSecurityGroups",
    "DescribeSnapshots",
    "DescribeSpotInstanceRequests",
    "DescribeVolumes",
];

/// The filtered-describe buckets of one action: `(capacity, refill rate)` per request type.
struct Filtered {
    /// The ID parameter, without its index: `InstanceId` for `InstanceId.1`.
    id_member: &'static str,
    /// Filter names that count as an ID filter.
    id_filters: &'static [&'static str],
    single: (f64, f64),
    multi: (f64, f64),
    page: (f64, f64),
    id_filter: (f64, f64),
}

fn filtered_table(op: &str) -> Option<Filtered> {
    let instances = Filtered {
        id_member: "InstanceId",
        id_filters: &["instance-id"],
        single: (500.0, 500.0),
        multi: (250.0, 250.0),
        page: (100.0, 100.0),
        id_filter: (100.0, 100.0),
    };
    let flat = |id_member, id_filters| Filtered {
        id_member,
        id_filters,
        single: (100.0, 100.0),
        multi: (100.0, 100.0),
        page: (100.0, 100.0),
        id_filter: (100.0, 100.0),
    };
    match op {
        "DescribeInstances" | "DescribeInstanceStatus" => Some(instances),
        "DescribeImages" => Some(flat("ImageId", &["image-id"])),
        "DescribeVolumes" => Some(flat("VolumeId", &["volume-id", "attachment.instance-id"])),
        _ => None,
    }
}

/// Whether the request filters only on resource IDs: a filter named in `names`, up to 1000
/// values, and no wildcard in any value.
fn id_filter_applies(pairs: &[(String, String)], names: &[&str]) -> bool {
    // The indexes N of the `Filter.N` entries that name an ID filter.
    let mut numbers = Vec::new();
    for (key, value) in pairs {
        let Some(number) = key
            .strip_prefix("Filter.")
            .and_then(|rest| rest.strip_suffix(".Name"))
        else {
            continue;
        };
        if !names.contains(&value.as_str()) {
            return false;
        }
        numbers.push(number);
    }
    if numbers.is_empty() {
        return false;
    }
    let mut values = 0usize;
    for (k, v) in pairs {
        let Some((n, _)) = k
            .strip_prefix("Filter.")
            .and_then(|r| r.split_once(".Value."))
        else {
            continue;
        };
        if !numbers.contains(&n) {
            return false;
        }
        if v.is_empty() || v.contains('*') || v.contains('?') {
            return false;
        }
        values += 1;
    }
    values > 0
        && values <= 1000
        && numbers.iter().all(|number| {
            pairs.iter().any(|(key, value)| {
                key.strip_prefix("Filter.")
                    .and_then(|rest| rest.strip_prefix(number))
                    .is_some_and(|rest| rest.starts_with(".Value.") && !value.is_empty())
            })
        })
}

/// Keys that start with `prefix` (all keys for `""`).
fn count_prefixed(pairs: &[(String, String)], prefix: &str) -> usize {
    pairs.iter().filter(|(k, _)| k.starts_with(prefix)).count()
}

/// The `Key=Value` pairs of a form body, decoded. Malformed pairs are skipped.
fn form_pairs(body: &[u8]) -> Vec<(String, String)> {
    body.split(|&c| c == b'&')
        .filter_map(|pair| {
            let (k, v): (&[u8], &[u8]) = match pair.iter().position(|&c| c == b'=') {
                Some(eq) => (&pair[..eq], &pair[eq + 1..]),
                None => (pair, &[]),
            };
            Some((percent_decode(k, true)?, percent_decode(v, true)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    #[test]
    fn bucket_admits_its_burst_then_refills_at_the_rate() {
        let mut b = Bucket::new(3.0, 10.0);
        let t0 = Duration::ZERO;
        assert!(b.take(t0) && b.take(t0) && b.take(t0));
        assert!(
            !b.take(t0),
            "the fourth request in the same instant is refused"
        );
        // 0.05 s at 10/s is half a token: still refused.
        assert!(!b.take(secs(0.05)));
        // 0.1 s after the empty point is one whole token.
        assert!(b.take(secs(0.1)));
        assert!(!b.take(secs(0.1)));
    }

    #[test]
    fn refill_never_exceeds_capacity_and_ignores_time_going_back() {
        let mut b = Bucket::new(2.0, 100.0);
        // A long idle period refills to capacity, not beyond it.
        assert!(b.take(secs(60.0)));
        assert!(b.take(secs(60.0)));
        assert!(!b.take(secs(60.0)));
        // An earlier instant adds nothing and does not rewind the clock.
        assert!(!b.take(secs(10.0)));
        assert!(b.take(secs(60.01)));
    }

    #[test]
    fn sustained_rate_is_the_refill_rate() {
        // 20 requests per second for 2 seconds at 10/s after a 10-token burst: 10 + 20 = 30.
        let mut b = Bucket::new(10.0, 10.0);
        let admitted = (0..400)
            .filter(|i| b.take(Duration::from_millis(*i * 5)))
            .count();
        assert_eq!(
            admitted,
            10 + 19,
            "burst of 10, then one per 100 ms over 2 s"
        );
    }

    fn form(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    fn ec2(op: &str, body: &str) -> Class {
        ec2_class(op, &form(body))
    }

    #[test]
    fn unfiltered_unpaginated_ec2_describes_use_the_small_bucket() {
        assert_eq!(
            ec2("DescribeInstances", "Action=DescribeInstances").rate,
            10.0
        );
        assert_eq!(
            ec2("DescribeInstances", "Action=DescribeInstances").capacity,
            50.0
        );
        assert_eq!(
            ec2("DescribeVolumes", "Action=DescribeVolumes").capacity,
            50.0
        );
        assert_eq!(
            ec2(
                "DescribeSnapshots",
                "Action=DescribeSnapshots&OwnerIds.1=self"
            )
            .capacity,
            50.0
        );
        // Not on the unfiltered list: the standard non-mutating bucket.
        assert_eq!(
            ec2("DescribeRouteTables", "Action=DescribeRouteTables").capacity,
            100.0
        );
        assert_eq!(
            ec2("DescribeRouteTables", "Action=DescribeRouteTables").rate,
            20.0
        );
    }

    #[test]
    fn pagination_moves_a_describe_to_its_filtered_bucket() {
        let c = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&MaxResults=1000",
        );
        assert_eq!((c.capacity, c.rate), (100.0, 100.0));
        assert_eq!(c.key, "ec2:DescribeInstances:pagination");
        let c = ec2("DescribeVolumes", "Action=DescribeVolumes&NextToken=abc");
        assert_eq!((c.capacity, c.rate), (100.0, 100.0));
        // A paginated action without a filtered table has no such bucket: standard.
        let c = ec2(
            "DescribeSecurityGroups",
            "Action=DescribeSecurityGroups&MaxResults=5",
        );
        assert_eq!((c.capacity, c.rate), (100.0, 20.0));
    }

    #[test]
    fn resource_ids_pick_the_single_or_multiple_bucket() {
        let one = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&InstanceId.1=i-1",
        );
        assert_eq!((one.capacity, one.rate), (500.0, 500.0));
        let many = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&InstanceId.1=i-1&InstanceId.2=i-2",
        );
        assert_eq!((many.capacity, many.rate), (250.0, 250.0));
        // The single ID bucket wins over pagination, as the page orders them.
        let paged = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&InstanceId.1=i-1&MaxResults=5",
        );
        assert_eq!(paged.capacity, 500.0);
        let image = ec2("DescribeImages", "Action=DescribeImages&ImageId.1=ami-1");
        assert_eq!((image.capacity, image.rate), (100.0, 100.0));
    }

    #[test]
    fn id_filters_are_filtered_buckets_but_wildcards_and_other_filters_are_not() {
        let exact = ec2(
            "DescribeVolumes",
            "Action=DescribeVolumes&Filter.1.Name=volume-id&Filter.1.Value.1=vol-1",
        );
        assert_eq!(exact.key, "ec2:DescribeVolumes:id-filter");
        // A wildcard ID filter (what the sweep's shards send) is an ordinary filter.
        let wild = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&Filter.1.Name=instance-id&Filter.1.Value.1=i-a%2A",
        );
        assert_eq!(wild.key, "ec2:DescribeInstances:standard");
        assert_eq!(wild.capacity, 100.0);
        assert_eq!(wild.rate, 20.0);
        // A tag filter is a filter on another attribute: standard, and not unfiltered.
        let tag = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&Filter.1.Name=tag%3Aenv&Filter.1.Value.1=prod",
        );
        assert_eq!(tag.key, "ec2:DescribeInstances:standard");
        let mixed = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&Filter.1.Name=instance-id&Filter.1.Value.1=i-1&Filter.2.Name=tag%3Aenv&Filter.2.Value.1=prod",
        );
        assert_eq!(mixed.key, "ec2:DescribeInstances:standard");
        let empty = ec2(
            "DescribeInstances",
            "Action=DescribeInstances&Filter.1.Name=instance-id&Filter.1.Value.1=",
        );
        assert_eq!(empty.key, "ec2:DescribeInstances:standard");
    }

    #[test]
    fn dry_run_uses_the_standard_bucket_and_mutations_the_other_one() {
        let dry = ec2("DescribeInstances", "Action=DescribeInstances&DryRun=true");
        assert_eq!(dry.key, "ec2:DescribeInstances:standard");
        let run = ec2("RunInstances", "Action=RunInstances");
        assert_eq!((run.capacity, run.rate), (100.0, 50.0));
    }

    #[test]
    fn aws_defaults_match_the_published_figures() {
        let logs = aws_class("logs", "DescribeLogGroups", b"");
        assert_eq!((logs.capacity, logs.rate), (10.0, 10.0));
        let ssm = aws_class("ssm", "DescribeParameters", b"");
        assert_eq!((ssm.capacity, ssm.rate), (10.0, 10.0));
        let raised = Throttles::new(true, &["ssm:DescribeParameters=100/100".into()]).unwrap();
        let ssm = raised.class_for("ssm", "DescribeParameters", b"").unwrap();
        assert_eq!((ssm.capacity, ssm.rate), (100.0, 100.0));
        let lambda = aws_class("lambda", "ListFunctions", b"");
        assert_eq!((lambda.capacity, lambda.rate), (15.0, 15.0));
        assert_eq!(lambda.key, aws_class("lambda", "GetFunction", b"").key);
        let other = aws_class("iam", "ListRoles", b"");
        assert_eq!((other.capacity, other.rate), (100.0, 50.0));
    }

    #[test]
    fn overrides_win_over_the_model_and_match_names_loosely() {
        let t = Throttles::new(
            true,
            &["route-53=5/1".into(), "EC2:describe-vpcs=2/1".into()],
        )
        .unwrap();
        let vpcs = t.class_for("ec2", "DescribeVpcs", b"").unwrap();
        assert_eq!((vpcs.capacity, vpcs.rate), (2.0, 1.0));
        let subnets = t.class_for("ec2", "DescribeSubnets", b"").unwrap();
        assert_eq!(subnets.key, "ec2:DescribeSubnets:standard");
        let r53 = t.class_for("route_53", "ListHostedZones", b"").unwrap();
        assert_eq!((r53.capacity, r53.rate), (5.0, 1.0));
        let only_overrides = Throttles::new(false, &["logs=3/1".into()]).unwrap();
        assert!(only_overrides.class_for("iam", "ListRoles", b"").is_none());
    }

    #[test]
    fn bad_overrides_are_refused() {
        for bad in [
            "ec2",
            "ec2=5",
            "ec2=0/1",
            "ec2=5/0",
            "ec2:=5/1",
            ":Op=5/1",
            "ec2=x/1",
            "ec2=18446744073709551616/1",
            "ec2=0.5/1",
            "ec2=NaN/1",
            "ec2=inf/1",
            "ec2=1/inf",
        ] {
            assert!(parse_override(bad, 0).is_err(), "{bad} should be refused");
        }
        assert!(parse_override("ec2:DescribeInstances=50/10", 0).is_ok());
        assert!(parse_override("ec2=9007199254740992/1", 0).is_ok());
        assert!(parse_override("ec2=9007199254740994/1", 0).is_err());
        let capacity_error = parse_override("ec2=9007199254740994/1", 0).unwrap_err();
        assert!(capacity_error.contains("9007199254740992"));
        let rate_error = parse_override("ec2=1/inf", 0).unwrap_err();
        assert!(rate_error.contains("R must be finite"));
    }

    #[test]
    fn limited_counts_per_scope_and_class() {
        let t = Throttles::new(true, &[]).unwrap();
        let body = b"Action=DescribeVolumes";
        let now = Duration::ZERO;
        let admitted = (0..60)
            .filter(|_| !t.limited_at("ec2", "us-east-1", "DescribeVolumes", body, now))
            .count();
        assert_eq!(admitted, 50, "unfiltered burst is 50");
        assert!(
            !t.limited_at("ec2", "eu-west-1", "DescribeVolumes", body, now),
            "regions have their own buckets"
        );
        t.record_throttled("ec2", "us-east-1");
        let snap = t.snapshot();
        assert_eq!(snap["throttled_by_scope"]["ec2/us-east-1"], 1);
        assert_eq!(
            snap["buckets"]["ec2/us-east-1/ec2:DescribeVolumes:unfiltered"]["throttled"],
            10
        );
        assert_eq!(
            snap["buckets"]["ec2/us-east-1/ec2:DescribeVolumes:unfiltered"]["admitted"],
            50
        );
    }

    #[test]
    fn connections_share_the_same_service_region_class_bucket() {
        let t = Throttles::new(false, &["ec2:DescribeVolumes=2/1".into()]).unwrap();
        let body = b"Action=DescribeVolumes";
        assert!(!t.limited_at("ec2", "us-east-1", "DescribeVolumes", body, Duration::ZERO));
        assert!(!t.limited_at("ec2", "us-east-1", "DescribeVolumes", body, Duration::ZERO));
        assert!(t.limited_at("ec2", "us-east-1", "DescribeVolumes", body, Duration::ZERO));
        assert!(!t.limited_at("ec2", "eu-west-1", "DescribeVolumes", body, Duration::ZERO));
    }

    #[test]
    fn disabled_throttle_never_limits() {
        let t = Throttles::new(false, &[]).unwrap();
        assert!(!t.enabled());
        assert!(!t.limited_at("ec2", "us-east-1", "DescribeVolumes", b"", Duration::ZERO));
    }
}
