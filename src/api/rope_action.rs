use std::ops::{Range};

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize};

///
/// The editing action that can be performed on a rope
///
#[derive(Clone, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum RopeAction<Cell, Attribute> {
    /// Replaces a range of text in this rope. The attributes applied to 
    /// the new text will be the same as those applied to the first character 
    /// in the replaced range.
    Replace(Range<usize>, Vec<Cell>),

    /// Sets the attributes for a range of text in this rope
    SetAttributes(Range<usize>, Attribute),

    /// Sets both the attributes and the value for a range of cells
    ReplaceAttributes(Range<usize>, Vec<Cell>, Attribute)
}

#[cfg(feature = "serde")]
impl<'de, Cell, Attribute> Deserialize<'de> for RopeAction<Cell, Attribute>
where
Cell:       Deserialize<'de>,
Attribute:  Deserialize<'de> {
    fn deserialize<D>(deserializer: D) -> Result<RopeAction<Cell, Attribute>, D::Error>
    where
    D:      Deserializer<'de> {
        use serde::de::Error;

        // Deserialize into a temporary structure so that the range can be validated before use
        #[derive(Deserialize)]
        enum UncheckedRopeAction<Cell, Attribute> {
            Replace(Range<usize>, Vec<Cell>),
            SetAttributes(Range<usize>, Attribute),
            ReplaceAttributes(Range<usize>, Vec<Cell>, Attribute)
        }

        fn validate_range(range: &Range<usize>) -> Result<(), String> {
            if range.start > range.end {
                Err(format!("Invalid range: start ({}) is after end ({})", range.start, range.end))
            } else {
                Ok(())
            }
        }

        let action = match UncheckedRopeAction::<Cell, Attribute>::deserialize(deserializer)? {
            UncheckedRopeAction::Replace(range, cells) => {
                validate_range(&range).map_err(D::Error::custom)?;
                RopeAction::Replace(range, cells)
            }

            UncheckedRopeAction::SetAttributes(range, attribute) => {
                validate_range(&range).map_err(D::Error::custom)?;
                RopeAction::SetAttributes(range, attribute)
            }

            UncheckedRopeAction::ReplaceAttributes(range, cells, attribute) => {
                validate_range(&range).map_err(D::Error::custom)?;
                RopeAction::ReplaceAttributes(range, cells, attribute)
            }
        };

        Ok(action)
    }
}
