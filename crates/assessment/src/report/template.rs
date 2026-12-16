mod decision;

use decision::{
    DISC_ACTIONS, DISC_EXECUTIVE, DISC_FINDINGS, DISC_INVENTORY, UNKNOWN_DISC, admits_section,
    canonical_order,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionId {
    Executive,
    Inventory,
    Findings,
    Actions,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("unknown report section {name:?} at position {index}")]
    UnknownSection { name: String, index: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    sections: Vec<SectionId>,
}

impl SectionId {
    const NAMES: [&'static str; 4] = ["executive", "inventory", "findings", "actions"];
    const ALL: [SectionId; 4] = [
        SectionId::Executive,
        SectionId::Inventory,
        SectionId::Findings,
        SectionId::Actions,
    ];

    pub fn parse(name: &str) -> Option<SectionId> {
        let position = Self::NAMES.iter().position(|known| *known == name)?;
        Self::ALL.iter().copied().nth(position)
    }

    pub fn name(self) -> &'static str {
        match self {
            SectionId::Executive => "executive",
            SectionId::Inventory => "inventory",
            SectionId::Findings => "findings",
            SectionId::Actions => "actions",
        }
    }

    pub fn discriminant(self) -> u8 {
        match self {
            SectionId::Executive => DISC_EXECUTIVE,
            SectionId::Inventory => DISC_INVENTORY,
            SectionId::Findings => DISC_FINDINGS,
            SectionId::Actions => DISC_ACTIONS,
        }
    }

    fn discriminant_of(name: &str) -> u8 {
        if name == "executive" {
            DISC_EXECUTIVE
        } else if name == "inventory" {
            DISC_INVENTORY
        } else if name == "findings" {
            DISC_FINDINGS
        } else if name == "actions" {
            DISC_ACTIONS
        } else {
            UNKNOWN_DISC
        }
    }

    fn from_discriminant(disc: u8) -> Option<SectionId> {
        match disc {
            DISC_EXECUTIVE => Some(SectionId::Executive),
            DISC_INVENTORY => Some(SectionId::Inventory),
            DISC_FINDINGS => Some(SectionId::Findings),
            DISC_ACTIONS => Some(SectionId::Actions),
            _ => None,
        }
    }
}

impl Template {
    pub fn parse(names: &[&str]) -> Result<Self, TemplateError> {
        let mut sections = Vec::with_capacity(names.len());
        for (index, name) in names.iter().enumerate() {
            let disc = SectionId::discriminant_of(name);
            if !admits_section(disc) {
                return Err(TemplateError::UnknownSection {
                    name: (*name).to_string(),
                    index,
                });
            }
            match SectionId::from_discriminant(disc) {
                Some(section) => sections.push(section),
                None => {
                    return Err(TemplateError::UnknownSection {
                        name: (*name).to_string(),
                        index,
                    });
                }
            }
        }
        Ok(Self { sections })
    }

    pub fn empty() -> Self {
        Self {
            sections: Vec::new(),
        }
    }

    pub fn sections(&self) -> &[SectionId] {
        &self.sections
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn canonical_order(&self) -> bool {
        let mut discs = self.sections.iter().map(|section| section.discriminant());
        let first = discs.next();
        let second = discs.next();
        let third = discs.next();
        let fourth = discs.next();
        match (first, second, third, fourth) {
            (Some(a), Some(b), Some(c), Some(d)) => {
                canonical_order(a, b, c, d) && discs.next().is_none()
            }
            _ => false,
        }
    }
}

#[cfg(kani)]
mod proofs;
