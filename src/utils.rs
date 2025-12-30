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

pub fn map_fold<I, S, F, T>(iter: I, init: S, f: F) -> MapFold<I::IntoIter, S, F>
where
    I: IntoIterator,
    F: FnMut(S, I::Item) -> (S, T),
{
    MapFold {
        state: Some(init),
        f,
        iter: iter.into_iter(),
    }
}

pub struct MapFold<I, S, F> {
    state: Option<S>,
    f: F,
    iter: I,
}

impl<I, S, F, T> Iterator for MapFold<I, S, F>
where
    I: Iterator,
    F: FnMut(S, I::Item) -> (S, T),
{
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.iter.next()?;
        let (state, element) = (self.f)(self.state.take().unwrap(), item);
        self.state = Some(state);
        Some(element)
    }
}
impl<I, S, F, T> MapFold<I, S, F>
where
    I: Iterator,
    F: FnMut(S, I::Item) -> (S, T),
{
    pub fn consume_with<M, U>(mut self, f: M) -> (S, U)
    where
        M: FnOnce(&mut Self) -> U,
    {
        let result = f(&mut self);
        (self.state.unwrap(), result)
    }
    pub fn collect_with_state<C: FromIterator<T>>(self) -> (S, C) {
        self.consume_with(|this| this.collect())
    }
}

#[macro_export]
macro_rules! one_or_many {
   ($(#[$attr:meta])*
   $v: vis enum $name:ident {
        $(#[$one_attr:meta])*
        $one: ident ($item: ty),
        $(#[$many_attr:meta])*
        $many: ident ($cont: ty),
   }) => {
        $(#[$attr])*
        $v enum $name {
            $(#[$one_attr])*
            $one($item),
            $(#[$many_attr])*
            $many($cont)
        }

        impl $name {
            pub fn as_slice(&self) -> &[$item] {
                match self {
                    Self::$one(__element) => std::slice::from_ref(__element),
                    Self::$many(__elements) => __elements,
                }
            }

            pub fn iter(&self) -> std::slice::Iter<'_, $item> {
                self.as_slice().iter()
            }
        }

        impl FromIterator<$item> for $name {
            fn from_iter<T: IntoIterator<Item = $item>>(iter: T) -> Self {
                let mut iter = iter.into_iter();
                if let Some(first) = iter.next() {
                    if let Some(second) = iter.next() {
                        let mut vec = Vec::with_capacity(2 + iter.size_hint().0);
                        vec.push(first);
                        vec.push(second);
                        vec.extend(iter);
                        Self::$many(vec.into())
                    } else {
                        Self::$one(first)
                    }
                } else {
                    Self::$many(vec![].into())
                }
            }
        }
        impl<'a, E> FromIterator<&'a E> for $name where Self: FromIterator<E>, E: Copy {
            fn from_iter<T: IntoIterator<Item = &'a E>>(iter: T) -> Self {
                Self::from_iter(iter.into_iter().copied())
            }
        }
    };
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
