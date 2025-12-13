use std::{
    borrow::Borrow,
    collections::{
        HashMap,
        hash_map::{Entry, Iter},
    },
    hash::Hash,
};

use derive_where::derive_where;

#[derive(Clone, Debug, Default)]
#[derive_where(PartialEq; K: Eq + Hash, V: PartialEq)]
#[derive_where(Eq; K: Eq + Hash, V: Eq)]
pub struct EnvHashMap<K, V> {
    inner: HashMap<K, V>,
}

impl<K, V> EnvHashMap<K, V> {
    pub fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }
}

impl<K, V> EnvHashMap<K, V>
where
    K: Eq + Hash,
{
    pub fn insert<F, E>(&mut self, key: K, value: V, err: F) -> Result<(), E>
    where
        F: FnOnce(&V) -> E,
    {
        match self.inner.entry(key) {
            Entry::Occupied(occupied) => Err(err(occupied.get())),
            Entry::Vacant(vacant) => {
                vacant.insert(value);
                Ok(())
            }
        }
    }

    pub fn with<F, E>(mut self, key: K, value: V, err: F) -> Result<Self, E>
    where
        F: FnOnce(&V) -> E,
    {
        self.insert(key, value, err)?;
        Ok(self)
    }

    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: ?Sized + Eq + Hash,
    {
        self.inner.get(key)
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        self.inner.iter()
    }

    pub fn difference<'a, V2>(&'a self, other: &'a EnvHashMap<K, V2>) -> Difference<'a, K, V, V2> {
        Difference {
            iter: self.iter(),
            other: &other.inner,
        }
    }
}

pub struct Difference<'a, K, V1, V2 = V1> {
    iter: Iter<'a, K, V1>,
    other: &'a HashMap<K, V2>,
}

impl<'a, K, V1, V2> Iterator for Difference<'a, K, V1, V2>
where
    K: Eq + Hash,
{
    type Item = (&'a K, &'a V1);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let (key, value) = self.iter.next()?;
            if !self.other.contains_key(key) {
                return Some((key, value));
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (_, upper) = self.iter.size_hint();
        (0, upper)
    }
}

pub struct TryFlatten<I, U> {
    inner: I,
    current: Option<U>,
}

impl<I, U> TryFlatten<I, U> {
    pub fn new(iter: I) -> Self {
        Self {
            inner: iter,
            current: None,
        }
    }
}
impl<I, U, T, E> Iterator for TryFlatten<I, U>
where
    I: Iterator<Item = Result<U, E>>,
    U: Iterator<Item = T>,
{
    type Item = Result<T, E>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(iter) = &mut self.current {
                if let Some(itm) = iter.next() {
                    return Some(Ok(itm));
                }
            }
            match self.inner.next()? {
                Ok(it) => self.current = Some(it),
                Err(err) => return Some(Err(err)),
            }
        }
    }
}
