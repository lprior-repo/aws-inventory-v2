fact_codes! {
    pub const MAX_RULE_ID_BYTES: usize = 256;
    pub const MAX_RULE_VERSION_BYTES: usize = 64;
    pub const MAX_SUBJECT_KEY_BYTES: usize = 256;
    pub const MAX_EVIDENCE_SOURCE_BYTES: usize = 128;
    pub const MAX_SCOPE_ID_BYTES: usize = 128;
    pub const MAX_PROVENANCE_SOURCES: usize = 8;
    pub const STABLE_ID_BYTES: usize = 32;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StableId([u8; STABLE_ID_BYTES]);

impl StableId {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; STABLE_ID_BYTES] {
        &self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObservationKey {
    pub(crate) stable_id: [u8; STABLE_ID_BYTES],
    pub(crate) period: u64,
}

impl ObservationKey {
    #[must_use]
    pub fn stable_id(&self) -> StableId {
        StableId(self.stable_id)
    }

    #[must_use]
    pub fn period(&self) -> u64 {
        self.period
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn observation_key_fields(key: ObservationKey) -> ([u8; STABLE_ID_BYTES], u64) {
        (key.stable_id, key.period)
    }

    pub fn observation_key_from_parts(stable_id: [u8; STABLE_ID_BYTES], period: u64) -> (result: ObservationKey)
        ensures
            observation_key_fields(result) == (stable_id, period),
    {
        proof {
            reveal(observation_key_fields);
        }
        ObservationKey { stable_id, period }
    }
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == (observation_key_fields(left) == observation_key_fields(right)),
))]
#[must_use]
pub fn observation_keys_match(left: ObservationKey, right: ObservationKey) -> bool {
    observation_key_eq(
        same_bytes(&left.stable_id, &right.stable_id),
        left.period,
        right.period,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eligibility {
    Eligible,
    DefaultResource,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeId {
    pub(crate) bytes: [u8; MAX_SCOPE_ID_BYTES],
    pub(crate) len: u16,
}

impl ScopeId {
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        prefix(&self.bytes, usize::from(self.len))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceScope {
    Known(ScopeId),
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceContext {
    pub(crate) eligibility: Eligibility,
    pub(crate) scope: ResourceScope,
}

impl EvidenceContext {
    #[must_use]
    pub fn unknown_scope(eligibility: Eligibility) -> Self {
        Self {
            eligibility,
            scope: ResourceScope::Unknown,
        }
    }

    #[must_use]
    pub fn eligibility(&self) -> Eligibility {
        self.eligibility
    }

    #[must_use]
    pub fn scope(&self) -> ResourceScope {
        self.scope
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EvidenceReference([u8; STABLE_ID_BYTES]);

impl EvidenceReference {
    #[must_use]
    pub fn from_bytes(bytes: [u8; STABLE_ID_BYTES]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8; STABLE_ID_BYTES] {
        &self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy)]
pub struct EvidenceProvenance {
    pub(crate) source: [u8; MAX_EVIDENCE_SOURCE_BYTES],
    pub(crate) source_len: u16,
    pub(crate) evidence_reference: EvidenceReference,
    pub(crate) observation: SnapshotEnvelope,
}

impl EvidenceProvenance {
    #[cfg_attr(inventory_verus, verus_spec(source => ensures source@ == self.source_model(),))]
    #[must_use]
    pub fn source(&self) -> &[u8] {
        prefix(&self.source, usize::from(self.source_len))
    }

    #[must_use]
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.evidence_reference
    }

    #[cfg_attr(inventory_verus, verus_spec(context => ensures *context == self.context_model(),))]
    #[must_use]
    pub fn context(&self) -> &EvidenceContext {
        &self.observation.0.context
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures *result == self.observation_model(),))]
    #[must_use]
    pub fn observation(&self) -> &SnapshotEnvelope {
        &self.observation
    }

    #[cfg_attr(inventory_verus, verus_spec(same => ensures same == (*self == *other),))]
    pub(crate) fn exactly_matches(&self, other: &Self) -> bool {
        self.source_len == other.source_len
            && snapshots_match(&self.observation, &other.observation)
            && same_bytes(&self.evidence_reference.0, &other.evidence_reference.0)
            && same_bytes(&self.source, &other.source)
    }
}

impl PartialEq for EvidenceProvenance {
    fn eq(&self, other: &Self) -> bool {
        self.exactly_matches(other)
    }
}

impl Eq for EvidenceProvenance {}

#[cfg_attr(inventory_verus, verus_spec(found => ensures
    found == (exists|i: int| 0 <= i < retained@.len() && #[trigger] retained@[i] == *incoming),
))]
fn retains_exact(retained: &[EvidenceProvenance], incoming: &EvidenceProvenance) -> bool {
    let len = retained.len();
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= len, len == retained@.len(),
            forall|i: int| 0 <= i < index ==> #[trigger] retained@[i] != *incoming,
        decreases len - index,
    ))]
    while index < len {
        let Some(prior) = retained.get(index) else {
            return false;
        };
        if prior.exactly_matches(incoming) {
            #[cfg(inventory_verus)]
            proof! { assert(retained@[index as int] == *incoming); }
            return true;
        }
        index = index.saturating_add(1);
    }
    false
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope(pub(crate) Evidence<EvidenceContext>);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotEnvelope(pub(crate) Evidence<EvidenceContext>);

#[cfg(inventory_verus)]
verus! {
    impl EvidenceProvenance {
        pub closed spec fn source_model(&self) -> Seq<u8> {
            active_prefix(self.source@, self.source_len as int)
        }

        pub closed spec fn context_model(&self) -> EvidenceContext {
            self.observation.0.context
        }

        pub closed spec fn observation_model(&self) -> SnapshotEnvelope {
            self.observation
        }
    }

    impl SnapshotEnvelope {
        pub closed spec fn observed_at_model(&self) -> u64 {
            self.0.observed_at_ms
        }

        pub closed spec fn amount_basis_model(&self) -> AmountBasis {
            self.0.amount_basis
        }
    }
}

macro_rules! envelope_accessors {
    ($envelope:ty) => {
        impl $envelope {
            pub fn coverage_class(&self) -> CoverageClass {
                self.0.coverage_class
            }

            pub fn reason_code(&self) -> ReasonCode {
                self.0.reason_code
            }

            pub fn context(&self) -> EvidenceContext {
                self.0.context
            }

            pub fn next_action(&self) -> NextAction {
                if self.context().eligibility() != Eligibility::Eligible {
                    return NextAction::ReviewEligibility;
                }
                if matches!(self.context().scope(), ResourceScope::Unknown) {
                    return NextAction::ResolveScope;
                }
                next_action(
                    self.coverage_class(),
                    self.reason_code(),
                    self.amount_basis(),
                )
            }

            pub fn confidence_permille(&self) -> u16 {
                self.0.confidence_permille
            }

            pub fn amount_basis_code(&self) -> u8 {
                amount_basis_code(self.amount_basis())
            }

            pub fn estimate_is_absent(&self) -> bool {
                estimate_is_absent(self.amount_basis())
            }

            pub fn estimate_is_known_zero(&self) -> bool {
                estimate_is_known_zero(self.amount_basis())
            }

            pub fn coverage_rank(self) -> u8 {
                coverage_rank(self.coverage_class())
            }
        }
    };
}

envelope_accessors!(Envelope);
envelope_accessors!(SnapshotEnvelope);

impl Envelope {
    #[must_use]
    pub fn observed_at_ms(&self) -> u64 {
        self.0.observed_at_ms
    }

    #[must_use]
    pub fn amount_basis(&self) -> AmountBasis {
        self.0.amount_basis
    }
}

impl SnapshotEnvelope {
    #[cfg_attr(inventory_verus, verus_spec(time => ensures time == self.observed_at_model(),))]
    #[must_use]
    pub fn observed_at_ms(&self) -> u64 {
        self.0.observed_at_ms
    }

    #[cfg_attr(inventory_verus, verus_spec(basis => ensures basis == self.amount_basis_model(),))]
    #[must_use]
    pub fn amount_basis(&self) -> AmountBasis {
        self.0.amount_basis
    }
}

impl PartialEq<Envelope> for SnapshotEnvelope {
    fn eq(&self, other: &Envelope) -> bool {
        self.0 == other.0
    }
}

impl PartialEq<SnapshotEnvelope> for Envelope {
    fn eq(&self, other: &SnapshotEnvelope) -> bool {
        self.0 == other.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy)]
pub struct Finding {
    pub(crate) rule_id: [u8; MAX_RULE_ID_BYTES],
    pub(crate) rule_id_len: u16,
    pub(crate) rule_version: [u8; MAX_RULE_VERSION_BYTES],
    pub(crate) rule_version_len: u16,
    pub(crate) subject_key: [u8; MAX_SUBJECT_KEY_BYTES],
    pub(crate) subject_key_len: u16,
    pub(crate) stable_id: [u8; STABLE_ID_BYTES],
    pub(crate) identity_id: [u8; STABLE_ID_BYTES],
    pub(crate) period: u64,
    pub(crate) envelope: SnapshotEnvelope,
    pub(crate) provenance: [EvidenceProvenance; MAX_PROVENANCE_SOURCES],
    pub(crate) provenance_len: u8,
    pub(crate) revoked_through: Option<u64>,
}

impl PartialEq for Finding {
    fn eq(&self, other: &Self) -> bool {
        self.period == other.period
            && self.identity_id == other.identity_id
            && self.stable_id == other.stable_id
            && self.revoked_through == other.revoked_through
            && self.envelope == other.envelope
            && self.rule_id() == other.rule_id()
            && self.rule_version() == other.rule_version()
            && self.subject_key() == other.subject_key()
            && self.provenance() == other.provenance()
    }
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn finding_key(entry: Finding) -> (u64, Seq<u8>, Seq<u8>, Seq<u8>) {
        (entry.period, active_prefix(entry.rule_id@, entry.rule_id_len as int),
         active_prefix(entry.rule_version@, entry.rule_version_len as int),
         active_prefix(entry.subject_key@, entry.subject_key_len as int))
    }

    impl Finding {
        pub closed spec fn provenance_model(&self) -> Seq<EvidenceProvenance> {
            active_prefix(self.provenance@, self.provenance_len as int)
        }

        pub closed spec fn selected_provenance_model(&self) -> EvidenceProvenance {
            self.provenance@[0]
        }

        pub closed spec fn envelope_model(&self) -> SnapshotEnvelope {
            self.envelope
        }

        pub closed spec fn observation_key_model(&self) -> ObservationKey {
            ObservationKey { stable_id: self.identity_id, period: self.period }
        }
    }

    spec fn active_prefix<T>(items: Seq<T>, len: int) -> Seq<T> {
        if 0 <= len <= items.len() { items.subrange(0, len) } else { Seq::empty() }
    }
}

impl Finding {
    #[cfg_attr(inventory_verus, verus_spec(field => ensures field@ == finding_key(*self).1,))]
    #[must_use]
    pub fn rule_id(&self) -> &[u8] {
        prefix(&self.rule_id, usize::from(self.rule_id_len))
    }

    #[cfg_attr(inventory_verus, verus_spec(field => ensures field@ == finding_key(*self).2,))]
    #[must_use]
    pub fn rule_version(&self) -> &[u8] {
        prefix(&self.rule_version, usize::from(self.rule_version_len))
    }

    #[cfg_attr(inventory_verus, verus_spec(field => ensures field@ == finding_key(*self).3,))]
    #[must_use]
    pub fn subject_key(&self) -> &[u8] {
        prefix(&self.subject_key, usize::from(self.subject_key_len))
    }

    #[must_use]
    pub fn evidence_source(&self) -> &[u8] {
        self.selected_provenance().source()
    }

    #[cfg_attr(inventory_verus, verus_spec(selected => ensures
        *selected == self.selected_provenance_model(),
    ))]
    #[must_use]
    pub fn selected_provenance(&self) -> &EvidenceProvenance {
        &self.provenance[0]
    }

    #[must_use]
    pub fn selected_context(&self) -> EvidenceContext {
        *self.selected_provenance().context()
    }

    #[cfg_attr(inventory_verus, verus_spec(retained => ensures retained@ == self.provenance_model(),))]
    #[must_use]
    pub fn provenance(&self) -> &[EvidenceProvenance] {
        prefix(&self.provenance, usize::from(self.provenance_len))
    }

    #[must_use]
    pub fn stable_id(&self) -> StableId {
        StableId(self.stable_id)
    }

    #[cfg_attr(inventory_verus, verus_spec(period => ensures period == finding_key(*self).0,))]
    #[must_use]
    pub fn period(&self) -> u64 {
        self.period
    }

    #[cfg_attr(inventory_verus, verus_spec(envelope => ensures *envelope == self.envelope_model(),))]
    #[must_use]
    pub fn envelope(&self) -> &SnapshotEnvelope {
        &self.envelope
    }

    #[cfg_attr(inventory_verus, verus_spec(key => ensures key == self.observation_key_model(),))]
    #[must_use]
    pub fn observation_key(&self) -> ObservationKey {
        ObservationKey {
            stable_id: self.identity_id,
            period: self.period,
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == active_prefix(items@, len as int),))]
fn prefix<T>(items: &[T], len: usize) -> &[T] {
    match items.get(..len) {
        Some(prefix) => prefix,
        None => {
            let empty: &[T] = &[];
            #[cfg(inventory_verus)]
            proof! { assert(empty@ =~= Seq::<T>::empty()); }
            empty
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (*left == *right),))]
fn same_bytes<const N: usize>(left: &[u8; N], right: &[u8; N]) -> bool {
    let same = left.eq(right);
    #[cfg(inventory_verus)]
    proof! { assert(same == (*left =~= *right)); }
    same
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (*left == *right),))]
fn snapshots_match(left: &SnapshotEnvelope, right: &SnapshotEnvelope) -> bool {
    let (inner_left, inner_right) = (&left.0, &right.0);
    inner_left.observed_at_ms == inner_right.observed_at_ms
        && inner_left.confidence_permille == inner_right.confidence_permille
        && coverage_rank(inner_left.coverage_class) == coverage_rank(inner_right.coverage_class)
        && same_reason(inner_left.reason_code, inner_right.reason_code)
        && bases_match(inner_left.amount_basis, inner_right.amount_basis)
        && contexts_match(&inner_left.context, &inner_right.context)
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (left == right),))]
fn bases_match(left: AmountBasis, right: AmountBasis) -> bool {
    match (left, right) {
        (AmountBasis::Absent, AmountBasis::Absent)
        | (AmountBasis::KnownZero, AmountBasis::KnownZero) => true,
        (AmountBasis::Gross { usd_micros: a }, AmountBasis::Gross { usd_micros: b })
        | (
            AmountBasis::Incremental { usd_micros: a },
            AmountBasis::Incremental { usd_micros: b },
        )
        | (AmountBasis::Uncertain { usd_micros: a }, AmountBasis::Uncertain { usd_micros: b }) => {
            a == b
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (*left == *right),))]
fn contexts_match(left: &EvidenceContext, right: &EvidenceContext) -> bool {
    matches!(
        (left.eligibility, right.eligibility),
        (Eligibility::Eligible, Eligibility::Eligible)
            | (Eligibility::DefaultResource, Eligibility::DefaultResource)
            | (Eligibility::Unknown, Eligibility::Unknown)
    ) && match (&left.scope, &right.scope) {
        (ResourceScope::Unknown, ResourceScope::Unknown) => true,
        (ResourceScope::Known(a), ResourceScope::Known(b)) => {
            a.len == b.len && same_bytes(&a.bytes, &b.bytes)
        }
        _ => false,
    }
}
