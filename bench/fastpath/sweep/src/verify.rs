//! Checks that a name-split listing returned what its shard asked for. The shard plan assumes
//! three things of the service:
//!
//! - order: CloudWatch Logs documents that its results are ASCII-sorted by name, so every page
//!   of a Logs shard, and every page across a chain, must be strictly ascending by bytes;
//! - match: every row's name must match the filter that listed it, by bytes. A service that
//!   matches case-insensitively, for example, would return names outside their leaf and make
//!   two leaves list the same name;
//! - uniqueness: a bounded sweep-wide budget supports duplicate checks across each scope.
//!
//! A violated assumption fails the shard with a code that names it. The scope then keeps its
//! previous rows through the same rule as any failed chain. When hash storage fills, a scope
//! reports that duplicate checking is incomplete and continues matching and order validation.

use fastpath::copy::visit_field;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// A page's names are not strictly ascending, or a chain's names fall below its last page.
pub const ORDER: &str = "ShardOrderViolation";
/// A row's name does not match the shard that listed it.
pub const MISMATCH: &str = "ShardMismatch";
/// A name is listed twice in one scope.
pub const DUPLICATE: &str = "ShardDuplicate";
/// A page's name column does not decode.
pub const MALFORMED: &str = "MalformedResponse";
// The only ordered name listing is DescribeLogGroups. LogGroupName's modeled
// alphabet is ASCII and its length is 1..=512.
const MAX_ORDERED_NAME_BYTES: usize = 512;

pub struct VerifierBudget {
    used: AtomicUsize,
    limit: usize,
}
impl VerifierBudget {
    pub fn new(limit: usize) -> Self {
        Self {
            used: AtomicUsize::new(0),
            limit,
        }
    }
    fn reserve(&self) -> bool {
        let mut used = self.used.load(Ordering::Relaxed);
        loop {
            if used >= self.limit {
                return false;
            }
            match self.used.compare_exchange_weak(
                used,
                used + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return true,
                Err(current) => used = current,
            }
        }
    }
    fn release(&self, count: usize) {
        if count != 0 {
            self.used.fetch_sub(count, Ordering::Relaxed);
        }
    }
    #[cfg(test)]
    fn used(&self) -> usize {
        self.used.load(Ordering::Relaxed)
    }
}

/// What a shard's rows must match, by bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Matcher {
    /// The name starts with this prefix (a leaf of the name tree).
    Prefix(Vec<u8>),
    /// The name starts with one of these values (SSM `BeginsWith`).
    BeginsWith(Arc<[String]>),
    /// The name equals one of these values (SSM `Equals`).
    Equals(Arc<[String]>),
    /// The service filters by this prefix and returns the first name under it. Only the name
    /// equal to the prefix is kept, so the other names must still start with it.
    Exact(Vec<u8>),
}

impl Matcher {
    /// Whether the service's filter for this shard may return `name`.
    fn admits(&self, name: &[u8]) -> bool {
        match self {
            Matcher::Prefix(p) | Matcher::Exact(p) => name.starts_with(p),
            Matcher::BeginsWith(values) => values.iter().any(|v| name.starts_with(v.as_bytes())),
            Matcher::Equals(values) => values.iter().any(|v| name == v.as_bytes()),
        }
    }

    /// Whether the shard keeps a row with this name. Only an exact-name shard drops rows.
    fn keeps(&self, name: &[u8]) -> bool {
        match self {
            Matcher::Exact(p) => name == p.as_slice(),
            _ => true,
        }
    }
}

/// The name hashes of one scope, shared by the scope's shards.
pub struct ScopeNames {
    names: Mutex<HashSet<u128>>,
    budget: Option<Arc<VerifierBudget>>,
    dedup_disabled: AtomicBool,
}

