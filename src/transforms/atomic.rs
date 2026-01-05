//! Recursively extracts nested subflows to make scheduling and code generation easier.
//! This converts 'x = a + b + c' into 'x = a + tmp_1; tmp_1 = b + c' and '(x, y) = (a, b)' into 'x = a; y = b'.
//!
//! After atomization, two additional transfomations happen:
//!
//! - Minimalist dead code elimination. There is no cross-node optimization.
//! - Effective scheduling
//!

use crate::{
    ast::{
        ClockedFile, Ident,
        atomic::{AtomicExpr, AtomicFile, Flow},
    },
    transforms::Dependencies,
};

mod atomization;
mod optimization;
mod scheduling;

type Atom = crate::ast::atomic::Atom<Ident>;
type AtomOrTuple = crate::ast::atomic::AtomOrTuple<Ident>;

impl AtomicExpr {
    pub(super) fn dependencies(&self) -> Dependencies {
        let mut deps = Dependencies::new();
        match self {
            Self::Atom(atom) => deps.insert_atom(*atom),
            Self::Pre(_, ident) => deps.insert_atom(*ident),
            Self::UnOp(_, expr) => deps.insert_atom(*expr),
            Self::BinOp(_, lhs, rhs) => {
                for atom in lhs {
                    deps.insert_atom(*atom);
                }
                for atom in rhs {
                    deps.insert_atom(*atom);
                }
            }
            Self::Mux(cond, if_true, if_false) => {
                deps.insert(*cond);
                deps.insert_atom(*if_true);
                deps.insert_atom(*if_false);
            }
            Self::Arrow(init, then) => {
                deps.insert_atom(*init);
                deps.insert_atom(*then);
            }
            Self::NodeApp(_, _, args) => {
                for arg in args {
                    deps.insert_atom(*arg);
                }
            }
        }
        deps
    }
}

impl Flow {
    pub(super) fn dependencies(&self) -> Dependencies {
        let mut dependencies = self.expr().dependencies();
        if let Some(cond) = self.reset_condition() {
            dependencies.insert_atom(cond);
        }
        dependencies
    }
}

impl ClockedFile<'_> {
    pub(super) fn to_atomic(&self) -> AtomicFile {
        let file = self.atomize();
        let file = file.optimize();
        file.schedule()
    }
}
