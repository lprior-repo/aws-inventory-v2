//! Borrow the three identity components on hits. Only a new entry owns strings.
pub(crate) type Owned = (String, String, String);
pub(crate) type Map<T> = hashbrown::HashMap<Owned, T, std::hash::RandomState>;

#[derive(Clone, Copy, Hash)]
pub(crate) struct Key<'a>(pub &'a str, pub &'a str, pub &'a str);

impl hashbrown::Equivalent<Owned> for Key<'_> {
    fn equivalent(&self, key: &Owned) -> bool {
        self.0 == key.0 && self.1 == key.1 && self.2 == key.2
    }
}

impl From<&Key<'_>> for Owned {
    fn from(value: &Key<'_>) -> Self {
        (value.0.to_owned(), value.1.to_owned(), value.2.to_owned())
    }
}

#[cfg(test)]
impl<'a> From<&'a Owned> for Key<'a> {
    fn from(key: &'a Owned) -> Self {
        Self(&key.0, &key.1, &key.2)
    }
}
