//! Program transfomation before code generation. This must come after semantic analysis.
//!
//! This consists of several passes:
//! - Atomization
//! - Conversion to imperative code
//!
//! See submodules documentation for details.
//!

use crate::ast::{ClockedFile, Ident, Name, atomic::Atom, imperative::ImpFile};

mod atomic;
mod imperative;

struct Dependencies {
    deps: Vec<Ident>,
}

impl Dependencies {
    pub fn new() -> Self {
        Self { deps: vec![] }
    }

    pub fn insert(&mut self, ident: Ident) {
        if !self.deps.contains(&ident) {
            self.deps.push(ident);
        }
    }

    pub fn insert_atom(&mut self, atom: Atom<Ident>) {
        if let Atom::Ident(id) = atom {
            self.insert(id)
        }
    }

    pub fn into_vec(self) -> Vec<Ident> {
        self.deps
    }
}
impl IntoIterator for Dependencies {
    type IntoIter = std::vec::IntoIter<Ident>;
    type Item = Ident;

    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

impl<'i> ClockedFile<'i> {
    pub fn compile(&self) -> ImpFile<Name> {
        let file = self.to_atomic();
        file.to_imperative()
    }
}
