use crate::api::*;

#[cfg(feature = "serde")]
use super::attributed_rope::*;

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[cfg(feature = "serde")]
use std::fmt;

#[cfg(feature = "serde")]
use std::ops::{Deref, DerefMut};

///
/// Trait implemented by attributed ropes that can work as strings
///
pub trait Utf8Rope {
    ///
    /// Creates a rope from a string
    ///
    fn from_str(string: &str) -> Self;

    ///
    /// Converts this rope to a string
    ///
    fn to_string_lossy(&self) -> String;
}

impl<R: Default+RopeMut<Cell=u8>> Utf8Rope for R {
    ///
    /// Creates a rope containing a string value
    ///
    fn from_str(string: &str) -> Self {
        let mut new_rope = Self::default();
        new_rope.replace(0..0, string.bytes());

        new_rope
    }

    ///
    /// Converts this rope to a string
    ///
    fn to_string_lossy(&self) -> String {
        // Generate a vec of all the bytes in this rope
        let bytes = self.read_cells(0..self.len())
            .map(|byte| *byte)
            .collect::<Vec<_>>();

        // Convert to string
        String::from_utf8_lossy(&bytes).into()
    }
}

#[cfg(feature = "serde")]
struct Utf8RunRef<'a, A> {
    attributes: &'a A,
    cells:      Vec<u8>,
}

#[cfg(feature = "serde")]
impl<'a, A> Serialize for Utf8RunRef<'a, A>
where
    A: Serialize,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
    S:      Serializer {
        use serde::ser::SerializeTuple;

        let mut run = serializer.serialize_tuple(2)?;
        run.serialize_element(self.attributes)?;

        // Serialize the cells as a string when they're valid UTF-8, falling back to an
        // array of bytes when they aren't (attribute runs can split multi-byte
        // codepoints, so not every run is valid UTF-8 on its own)
        match std::str::from_utf8(&self.cells) {
            Ok(string) => run.serialize_element(string)?,
            Err(_)     => run.serialize_element(&self.cells)?,
        }

        run.end()
    }
}

///
/// Serializes the attribute runs of a u8-cell rope, writing each run's cells as a string
/// where they form valid UTF-8
///
#[cfg(feature = "serde")]
fn serialize_utf8_runs<S, A>(rope: &AttributedRope<u8, A>, serializer: S) -> Result<S::Ok, S::Error>
where
S:      Serializer,
A:      PartialEq+Clone+Default+Serialize {
    use serde::ser::SerializeSeq;

    let runs = rope.attribute_runs();
    let mut seq = serializer.serialize_seq(Some(runs.len()))?;

    for (attributes, cells) in runs {
        let cells = cells.into_iter().cloned().collect::<Vec<u8>>();
        seq.serialize_element(&Utf8RunRef { attributes, cells })?;
    }

    seq.end()
}

///
/// The cells of a single run being deserialized by the UTF-8 rope adapters: either a
/// string (converted to its UTF-8 bytes) or an array of bytes
///
#[cfg(feature = "serde")]
struct Utf8RunCells(Vec<u8>);

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Utf8RunCells {
    fn deserialize<D>(deserializer: D) -> Result<Utf8RunCells, D::Error>
    where
    D:      Deserializer<'de> {
        struct Utf8RunCellsVisitor;

        impl<'de> serde::de::Visitor<'de> for Utf8RunCellsVisitor {
            type Value = Utf8RunCells;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                write!(formatter, "a UTF-8 string or an array of bytes")
            }

            fn visit_str<E>(self, value: &str) -> Result<Utf8RunCells, E> {
                Ok(Utf8RunCells(value.as_bytes().to_vec()))
            }

            fn visit_string<E>(self, value: String) -> Result<Utf8RunCells, E> {
                Ok(Utf8RunCells(value.into_bytes()))
            }

            fn visit_bytes<E>(self, value: &[u8]) -> Result<Utf8RunCells, E> {
                Ok(Utf8RunCells(value.to_vec()))
            }

            fn visit_byte_buf<E>(self, value: Vec<u8>) -> Result<Utf8RunCells, E> {
                Ok(Utf8RunCells(value))
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Utf8RunCells, A::Error>
            where
            A:      serde::de::SeqAccess<'de> {
                let mut cells = vec![];
                while let Some(cell) = seq.next_element::<u8>()? {
                    cells.push(cell);
                }
                Ok(Utf8RunCells(cells))
            }
        }

        deserializer.deserialize_any(Utf8RunCellsVisitor)
    }
}

