use hashbrown::{HashTable, hash_table::Entry};
use std::hash::{BuildHasher, RandomState};

use inventory_engine::inventory::{BatchCounts, WorkCommit};

use crate::{
    options::Options,
    producer::{Delivery, Envelope},
};

pub(crate) struct Batch {
    pub items: Vec<WorkCommit>,
    pub deliveries: Vec<Delivery>,
    counts: BatchCounts,
    // Until commit, items are append-only. Keep their indices and cached
    // hashes here and resolve collisions against the original leases.
    scopes: HashTable<(u64, usize)>,
    hasher: RandomState,
}

impl Batch {
    pub fn new(options: Options) -> Self {
        Self {
            items: Vec::with_capacity(options.max_batch_pages),
            deliveries: Vec::with_capacity(options.max_batch_pages),
            counts: BatchCounts::default(),
            scopes: HashTable::new(),
            hasher: RandomState::new(),
        }
    }

    pub fn push(&mut self, envelope: Box<Envelope>, options: Options) -> Result<(), Box<Envelope>> {
        if self.items.len() >= options.max_batch_pages {
            return Err(envelope);
        }
        let mut counts = self.counts;
        if counts.try_merge(&envelope.counts).is_err()
            || counts.payload_bytes() > options.max_batch_bytes
        {
            return Err(envelope);
        }
        let lease = envelope.item.lease();
        let key = (lease.sweep(), lease.scope());
        let hash = self.hasher.hash_one(key);
        let Entry::Vacant(slot) = self.scopes.entry(
            hash,
            |&(_, index)| {
                self.items.get(index).is_some_and(|item| {
                    let previous = item.lease();
                    (previous.sweep(), previous.scope()) == key
                })
            },
            |&(stored, _)| stored,
        ) else {
            return Err(envelope);
        };
        slot.insert((hash, self.items.len()));
        self.counts = counts;
        let Envelope { item, delivery, .. } = *envelope;
        self.items.push(item);
        self.deliveries.push(delivery);
        Ok(())
    }

    pub fn full(&self, options: Options) -> bool {
        self.items.len() >= options.max_batch_pages
            || self.counts.payload_bytes() >= options.max_batch_bytes
    }

    pub fn bytes(&self) -> usize {
        self.counts.payload_bytes()
    }
}
