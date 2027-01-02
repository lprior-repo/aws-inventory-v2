#[cfg_attr(
    flux,
    flux::sig(fn(digest_eq: bool, period_a: u64, period_b: u64) -> bool[digest_eq && period_a == period_b])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(observation_key_eq => ensures
        observation_key_eq <==> (digest_eq && period_a == period_b),
    )
)]
pub fn observation_key_eq(digest_eq: bool, period_a: u64, period_b: u64) -> bool {
    digest_eq && periods_match(period_a, period_b)
}

#[cfg_attr(flux, flux::sig(fn(left: u64, right: u64) -> bool[left == right]))]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left == right),))]
fn periods_match(left: u64, right: u64) -> bool {
    left == right
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(period: int))]
#[derive(Clone, Copy)]
pub struct Identity<'a> {
    pub rule: &'a [u8],
    pub version: &'a [u8],
    pub subject: &'a [u8],
    #[cfg_attr(flux, flux::field(u64[period]))]
    pub period: u64,
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> Identity<'a> {
        pub open spec fn key_view(&self) -> (u64, Seq<u8>, Seq<u8>, Seq<u8>) {
            (self.period, self.rule@, self.version@, self.subject@)
        }
    }

    pub open spec fn unique_finding_keys(entries: Seq<Finding>) -> bool {
        forall|i: int, j: int| #![trigger finding_key(entries[i]), finding_key(entries[j])]
            0 <= i < j < entries.len() ==> finding_key(entries[i]) != finding_key(entries[j])
    }
}

#[cfg_attr(inventory_verus, verus_spec(view => ensures view.key_view() == finding_key(*entry),))]
pub(crate) fn finding_identity(entry: &Finding) -> Identity<'_> {
    Identity {
        rule: entry.rule_id(),
        version: entry.rule_version(),
        subject: entry.subject_key(),
        period: entry.period(),
    }
}

#[cfg_attr(flux, flux::sig(fn(entries: &[Finding][@n], key: Identity) -> Option<usize{v: v < n}>))]
#[cfg_attr(inventory_verus, verus_spec(position => ensures
    match position {
        Some(index) => index < entries@.len()
            && finding_key(entries@[index as int]) == key.key_view()
            && (forall|i: int| 0 <= i < index ==>
                #[trigger] finding_key(entries@[i]) != key.key_view())
            && (unique_finding_keys(entries@) ==> forall|i: int|
                0 <= i < entries@.len() && i != index ==>
                    #[trigger] finding_key(entries@[i]) != key.key_view()),
        None => forall|i: int| 0 <= i < entries@.len() ==>
            #[trigger] finding_key(entries@[i]) != key.key_view(),
    },
    unique_finding_keys(entries@) ==> match position {
        Some(index) => forall|committed: Finding| #![trigger entries@.update(index as int, committed)]
            finding_key(committed) == key.key_view() ==>
                unique_finding_keys(entries@.update(index as int, committed)),
        None => forall|committed: Finding| #![trigger entries@.push(committed)]
            finding_key(committed) == key.key_view() ==> unique_finding_keys(entries@.push(committed)),
    },
))]
pub(crate) fn finding_position(entries: &[Finding], key: Identity<'_>) -> Option<usize> {
    let len = entries.len();
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= len,
            len == entries@.len(),
            forall|i: int| 0 <= i < index ==>
                #[trigger] finding_key(entries@[i]) != key.key_view(),
        decreases len - index,
    ))]
    while index < len {
        let entry = entries.get(index)?;
        let candidate = finding_identity(entry);
        #[cfg(inventory_verus)]
        proof! { assert(candidate.key_view() == finding_key(entries@[index as int])); }
        if finding_matches(candidate, key) {
            #[cfg(inventory_verus)]
            proof! { preserve_finding_keys(entries@, key.key_view(), Some(index)); }
            return Some(index);
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { preserve_finding_keys(entries@, key.key_view(), None); }
    None
}

#[cfg(inventory_verus)]
verus! {
    proof fn preserve_finding_keys(
        entries: Seq<Finding>,
        key: (u64, Seq<u8>, Seq<u8>, Seq<u8>),
        position: Option<usize>,
    )
        requires
            match position {
                Some(index) => index < entries.len() && finding_key(entries[index as int]) == key,
                None => forall|i: int| 0 <= i < entries.len() ==> #[trigger] finding_key(entries[i]) != key,
            },
        ensures
            unique_finding_keys(entries) ==> match position {
                Some(index) => forall|committed: Finding| #![trigger entries.update(index as int, committed)]
                    finding_key(committed) == key ==> unique_finding_keys(entries.update(index as int, committed)),
                None => forall|committed: Finding| #![trigger entries.push(committed)]
                    finding_key(committed) == key ==> unique_finding_keys(entries.push(committed)),
            },
            unique_finding_keys(entries) ==> match position {
                Some(index) => forall|i: int| 0 <= i < entries.len() && i != index ==>
                    #[trigger] finding_key(entries[i]) != key,
                None => true,
            },
    {
        if !unique_finding_keys(entries) {
            return;
        }
        match position {
            Some(index) => {
                let at = index as int;
                assert forall|i: int| 0 <= i < entries.len() && i != at
                    implies #[trigger] finding_key(entries[i]) != key by {
                    assert(finding_key(entries[at]) == key);
                    if i < at {
                        assert(finding_key(entries[i]) != finding_key(entries[at]));
                    } else {
                        assert(finding_key(entries[at]) != finding_key(entries[i]));
                    }
                }
                assert forall|committed: Finding| #![trigger entries.update(at, committed)]
                    finding_key(committed) == key implies unique_finding_keys(entries.update(at, committed)) by {
                    let after = entries.update(at, committed);
                    assert forall|i: int, j: int| #![trigger finding_key(after[i]), finding_key(after[j])]
                        0 <= i < j < after.len() implies finding_key(after[i]) != finding_key(after[j]) by {
                        assert(finding_key(after[i]) == finding_key(entries[i]));
                        assert(finding_key(after[j]) == finding_key(entries[j]));
                        assert(finding_key(entries[i]) != finding_key(entries[j]));
                    }
                    assert(unique_finding_keys(after));
                }
            }
            None => {
                assert forall|committed: Finding| #![trigger entries.push(committed)]
                    finding_key(committed) == key implies unique_finding_keys(entries.push(committed)) by {
                    let after = entries.push(committed);
                    assert forall|i: int, j: int| #![trigger finding_key(after[i]), finding_key(after[j])]
                        0 <= i < j < after.len() implies finding_key(after[i]) != finding_key(after[j]) by {
                        assert(after[i] == entries[i]);
                        if j == entries.len() {
                            assert(after[j] == committed);
                            assert(finding_key(entries[i]) != key);
                        } else {
                            assert(after[j] == entries[j]);
                            assert(finding_key(entries[i]) != finding_key(entries[j]));
                        }
                    }
                    assert(unique_finding_keys(after));
                }
            }
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    proof fn preserve_finding_keys_after_remove(entries: Seq<Finding>, index: int)
        requires
            unique_finding_keys(entries),
            0 <= index < entries.len(),
        ensures
            unique_finding_keys(entries.remove(index)),
    {
        let removed = entries.remove(index);
        assert forall|i: int, j: int| #![trigger finding_key(removed[i]), finding_key(removed[j])]
            0 <= i < j < removed.len() implies finding_key(removed[i]) != finding_key(removed[j]) by {
            let original_i = if i < index { i } else { i + 1 };
            let original_j = if j < index { j } else { j + 1 };
            assert(removed[i] == entries[original_i]);
            assert(removed[j] == entries[original_j]);
            assert(0 <= original_i < original_j < entries.len());
            assert(finding_key(entries[original_i]) != finding_key(entries[original_j]));
        }
        assert(unique_finding_keys(removed));
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures unique_finding_keys(result@),))]
pub(crate) fn new_entries() -> Vec<Finding> {
    Vec::new()
}

#[cfg_attr(inventory_verus, verus_spec(result => requires
    index < old(entries)@.len(),
    finding_key(old(entries)@[index as int]) == finding_key(*finding),
    ensures
        final(entries)@ == old(entries)@.update(index as int, *finding),
        unique_finding_keys(old(entries)@) ==> unique_finding_keys(final(entries)@),
))]
pub(crate) fn replace_entry(entries: &mut [Finding], index: usize, finding: &Finding) {
    #[cfg(inventory_verus)]
    proof! {
        preserve_finding_keys(entries@, finding_key(*finding), Some(index));
    }
    let Some(entry) = entries.get_mut(index) else {
        return;
    };
    *entry = *finding;
}