impl Default for ScopeNames {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ScopeNames {
    pub fn new(budget: Option<Arc<VerifierBudget>>) -> Self {
        Self {
            names: Mutex::new(HashSet::new()),
            budget,
            dedup_disabled: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<u128>> {
        // A poisoned lock still holds plain hashes; keep using it.
        self.names
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn reserve(&self) -> bool {
        self.budget.as_ref().is_none_or(|budget| budget.reserve())
    }
    fn release(&self, count: usize) {
        if let Some(budget) = &self.budget {
            budget.release(count);
        }
    }
    fn disable_dedup(&self) {
        if !self.dedup_disabled.swap(true, Ordering::AcqRel) {
            eprintln!(
                "fastsweep: verifier hash budget exhausted; duplicate diagnostics disabled for one scope"
            );
        }
    }
    fn is_dedup_disabled(&self) -> bool {
        self.dedup_disabled.load(Ordering::Acquire)
    }
}

impl Drop for ScopeNames {
    fn drop(&mut self) {
        let names = self.names.get_mut().unwrap_or_else(|p| p.into_inner());
        let count = names.len();
        drop(std::mem::take(names));
        self.release(count);
    }
}

/// The verification of one shard chain.
#[derive(Clone)]
pub struct Verify {
    /// Field of the name column, prefix columns included.
    field: usize,
    matcher: Matcher,
    /// Whether the service sorts this listing, so its order is checked.
    ordered: bool,
    scope: Arc<ScopeNames>,
}

/// What one chain has seen so far: the last name (for order across pages) and the hashes of
/// the kept names.
#[derive(Default)]
pub struct Seen {
    last: Vec<u8>,
    hashes: Vec<u128>,
    scope: Option<Arc<ScopeNames>>,
    reserved: usize,
}

impl Drop for Seen {
    fn drop(&mut self) {
        self.discard_hashes();
    }
}

impl Seen {
    fn discard_hashes(&mut self) {
        drop(mem::take(&mut self.hashes));
        if let Some(scope) = self.scope.take() {
            scope.release(mem::take(&mut self.reserved));
        }
    }
}

impl Verify {
    pub fn new(field: usize, matcher: Matcher, ordered: bool, scope: Arc<ScopeNames>) -> Self {
        Self {
            field,
            matcher,
            ordered,
            scope,
        }
    }

    /// Checks the rows of one page (tuples only, as a span of a buffer). `Err` names the first
    /// assumption the page breaks. A passing page's kept names are recorded in `seen`.
    pub fn check_page(&self, tuples: &[u8], seen: &mut Seen) -> Result<(), &'static str> {
        let mut failure: Option<&'static str> = None;
        let visited = visit_field(tuples, self.field, |name| {
            if !self.matcher.admits(name) {
                failure = Some(MISMATCH);
                return false;
            }
            if self.ordered && name.len() > MAX_ORDERED_NAME_BYTES {
                failure = Some(MALFORMED);
                return false;
            }
            // A name is never empty, so an empty `last` means no name has been seen yet.
            if self.ordered && !seen.last.is_empty() && name <= seen.last.as_slice() {
                failure = Some(ORDER);
                return false;
            }
            if self.matcher.keeps(name) && !self.scope.is_dedup_disabled() {
                if self.scope.reserve() {
                    seen.scope.get_or_insert_with(|| self.scope.clone());
                    seen.reserved += 1;
                    seen.hashes.push(name_hash(name));
                } else {
                    self.scope.disable_dedup();
                }
            }
            if self.ordered {
                seen.last.clear();
                seen.last.extend_from_slice(name);
            }
            true
        });
        match (failure, visited) {
            (Some(code), _) => Err(code),
            (None, Ok(true)) => Ok(()),
            (None, Ok(false)) => Err(MISMATCH),
            (None, Err(_)) => Err(MALFORMED),
        }
    }

    /// Checks the kept names from a completed chain against each other and the other
    /// chains, while the scope has enough hash credits.
    pub fn settle(&self, seen: &mut Seen) -> Result<(), &'static str> {
        if self.scope.is_dedup_disabled() {
            seen.discard_hashes();
            return Ok(());
        }
        seen.hashes.sort_unstable();
        if seen.hashes.windows(2).any(|w| w[0] == w[1]) {
            return Err(DUPLICATE);
        }
        let mut names = self.scope.lock();
        if self.scope.is_dedup_disabled() {
            seen.discard_hashes();
            return Ok(());
        }
        if seen.hashes.iter().any(|hash| names.contains(hash)) {
            return Err(DUPLICATE);
        }
        names.extend(mem::take(&mut seen.hashes));
        // The scope now owns the allocated hashes and their credits.
        seen.reserved = 0;
        seen.scope = None;
        Ok(())
    }
}

/// A 128-bit hash of a name from two fixed-key hashers. Equal names always hash equal, so a
/// repeated name is always caught; two different names rarely collide, and a collision only
/// fails a scope loudly.
pub fn name_hash(name: &[u8]) -> u128 {
    let mut high = DefaultHasher::new();
    name.hash(&mut high);
    let mut low = DefaultHasher::new();
    0xA5_u8.hash(&mut low);
    name.hash(&mut low);
    (u128::from(high.finish()) << 64) | u128::from(low.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tuples of two fields, `(id, name)`; a `None` name is NULL.
    fn rows(names: &[Option<&[u8]>]) -> Vec<u8> {
        let mut out = Vec::new();
        for name in names {
            out.extend_from_slice(&2_i16.to_be_bytes());
            out.extend_from_slice(&1_i32.to_be_bytes());
            out.push(b'x');
            match name {
                None => out.extend_from_slice(&(-1_i32).to_be_bytes()),
                Some(n) => {
                    out.extend_from_slice(&(n.len() as i32).to_be_bytes());
                    out.extend_from_slice(n);
                }
            }
        }
        out
    }

    fn verify(matcher: Matcher, ordered: bool) -> Verify {
        Verify::new(1, matcher, ordered, Arc::default())
    }

    fn prefix(p: &str) -> Matcher {
        Matcher::Prefix(p.as_bytes().to_vec())
    }

    #[test]
    fn ascending_names_under_the_prefix_pass_across_pages() {
        let v = verify(prefix("/aws/la"), true);
        let mut seen = Seen::default();
        v.check_page(
            &rows(&[Some(b"/aws/lambda/a"), Some(b"/aws/lambda/b")]),
            &mut seen,
        )
        .expect("ascending");
        v.check_page(&rows(&[Some(b"/aws/lambda/c")]), &mut seen)
            .expect("ascending across pages");
        assert_eq!(seen.hashes.len(), 3);
        v.settle(&mut seen).expect("distinct");
    }

    #[test]
    fn a_repeated_or_descending_name_breaks_the_order() {
        let v = verify(prefix("/aws/la"), true);
        let mut seen = Seen::default();
        assert_eq!(
            v.check_page(
                &rows(&[Some(b"/aws/lambda/b"), Some(b"/aws/lambda/a")]),
                &mut seen
            ),
            Err(ORDER)
        );
        let mut seen = Seen::default();
        assert_eq!(
            v.check_page(
                &rows(&[Some(b"/aws/lambda/a"), Some(b"/aws/lambda/a")]),
                &mut seen
            ),
            Err(ORDER),
            "strictly ascending"
        );
        let mut seen = Seen::default();
        v.check_page(&rows(&[Some(b"/aws/lambda/m")]), &mut seen)
            .expect("first page");
        assert_eq!(
            v.check_page(&rows(&[Some(b"/aws/lambda/b")]), &mut seen),
            Err(ORDER),
            "the order holds across the pages of one chain"
        );
    }

    #[test]
    fn verifier_budget_disables_only_duplicate_hashes_and_keeps_order_checks() {
        let scope = Arc::new(ScopeNames::new(Some(Arc::new(VerifierBudget::new(1)))));
        let verify = Verify::new(1, prefix("/aws/la"), true, scope);
        let mut seen = Seen::default();
        verify
            .check_page(
                &rows(&[Some(b"/aws/lambda/a"), Some(b"/aws/lambda/b")]),
                &mut seen,
            )
            .expect("hash exhaustion does not disable mandatory checks");
        assert_eq!(
            verify.check_page(&rows(&[Some(b"/aws/lambda/a")]), &mut seen),
            Err(ORDER)
        );
        verify.settle(&mut seen).expect("scope remains durable");
    }

    #[test]
    fn an_oversized_ordered_name_is_rejected_without_retaining_it() {
        let verify = verify(prefix("/"), true);
        let mut seen = Seen::default();
        let name = vec![b'/'; MAX_ORDERED_NAME_BYTES + 1];
        assert_eq!(
            verify.check_page(&rows(&[Some(&name)]), &mut seen),
            Err(MALFORMED)
        );
        assert!(seen.last.is_empty());
        assert!(seen.hashes.is_empty());
    }

    #[test]
    fn verifier_credits_are_shared_and_reusable_after_scope_drop() {
        let budget = Arc::new(VerifierBudget::new(1));
        let first = Arc::new(ScopeNames::new(Some(budget.clone())));
        let verify = Verify::new(1, prefix("/aws/la"), true, first.clone());
        let mut seen = Seen::default();
        verify
            .check_page(&rows(&[Some(b"/aws/lambda/a")]), &mut seen)
            .unwrap();
        verify.settle(&mut seen).unwrap();
        assert_eq!(seen.hashes.len(), 0);
        assert_eq!(budget.used(), 1);
        drop(verify);
        let second = Arc::new(ScopeNames::new(Some(budget.clone())));
        let verify_second = Verify::new(1, prefix("/aws/la"), true, second.clone());
        let mut second_seen = Seen::default();
        verify_second
            .check_page(&rows(&[Some(b"/aws/lambda/b")]), &mut second_seen)
            .unwrap();
        assert!(
            second.is_dedup_disabled(),
            "shared exhaustion is scope-local"
        );
        drop(verify_second);
        drop(second_seen);
        drop(second);
        drop(first);
        assert_eq!(budget.used(), 0);
        let third = Arc::new(ScopeNames::new(Some(budget.clone())));
        let verify_third = Verify::new(1, prefix("/aws/la"), true, third);
        let mut third_seen = Seen::default();
        verify_third
            .check_page(&rows(&[Some(b"/aws/lambda/c")]), &mut third_seen)
            .unwrap();
        assert_eq!(third_seen.hashes.len(), 1);
        assert!(!verify_third.scope.is_dedup_disabled());
        assert_eq!(budget.used(), 1);
        drop(third_seen);
        drop(verify_third);
        assert_eq!(budget.used(), 0);
    }

    #[test]
    fn unordered_listings_are_not_checked_for_order() {
        let v = verify(prefix("/app/"), false);
        let mut seen = Seen::default();
        v.check_page(&rows(&[Some(b"/app/z"), Some(b"/app/a")]), &mut seen)
            .expect("SSM does not promise an order");
    }

    #[test]
    fn a_name_outside_its_prefix_is_a_mismatch_including_a_case_variant() {
        let v = verify(prefix("/aws/lambda/"), true);
        let mut seen = Seen::default();
        assert_eq!(
            v.check_page(&rows(&[Some(b"/AWS/lambda/a")]), &mut seen),
            Err(MISMATCH),
            "case-insensitive matches are not this prefix"
        );
        assert_eq!(
            v.check_page(&rows(&[None]), &mut Seen::default()),
            Err(MISMATCH),
            "a NULL name matches nothing"
        );
    }

    #[test]
    fn begins_with_and_equals_match_by_their_values() {
        let begins = verify(
            Matcher::BeginsWith(vec!["/app/".to_owned(), "tools-".to_owned()].into()),
            false,
        );
        begins
            .check_page(
                &rows(&[Some(b"tools-1"), Some(b"/app/x")]),
                &mut Seen::default(),
            )
            .expect("each name starts with a value");
        assert_eq!(
            begins.check_page(&rows(&[Some(b"/apps/x")]), &mut Seen::default()),
            Err(MISMATCH)
        );
        let equals = verify(Matcher::Equals(vec!["/app/".to_owned()].into()), false);
        equals
            .check_page(&rows(&[Some(b"/app/")]), &mut Seen::default())
            .expect("equal");
        assert_eq!(
            equals.check_page(&rows(&[Some(b"/app/x")]), &mut Seen::default()),
            Err(MISMATCH),
            "Equals is not a prefix"
        );
    }

    #[test]
    fn an_exact_shard_keeps_only_its_name_and_requires_the_prefix_of_the_rest() {
        let v = verify(Matcher::Exact(b"/aws/lambda/".to_vec()), true);
        let mut seen = Seen::default();
        // The page holds the exact name, or the next name under the prefix.
        v.check_page(&rows(&[Some(b"/aws/lambda/")]), &mut seen)
            .expect("exact");
        assert_eq!(seen.hashes.len(), 1);
        let mut seen = Seen::default();
        v.check_page(&rows(&[Some(b"/aws/lambda/x")]), &mut seen)
            .expect("a later name under the prefix is not kept, and is not a mismatch");
        assert!(
            seen.hashes.is_empty(),
            "rows other than the exact name are not recorded"
        );
        assert_eq!(
            v.check_page(&rows(&[Some(b"/other")]), &mut Seen::default()),
            Err(MISMATCH)
        );
    }

    #[test]
    fn a_name_twice_in_one_chain_fails_at_settle() {
        let v = verify(prefix("/aws/la"), false);
        let mut seen = Seen::default();
        v.check_page(&rows(&[Some(b"/aws/lambda/a")]), &mut seen)
            .expect("first");
        v.check_page(&rows(&[Some(b"/aws/lambda/a")]), &mut seen)
            .expect("repeat is seen");
        assert_eq!(v.settle(&mut seen), Err(DUPLICATE));
    }

    #[test]
    fn a_name_listed_by_two_shards_of_one_scope_fails_the_second() {
        let scope: Arc<ScopeNames> = Arc::default();
        let first = Verify::new(1, prefix("/aws/la"), true, scope.clone());
        let second = Verify::new(1, prefix("/aws/la"), true, scope);
        let mut a = Seen::default();
        first
            .check_page(&rows(&[Some(b"/aws/lambda/a")]), &mut a)
            .expect("ascending");
        first.settle(&mut a).expect("first shard settles");
        let mut b = Seen::default();
        second
            .check_page(
                &rows(&[Some(b"/aws/lambda/a"), Some(b"/aws/lambda/b")]),
                &mut b,
            )
            .expect("ascending");
        assert_eq!(second.settle(&mut b), Err(DUPLICATE));
    }

    #[test]
    fn a_page_that_does_not_decode_is_malformed() {
        let v = verify(prefix("/aws"), false);
        let mut seen = Seen::default();
        let mut data = rows(&[Some(b"/aws/a")]);
        data.pop();
        assert_eq!(v.check_page(&data, &mut seen), Err(MALFORMED));
    }

    #[test]
    fn name_hashes_are_stable_and_separate_names() {
        assert_eq!(name_hash(b"/aws/a"), name_hash(b"/aws/a"));
        assert_ne!(name_hash(b"/aws/a"), name_hash(b"/aws/b"));
        assert_ne!(name_hash(b""), name_hash(b"a"));
    }
}