///
/// A borrowed reference to a u8-cell rope for serialization with string cells.
///
/// Serializes the rope in the same attribute-run format as `AttributedRope` — a list of
/// `[ <attribute>, <cells> ]` runs — but each run's cells are written as a string when
/// they form valid UTF-8, falling back to an array of bytes otherwise (attribute runs can
/// split multi-byte codepoints, so not every run is valid UTF-8 on its own).
///
/// Construct with `Utf8RopeRef(&rope)` and pass it to a serializer, for example
/// `serde_json::to_string(&Utf8RopeRef(&rope))`. Use `Utf8RopeBuf` to deserialize the
/// result (the plain `AttributedRope` deserializer expects byte arrays, not strings).
///
#[cfg(feature = "serde")]
pub struct Utf8RopeRef<'a, A>(pub &'a AttributedRope<u8, A>);

#[cfg(feature = "serde")]
impl<'a, A> Serialize for Utf8RopeRef<'a, A>
where
A:      PartialEq+Clone+Default+Serialize {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
    S:      Serializer {
        serialize_utf8_runs(self.0, serializer)
    }
}

///
/// An owned u8-cell rope that serializes and deserializes its cells as strings where
/// possible (see `Utf8RopeRef` for the format).
///
/// Dereferences to the wrapped `AttributedRope<u8, A>`, so it can be used as a rope
/// directly. Deserialization accepts both string and byte-array cells, so it reads
/// everything `Utf8RopeRef` produces.
///
#[cfg(feature = "serde")]
pub struct Utf8RopeBuf<A>(pub AttributedRope<u8, A>);

#[cfg(feature = "serde")]
impl<A> Utf8RopeBuf<A> {
    ///
    /// Unwraps the wrapped rope
    ///
    pub fn into_inner(self) -> AttributedRope<u8, A> {
        self.0
    }
}

#[cfg(feature = "serde")]
impl<A> Deref for Utf8RopeBuf<A> {
    type Target = AttributedRope<u8, A>;

    fn deref(&self) -> &AttributedRope<u8, A> {
        &self.0
    }
}

#[cfg(feature = "serde")]
impl<A> DerefMut for Utf8RopeBuf<A> {
    fn deref_mut(&mut self) -> &mut AttributedRope<u8, A> {
        &mut self.0
    }
}

#[cfg(feature = "serde")]
impl<A> From<AttributedRope<u8, A>> for Utf8RopeBuf<A> {
    fn from(rope: AttributedRope<u8, A>) -> Utf8RopeBuf<A> {
        Utf8RopeBuf(rope)
    }
}

#[cfg(feature = "serde")]
impl<A> From<Utf8RopeBuf<A>> for AttributedRope<u8, A> {
    fn from(wrapper: Utf8RopeBuf<A>) -> AttributedRope<u8, A> {
        wrapper.0
    }
}

#[cfg(feature = "serde")]
impl<A> Serialize for Utf8RopeBuf<A>
where
A:      PartialEq+Clone+Default+Serialize {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
    S:      Serializer {
        serialize_utf8_runs(&self.0, serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de, A> Deserialize<'de> for Utf8RopeBuf<A>
where
A:      PartialEq+Clone+Default+Deserialize<'de> {
    fn deserialize<D>(deserializer: D) -> Result<Utf8RopeBuf<A>, D::Error>
    where
    D:      Deserializer<'de> {
        let runs: Vec<(A, Utf8RunCells)> = Vec::deserialize(deserializer)?;
        let runs = runs.into_iter()
            .map(|(attributes, Utf8RunCells(cells))| (attributes, cells))
            .collect();

        Ok(Utf8RopeBuf(AttributedRope::from_attribute_runs(runs)))
    }
}