#[cfg_attr(inventory_verus, verus_spec(
    requires
        forall|i: int| 0 <= i < old(entries)@.len() ==>
            #[trigger] finding_key(old(entries)@[i]) != finding_key(*finding),
    ensures
        final(entries)@ == old(entries)@.push(*finding),
        unique_finding_keys(old(entries)@) ==> unique_finding_keys(final(entries)@),
))]
pub(crate) fn append_distinct(entries: &mut Vec<Finding>, finding: &Finding) {
    #[cfg(inventory_verus)]
    proof! {
        preserve_finding_keys(entries@, finding_key(*finding), None);
    }
    entries.push(*finding);
}

#[cfg_attr(inventory_verus, verus_spec(result => requires
    index < old(entries)@.len(),
    ensures
        result == old(entries)@[index as int],
        final(entries)@ == old(entries)@.remove(index as int),
        unique_finding_keys(old(entries)@) ==> unique_finding_keys(final(entries)@),
))]
pub(crate) fn remove_entry(entries: &mut Vec<Finding>, index: usize) -> Finding {
    #[cfg(inventory_verus)]
    proof! {
        if unique_finding_keys(entries@) {
            preserve_finding_keys_after_remove(entries@, index as int);
        }
    }
    entries.remove(index)
}

#[cfg_attr(flux, flux::sig(fn(a: Identity[@p], b: Identity[@q]) -> bool{matched: matched => p == q}))]
#[cfg_attr(inventory_verus, verus_spec(matched => ensures
    matched == (a.key_view() == b.key_view()),
))]
pub fn finding_matches(a: Identity<'_>, b: Identity<'_>) -> bool {
    periods_match(a.period, b.period)
        && same_field(a.rule, b.rule)
        && same_field(a.version, b.version)
        && same_field(a.subject, b.subject)
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
fn same_field(left: &[u8], right: &[u8]) -> bool {
    let len = left.len();
    if len != right.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            len == left@.len(),
            len == right@.len(),
            index <= len,
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases len - index,
    ))]
    while index < len {
        let (Some(left_byte), Some(right_byte)) = (left.get(index), right.get(index)) else {
            return false;
        };
        if *left_byte != *right_byte {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}
