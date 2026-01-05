use std::{
    fmt::Display,
    hash::Hash,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use derive_more::{Deref, From};

use crate::ast::{Name, SpannedName};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// [`ClockVar`] represents a clock path relative to an unresolved root variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockVar {
    /// The ID of the root variable
    /// 
    /// `None` = "base"
    root: Option<u64>,
    path: Path,
}

impl ClockVar {
    pub fn fresh_clock() -> Self {
        let var = COUNTER.fetch_add(1, Ordering::Relaxed);
        Self {
            root: Some(var),
            path: Path::empty(),
        }
    }

    pub fn base() -> Self {
        Self {
            root: None,
            path: Path::empty(),
        }
    }

    pub fn subclock(&self, clock: Name, value: bool) -> Self {
        Self {
            root: self.root,
            path: self.path.subclock(clock, value),
        }
    }

    pub fn root(&self) -> Option<u64> {
        self.root
    }

    pub fn tail(&self) -> &Path {
        &self.path
    }

    pub fn replace_root(&self, new_root: &Self) -> Self {
        let mut new_path = new_root.path.to_vec();
        new_path.extend_from_slice(&self.path);
        Self {
            root: new_root.root,
            path: Path::new(new_path.into()),
        }
    }

    pub fn unification_prefix(&self, other: &Self) -> Option<Self> {
        if self.tail().ends_with(other.tail()) {
            let len = self.tail().len() - other.tail().len();
            Some(Self {
                root: self.root,
                path: self.path.truncate(len),
            })
        } else {
            None
        }
    }
}
impl From<Clock> for ClockVar {
    fn from(value: Clock) -> Self {
        Self {
            root: None,
            path: value.path,
        }
    }
}
impl From<&Clock> for ClockVar {
    fn from(value: &Clock) -> Self {
        Self::from(value.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Deref, From)]
pub struct Clock {
    #[deref(forward)]
    path: Path,
}

impl Clock {
    pub fn base() -> Self {
        Self {
            path: Path::empty(),
        }
    }

    pub fn parent(&self) -> Option<Self> {
        if self.path.is_empty() {
            None
        } else {
            Some(Self::from(self.path.truncate(self.path.len() - 1)))
        }
    }

    pub fn subclock(&self, clock: Name, value: bool) -> Self {
        Self {
            path: self.path.subclock(clock, value),
        }
    }

    pub fn depth(&self) -> usize {
        self.path.len()
    }

}

/// A clock path. 
/// 
/// This type is exposed for convenience but must be used via [`Deref`] or [`Clone`].
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deref)]
pub struct Path(#[deref(forward)] Rc<[(Name, bool)]>);

impl Path {
    fn empty() -> Self {
        thread_local! {
            static EMPTY: Rc<[(Name, bool)]> =Rc::from([]);
        }
        let empty = EMPTY.with(Rc::clone);
        Self(empty)
    }

    fn new(value: Rc<[(Name, bool)]>) -> Self {
        Self(value)
    }

    fn subclock(&self, clock: Name, value: bool) -> Self {
        let mut path = self.0.to_vec();
        path.push((clock, value));
        Self(path.into())
    }

    fn truncate(&self, len: usize) -> Self {
        Self(self.0[..len].into())
    }
}

impl Display for Path {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (clk, value) in self.0.iter().rev() {
            write!(f, "{value}({clk}) on ")?;
        }
        Ok(())
    }
}

impl Display for ClockVar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.path)?;
        if let Some(root) = self.root {
            write!(f, "'{root}")
        } else {
            write!(f, ".")
        }
    }
}
impl Display for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.", self.path)
    }
}

/// A clock annotation as it appears in the source code.
/// 
/// The clock of `clock` must be inferred before this may be converted to an actual [`Clock`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClockAnnotation<'i> {
    pub value: bool,
    pub clock: SpannedName<'i>,
}

impl From<ClockAnnotation<'_>> for ClockVar {
    fn from(annot: ClockAnnotation<'_>) -> Self {
        Self::fresh_clock().subclock(*annot.clock, annot.value)
    }
}

impl From<Option<ClockAnnotation<'_>>> for ClockVar {
    fn from(value: Option<ClockAnnotation<'_>>) -> Self {
        value.map_or_else(Self::base, Into::into)
    }
}
