use std::sync::OnceLock;

use inventory_core::catalog::{Catalog, Service};

use crate::WireError;
use crate::ir::ServiceIr;

struct Slot {
    name: &'static str,
    service: Service<'static>,
    compiled: OnceLock<Result<ServiceIr, WireError>>,
}

pub struct Services {
    slots: Box<[Slot]>,
}

impl Services {
    pub fn new(catalog: Catalog<'static>) -> Result<Self, WireError> {
        let mut slots = catalog
            .services()?
            .map(|service| {
                let service = service?;
                Ok(Slot {
                    name: service.name()?,
                    service,
                    compiled: OnceLock::new(),
                })
            })
            .collect::<Result<Vec<_>, WireError>>()?;
        slots.sort_unstable_by_key(|slot| slot.name);
        Ok(Self {
            slots: slots.into_boxed_slice(),
        })
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn contains(&self, service: &str) -> bool {
        self.slot(service).is_some()
    }

    pub fn get(&self, service: &str) -> Result<&ServiceIr, WireError> {
        let slot = self.slot(service).ok_or_else(|| WireError::UnknownService {
            service: service.into(),
        })?;
        slot.compiled
            .get_or_init(|| ServiceIr::compile(slot.service))
            .as_ref()
            .map_err(Clone::clone)
    }

    fn slot(&self, service: &str) -> Option<&Slot> {
        self.slots
            .binary_search_by(|slot| slot.name.cmp(service))
            .ok()
            .and_then(|index| self.slots.get(index))
    }
}

impl std::fmt::Debug for Services {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Services")
            .field("services", &self.slots.len())
            .finish()
    }
}
