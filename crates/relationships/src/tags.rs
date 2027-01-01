use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::String,
    vec::Vec,
};

pub const HUB_PREFIX: &str = "tag-hub:";
pub const TAG_KIND_PREFIX: &str = "Tag · ";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TagPair<'a> {
    pub key: &'a str,
    pub value: &'a str,
}

impl<'a> TagPair<'a> {
    #[must_use]
    pub fn hub_id(self) -> String {
        format!("{HUB_PREFIX}{}:{}{}", self.key.len(), self.key, self.value)
    }

    #[must_use]
    pub fn from_hub_id(id: &'a str) -> Option<Self> {
        let (size, pair) = id.strip_prefix(HUB_PREFIX)?.split_once(':')?;
        let (key, value) = pair.split_at_checked(size.parse().ok()?)?;
        Some(Self { key, value })
    }

    #[must_use]
    pub fn kind(self) -> String {
        format!("{TAG_KIND_PREFIX}{}={}", escaped_key(self.key), self.value)
    }

    #[must_use]
    pub fn label(self) -> String {
        let value = if self.value.is_empty() {
            "\"\""
        } else {
            self.value
        };
        format!("{}={value}", escaped_key(self.key))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagQuery(String);

impl TagQuery {
    #[must_use]
    pub fn new(query: &str) -> Self {
        Self(query.trim().to_lowercase())
    }

    #[must_use]
    pub fn matches(&self, tag: TagPair<'_>) -> bool {
        if self.0.is_empty() {
            return true;
        }
        if self.0.is_ascii() && tag.key.is_ascii() && tag.value.is_ascii() && !self.0.contains('=')
        {
            let contains = |s: &str| {
                s.as_bytes()
                    .windows(self.0.len())
                    .any(|part| part.eq_ignore_ascii_case(self.0.as_bytes()))
            };
            return contains(tag.key) || contains(tag.value);
        }
        format!("{}={}", tag.key, tag.value)
            .to_lowercase()
            .contains(&self.0)
    }

    pub fn includes(&self, resource: &impl TaggedResource) -> bool {
        resource.tags().any(|tag| self.matches(tag))
    }
}

#[must_use]
pub fn escaped_key(key: &str) -> String {
    key.replace('%', "%25").replace('=', "%3D")
}

#[must_use]
pub fn split_tag_kind(kind: &str) -> Option<(String, &str)> {
    let (key, value) = kind.strip_prefix(TAG_KIND_PREFIX)?.split_once('=')?;
    Some((key.replace("%3D", "=").replace("%25", "%"), value))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    Complete,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub nodes: usize,
    pub memberships: usize,
}

pub trait TaggedResource {
    fn resource_key(&self) -> &str;
    fn coverage(&self) -> Coverage;
    fn tags(&self) -> impl Iterator<Item = TagPair<'_>>;
}

#[derive(Debug)]
pub enum Node<'a, R> {
    Resource(&'a R),
    Hub(TagPair<'a>),
}

#[derive(Debug)]
pub struct Membership<'a, R> {
    pub resource: &'a R,
    pub tag: TagPair<'a>,
}

#[derive(Debug)]
pub struct Projection<'a, R> {
    pub nodes: Vec<Node<'a, R>>,
    pub memberships: Vec<Membership<'a, R>>,
    pub coverage: Coverage,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ResourceKey<'a> {
    Stored(&'a str),
    Anonymous(usize),
}

#[derive(Default)]
struct Visited {
    mask: u64,
    overflow: BTreeSet<usize>,
}

impl Visited {
    fn is_empty(&self) -> bool {
        self.mask == 0 && self.overflow.is_empty()
    }

    fn insert(&mut self, slot: usize) -> bool {
        if let Ok(bit) = u32::try_from(slot)
            && let Some(mask) = 1u64.checked_shl(bit)
        {
            let previous = self.mask;
            self.mask |= mask;
            self.mask != previous
        } else {
            self.overflow.insert(slot)
        }
    }
}

pub fn project<'a, R: TaggedResource>(
    resources: &'a [R],
    query: &str,
    limits: Limits,
) -> Projection<'a, R> {
    let inner_query = TagQuery::new(query);
    let mut nodes = Vec::new();
    let mut memberships = Vec::new();
    let mut coverage = Coverage::Complete;
    let mut included = BTreeMap::new();
    let mut hubs = BTreeMap::new();
    let mut next_slot = 0usize;
    'rows: for (index, resource) in resources.iter().enumerate() {
        let key = match resource.resource_key() {
            "" => ResourceKey::Anonymous(index),
            key if key.starts_with(HUB_PREFIX) => continue,
            key => ResourceKey::Stored(key),
        };
        if resource.coverage() == Coverage::Partial {
            coverage = Coverage::Partial;
        }
        let mut matches = resource
            .tags()
            .filter_map(|tag| {
                let mut new_hub = false;
                let slot = (*hubs.entry(tag).or_insert_with(|| {
                    inner_query.matches(tag).then(|| {
                        new_hub = true;
                        let id = next_slot;
                        next_slot = next_slot.saturating_add(1);
                        id
                    })
                }))?;
                Some((tag, slot, new_hub))
            })
            .peekable();
        if matches.peek().is_none() {
            continue;
        }
        let visited = included.entry(key).or_insert_with(Visited::default);
        for (tag, slot, new_hub) in matches {
            let new_resource = visited.is_empty();
            if !visited.insert(slot) {
                continue;
            }
            let needed = usize::from(new_resource).saturating_add(usize::from(new_hub));
            if memberships.len() >= limits.memberships
                || limits.nodes.saturating_sub(nodes.len()) < needed
            {
                coverage = Coverage::Partial;
                break 'rows;
            }
            if new_resource {
                nodes.push(Node::Resource(resource));
            }
            if new_hub {
                nodes.push(Node::Hub(tag));
            }
            memberships.push(Membership { resource, tag });
        }
    }
    Projection {
        nodes,
        memberships,
        coverage,
    }
}

#[cfg(test)]
mod tests;
