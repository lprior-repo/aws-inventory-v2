pub(crate) use inventory_core::catalog::runtime::ExecutionIndex as ConsumerIndex;
pub(crate) use inventory_core::catalog::runtime::ExecutionIndexError as ConsumerIndexError;

/// Keep the old consumer implementation as a test oracle during the indexed
/// execution migration. Production uses only the shared core index.
#[cfg(test)]
#[path = "consumer_index_legacy.rs"]
mod legacy;

pub(crate) enum ConsumerIndexRef<'a, 'catalog> {
    Owned(Box<ConsumerIndex<'a, 'catalog>>),
    Shared(&'a ConsumerIndex<'a, 'catalog>),
}

impl<'a, 'catalog> From<ConsumerIndex<'a, 'catalog>> for ConsumerIndexRef<'a, 'catalog> {
    fn from(value: ConsumerIndex<'a, 'catalog>) -> Self {
        Self::Owned(Box::new(value))
    }
}

impl<'a, 'catalog> std::ops::Deref for ConsumerIndexRef<'a, 'catalog> {
    type Target = ConsumerIndex<'a, 'catalog>;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Owned(index) => index,
            Self::Shared(index) => index,
        }
    }
}
