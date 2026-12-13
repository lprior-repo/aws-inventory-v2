use std::collections::BTreeSet;

use inventory_core::inventory::ScopeKey;
use inventory_engine::inventory::{BatchCounts, WorkCommit};

use crate::{
    options::Options,
    producer::{Delivery, Envelope},
};

pub(crate) struct Batch {
    pub items: Vec<WorkCommit>,
    pub deliveries: Vec<Delivery>,
    counts: BatchCounts,
    scopes: BTreeSet<(String, ScopeKey)>,
}

impl Batch {
    pub fn new(options: Options) -> Self {
        Self {
            items: Vec::with_capacity(options.max_batch_pages),
            deliveries: Vec::with_capacity(options.max_batch_pages),
            counts: BatchCounts::default(),
            scopes: BTreeSet::new(),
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
        let key = (
            envelope.item.lease().sweep().as_str().to_owned(),
            envelope.item.lease().scope().clone(),
        );
        if !self.scopes.insert(key) {
            return Err(envelope);
        }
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
