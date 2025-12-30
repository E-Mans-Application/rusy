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

pub fn collect_one_or_many<R, T, I, C, O, M>(iter: I, one: O, many: M) -> R
where
    I: IntoIterator<Item = T>,
    O: FnOnce(T) -> R,
    M: FnOnce(C) -> R,
    Vec<T>: Into<C>,
{
    let mut iter = iter.into_iter();
    if let Some(first) = iter.next() {
        if let Some(second) = iter.next() {
            let mut vec = Vec::with_capacity(2 + iter.size_hint().0);
            vec.push(first);
            vec.push(second);
            vec.extend(iter);
            many(vec.into())
        } else {
            one(first)
        }
    } else {
        many(vec![].into())
    }
}

#[derive(Debug)]
pub enum IterOneOrMany<T> {
    One(Option<T>),
    Many(std::vec::IntoIter<T>),
}

impl<T> IterOneOrMany<T> {
    pub fn one(value: T) -> Self {
        Self::One(Some(value))
    }
    pub fn many(vec: Vec<T>) -> Self {
        Self::Many(vec.into_iter())
    }
}

impl<T> Iterator for IterOneOrMany<T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::One(element) => element.take(),
            Self::Many(lst) => lst.next(),
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.len();
        (len, Some(len))
    }
}
impl<T> ExactSizeIterator for IterOneOrMany<T> {
    fn len(&self) -> usize {
        match self {
            Self::One(Some(_)) => 1,
            Self::One(None) => 0,
            Self::Many(lst) => lst.len(),
        }
    }
}
