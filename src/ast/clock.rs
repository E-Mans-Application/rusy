use std::{fmt::Display, hash::Hash, rc::Rc};

use crate::ast::SpannedIdent;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Clock<'i> {
    Literal,
    Base,
    SubClock {
        value: bool,
        clock: SpannedIdent<'i>,
        parent: Rc<Self>,
    },
}

impl<'i> Clock<'i> {
    pub fn subclock(&self, value: bool, clock: SpannedIdent<'i>) -> Self {
        Clock::SubClock {
            parent: Rc::new(self.clone()),
            value,
            clock,
        }
    }

    pub fn is_base(&self) -> bool {
        matches!(self, Self::Base)
    }

    pub fn parent(&self) -> Option<&Self> {
        match self {
            Clock::SubClock { parent, .. } => Some(parent),
            _ => None,
        }
    }

    pub fn unify(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Literal, clk) | (clk, Self::Literal) => Some(clk.clone()),
            (Self::Base, Self::Base) => Some(Self::Base),
            (
                Self::SubClock {
                    value: v1,
                    clock: clk1,
                    parent: p1,
                },
                Self::SubClock {
                    value: v2,
                    clock: clk2,
                    parent: p2,
                },
            ) if v1 == v2 && clk1 == clk2 => Some(p1.unify(p2)?.subclock(*v1, clk1.clone())),
            _ => None,
        }
    }
}

impl<'i> Display for Clock<'i> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Base => write!(f, "."),
            Self::Literal => write!(f, "?"),
            Self::SubClock {
                value,
                clock,
                parent,
            } => write!(f, "{value}({clock}) on {parent}"),
        }
    }
}
