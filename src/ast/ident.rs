use std::{
    cell::{Cell, RefCell},
    fmt::{Debug, Display},
    hash::Hash,
    marker::PhantomData,
    rc::Rc,
};

use derive_more::From;
use lasso::{Rodeo, Spur};

use crate::ast::Spanned;

thread_local! {
    static INTERNER: RefCell<Rodeo> = RefCell::new(Rodeo::new());
    static COUNTER: Cell<u32> = const { Cell::new(0) };
}

/// An interned name.
///
/// It is not possible to obtain a reference to the interned string directly, but one can obtain a clone of the string
/// via the [`Display`] or [`ToString`] implementation.
///
/// Internment is currently thread-local.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Name {
    data: Spur,
    _marker: PhantomData<Rc<str>>,
}

impl Name {
    pub fn new(value: &str) -> Self {
        let data = INTERNER.with_borrow_mut(|interner| interner.get_or_intern(value));
        Self::_new(data)
    }

    pub fn new_static(value: &'static str) -> Self {
        let data = INTERNER.with_borrow_mut(|interner| interner.get_or_intern_static(value));
        Self::_new(data)
    }

    fn _new(data: Spur) -> Self {
        Self {
            data,
            _marker: PhantomData,
        }
    }
}

impl From<&str> for Name {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}
impl From<&String> for Name {
    fn from(value: &String) -> Self {
        Self::new(value)
    }
}
impl From<String> for Name {
    fn from(value: String) -> Self {
        Self::new(&value)
    }
}

impl Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value = self.to_string();
        f.debug_struct("Ident")
            .field("data", &value)
            .field("spur", &self.data)
            .finish()
    }
}

impl Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        INTERNER.with_borrow(|interner| write!(f, "{}", interner.resolve(&self.data)))
    }
}

pub type SpannedName<'i> = Spanned<'i, Name>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, From)]
pub enum Ident {
    #[from]
    Name(Name),
    Generated(u32),
}

impl Ident {
    pub fn fresh() -> Self {
        let id = COUNTER.get();
        COUNTER.set(id + 1);
        Self::Generated(id)
    }
}

impl Display for Ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Name(name) => write!(f, "{name}"),
            Self::Generated(id) => write!(f, "gen@{id}"),
        }
    }
}
