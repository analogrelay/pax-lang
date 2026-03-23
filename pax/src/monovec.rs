use std::{
    marker::PhantomData,
    num::NonZeroU32,
    ops::{Index, IndexMut},
    sync::atomic::{AtomicU32, Ordering},
};

use serde::{ser::SerializeTupleStruct, Deserialize, Serialize};

/// An append-only vec with stable indices
pub struct MonoVec<T> {
    data: Vec<T>,
}

impl<T> MonoVec<T> {
    /// Creates a new empty `MonoVec`.
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    /// Appends a value to the end of the `MonoVec` and returns its index.
    pub fn push(&mut self, value: T) -> Id<T> {
        let index = self.data.len();
        self.data.push(value);
        Id::new(index)
    }

    /// Gets a reference to the value at the given index.
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        self.data.get(id.index())
    }

    /// Returns the number of elements in the `MonoVec`.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns an iterator over the elements and their `Id`s.
    pub fn iter(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        self.data.iter().enumerate().map(|(i, v)| (Id::new(i), v))
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for MonoVec<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.data.iter()).finish()
    }
}

impl<T: Serialize> Serialize for MonoVec<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.data.serialize(serializer)
    }
}

impl<T> Index<Id<T>> for MonoVec<T> {
    type Output = T;

    fn index(&self, index: Id<T>) -> &Self::Output {
        &self.data[index.index()]
    }
}

impl<T> IndexMut<Id<T>> for MonoVec<T> {
    fn index_mut(&mut self, index: Id<T>) -> &mut Self::Output {
        &mut self.data[index.index()]
    }
}

/// An identifier for a value in a [`MonoVec`]
pub struct Id<T> {
    index: NonZeroU32,
    _marker: PhantomData<T>,
}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl<T> Eq for Id<T> {}

impl<T> std::hash::Hash for Id<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}

// We can trivially clone and copy Ids because they are just wrappers around integers
impl<T> Copy for Id<T> {}
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> std::fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Id({})", self.index())
    }
}

impl<T> Id<T> {
    /// Creates a new `Id` from the given index.
    pub fn new(index: usize) -> Self {
        if index > u32::MAX as usize - 1 {
            // We accept usize as a convenience, but we need to ensure it fits in u32
            panic!("Id index overflow");
        }
        Self {
            // SAFETY: By adding 1, the value is guaranteed to be non-zero
            index: unsafe { NonZeroU32::new_unchecked((index as u32) + 1) },
            _marker: PhantomData,
        }
    }

    /// Returns the index of this `Id`.
    pub fn index(&self) -> usize {
        (self.index.get() - 1) as usize
    }
}

impl<T> Serialize for Id<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_tuple_struct("Id", 1)?;
        state.serialize_field(&self.index.get())?;
        state.end()
    }
}

impl<'de, T> Deserialize<'de> for Id<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct IdVisitor<T> {
            _marker: PhantomData<T>,
        }

        impl<'de, T> serde::de::Visitor<'de> for IdVisitor<T> {
            type Value = Id<T>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("struct Id")
            }

            fn visit_seq<V>(self, mut seq: V) -> Result<Id<T>, V::Error>
            where
                V: serde::de::SeqAccess<'de>,
            {
                let index: u32 = seq
                    .next_element()?
                    .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
                Ok(Id {
                    index: NonZeroU32::new(index)
                        .ok_or_else(|| serde::de::Error::custom("Id index must be non-zero"))?,
                    _marker: PhantomData,
                })
            }
        }

        deserializer.deserialize_tuple_struct(
            "Id",
            1,
            IdVisitor {
                _marker: PhantomData,
            },
        )
    }
}
