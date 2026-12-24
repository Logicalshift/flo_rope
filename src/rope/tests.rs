use crate::*;
use crate::rope::*;

#[test]
fn read_single_node() {
    let rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    assert!(rope.len() == 8);
    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn read_single_node_attributes() {
    let rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    assert!(rope.len() == 8);
    assert!(rope.read_attributes(0) == (&(), 0..8));
}

#[test]
fn read_single_node_attributes_from_middle() {
    let rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(rope.read_attributes(2) == (&(), 0..8));
}

#[test]
fn set_attributes() {
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.set_attributes(3..6, 2);

    assert!(rope.len() == 8);
    assert!(rope.read_attributes(0) == (&0, 0..3));
    assert!(rope.read_attributes(3) == (&2, 3..6));
    assert!(rope.read_attributes(6) == (&0, 6..8));
}

#[test]
fn set_attributes_on_neighboring_ranges() {
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3]);

    rope.set_attributes(1..2, 1);
    rope.set_attributes(2..3, 1);

    assert!(rope.len() == 3);
    assert!(rope.read_attributes(0) == (&0, 0..1));
    assert!(rope.read_attributes(1) == (&1, 1..3));
    assert!(rope.read_attributes(2) != (&0, 2..3));
    assert!(rope.read_attributes(2) == (&1, 2..3));
}

#[test]
fn set_attributes_overlapping_ranges() {
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6]);

    rope.set_attributes(1..3, 1);
    rope.set_attributes(2..4, 1);

    assert!(rope.len() == 6);
    assert!(rope.read_attributes(0) == (&0, 0..1));
    assert!(rope.read_attributes(1) == (&1, 1..4));
    assert!(rope.read_attributes(4) == (&0, 4..6));
}

#[test]
fn replace_attributes() {
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    assert!(rope.len() == 8);
    rope.replace_attributes(3..6, vec![9, 10], 2);

    assert!(rope.len() == 7);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![1,2,3,9,10,7,8]);

    assert!(rope.read_attributes(0) == (&0, 0..3));
    assert!(rope.read_attributes(3) == (&2, 3..5));
    assert!(rope.read_attributes(6) == (&0, 5..7));
}

#[test]
fn read_mid_range() {
    let rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(rope.read_cells(3..5).cloned().collect::<Vec<_>>() == vec![4, 5]);
}

#[test]
fn read_after_full_split() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.split_at(4);
    rope.split_at(2);
    rope.split_at(3);
    rope.split_at(1);
    rope.split_at(5);
    rope.split_at(6);
    rope.split_at(7);

    assert!(rope.len() == 8);
    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn read_after_full_split_and_join() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.split_at(4);
    rope.split_at(2);
    rope.split_at(3);
    rope.split_at(1);
    rope.split_at(5);
    rope.split_at(6);
    rope.split_at(7);

    rope.join_at(2);
    rope.join_at(1);
    rope.join_at(4);
    rope.join_at(6);
    rope.join_at(5);
    rope.join_at(7);

    assert!(rope.len() == 8);
    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn read_attributes_after_full_split() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.split_at(1);
    rope.split_at(2);
    rope.split_at(3);
    rope.split_at(4);
    rope.split_at(5);
    rope.split_at(6);
    rope.split_at(7);

    assert!(rope.read_attributes(0) == (&(), 0..8));
}

#[test]
fn remove_middle() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.replace(1..7, vec![]);

    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 8]);
    assert!(rope.len() == 2);
}

#[test]
fn join_after_partial_split() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.split_at(4);

    rope.replace(1..7, vec![]);

    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 8]);
    assert!(rope.len() == 2);
}

#[test]
fn join_after_full_split() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.split_at(1);
    rope.split_at(2);
    rope.split_at(3);
    rope.split_at(4);
    rope.split_at(5);
    rope.split_at(6);
    rope.split_at(7);

    rope.replace(1..7, vec![]);

    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 8]);
    assert!(rope.len() == 2);
}

#[test]
fn insert_and_find() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.replace(4..4, vec![9, 10, 11, 12]);

    assert!(rope.read_cells(0..12).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 9, 10, 11, 12, 5, 6, 7, 8]);

    assert!(rope.read_cells(4..8).cloned().collect::<Vec<_>>() == vec![9, 10, 11, 12]);
    assert!(rope.read_cells(8..12).cloned().collect::<Vec<_>>() == vec![5, 6, 7, 8]);
    assert!(rope.read_cells(0..4).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4]);

    assert!(rope.len() == 12);
}

#[test]
fn insert_and_find_after_full_split() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    rope.split_at(1);
    rope.split_at(2);
    rope.split_at(3);
    rope.split_at(4);
    rope.split_at(5);
    rope.split_at(6);
    rope.split_at(7);

    rope.replace(4..4, vec![9, 10, 11, 12]);

    assert!(rope.read_cells(0..12).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 9, 10, 11, 12, 5, 6, 7, 8]);

    assert!(rope.read_cells(4..8).cloned().collect::<Vec<_>>() == vec![9, 10, 11, 12]);
    assert!(rope.read_cells(8..12).cloned().collect::<Vec<_>>() == vec![5, 6, 7, 8]);
    assert!(rope.read_cells(0..4).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4]);

    assert!(rope.len() == 12);
}

#[test]
fn append_at_middle_of_attribute_range() {
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    assert!(rope.len() == 8);
    rope.replace_attributes(3..6, vec![9, 10], 2);
    rope.replace(4..4, vec![11, 12]);

    assert!(rope.len() == 9);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![1,2,3,9,11,12,10,7,8]);

    assert!(rope.read_attributes(0) == (&0, 0..3));
    assert!(rope.read_attributes(3) == (&2, 3..7));
    assert!(rope.read_attributes(7) == (&0, 7..9));
}

#[test]
fn append_at_end_of_attribute_range() {
    // If replace() is called at a point that is between two ranges, we take the attributes from the left rather than the right
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    assert!(rope.len() == 8);
    rope.replace_attributes(3..6, vec![9, 10], 2);
    rope.replace(5..5, vec![11, 12]);

    assert!(rope.len() == 9);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![1,2,3,9,10,11,12,7,8]);

    assert!(rope.read_attributes(0) == (&0, 0..3));
    assert!(rope.read_attributes(3) == (&2, 3..7));
    assert!(rope.read_attributes(7) == (&0, 7..9));
}

#[test]
fn replace_at_end_of_attribute_range() {
    // If replace() is called at a point that is between two ranges, we take the attributes from the left rather than the right
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    assert!(rope.len() == 8);
    rope.replace_attributes(3..6, vec![9, 10], 2);
    rope.replace(5..7, vec![11, 12]);

    assert!(rope.len() == 7);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![1,2,3,9,10,11,12]);

    assert!(rope.read_attributes(0) == (&0, 0..3));
    assert!(rope.read_attributes(3) == (&2, 3..7));
}

#[test]
fn insert_after_deleting_all_inherits_deleted_attribute() {
    // Quirk: attributes are taken from the cell to the left of the replacement point. When the
    // rope has been emptied, the value should be the default attribute (there is no cell to the
    // left), but instead the attribute of the last cell that was deleted is retained. This means
    // an insertion into an empty rope can unexpectedly pick up an attribute that was applied
    // before the rope was cleared.
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4]);

    // Set an attribute on the last cell, then delete the entire rope
    rope.set_attributes(3..4, 7);
    rope.replace(0..4, vec![]);
    assert!(rope.len() == 0);

    // Inserting into the now-empty rope should use the default attribute, but instead inherits
    // the attribute of the deleted cell
    rope.replace(0..0, vec![9, 10]);

    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![9, 10]);
    assert!(rope.read_attributes(0) == (&0, 0..2), "Inserted cells inherited a deleted attribute: {:?}", rope.read_attributes(0));
}

#[test]
fn utf_from_string() {
    let rope = AttributedRope::<_, ()>::from_str("Test");
    assert!(rope.to_string_lossy() == "Test".to_string());
}

#[test]
fn extend_rope() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3]);
    rope.extend(vec![4,5,6]);
    assert!(rope.read_cells(0..6).cloned().collect::<Vec<_>>() == vec![1,2,3,4,5,6]);
}

#[test]
fn extend_rope_references() {
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3]);
    rope.extend(&vec![4,5,6]);
    assert!(rope.read_cells(0..6).cloned().collect::<Vec<_>>() == vec![1,2,3,4,5,6]);
}

#[test]
fn equal_cells() {
    let rope1 = AttributedRope::<_, ()>::from(vec![1, 2, 3]);
    let rope2 = AttributedRope::<_, ()>::from(vec![1, 2, 3]);

    assert!(rope1 == rope2);
}

#[test]
fn equal_attributes() {
    let mut rope1 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);
    let mut rope2 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);

    rope1.set_attributes(1..3, 1);
    rope2.set_attributes(1..3, 1);

    assert!(rope1 == rope2);
    assert!(rope2 == rope1);
}

#[test]
fn equal_attributes_ranges() {
    let mut rope1 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);
    let mut rope2 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);

    rope1.set_attributes(1..3, 1);
    rope2.set_attributes(1..2, 1);
    rope2.set_attributes(2..3, 1);

    assert!(rope1 == rope2);
    assert!(rope2 == rope1);
}

#[test]
fn unequal_cells() {
    let rope1 = AttributedRope::<_, ()>::from(vec![1, 2, 3]);
    let rope2 = AttributedRope::<_, ()>::from(vec![1, 2, 4]);

    assert!(rope1 != rope2);
    assert!(rope2 != rope1);
}

#[test]
fn unequal_length() {
    let rope1 = AttributedRope::<_, ()>::from(vec![1, 2, 3]);
    let rope2 = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4]);

    assert!(rope1 != rope2);
    assert!(rope2 != rope1);
}

#[test]
fn unequal_attribute_ranges() {
    let mut rope1 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);
    let mut rope2 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);

    rope1.set_attributes(1..3, 1);
    rope2.set_attributes(1..2, 1);

    assert!(rope1 != rope2);
    assert!(rope2 != rope1);
}

#[test]
fn unequal_attribute_values() {
    let mut rope1 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);
    let mut rope2 = AttributedRope::<_, i64>::from(vec![1, 2, 3]);

    rope1.set_attributes(1..3, 1);
    rope2.set_attributes(1..3, 2);

    assert!(rope1 != rope2);
    assert!(rope2 != rope1);
}

#[cfg(feature = "serde")]
mod serde_tests {
    use super::*;

    #[test]
    fn serde_round_trip_empty_rope() {
        let rope = AttributedRope::<u8, ()>::new();

        let serialized   = serde_json::to_string(&rope).unwrap();
        let deserialized: AttributedRope<u8, ()> = serde_json::from_str(&serialized).unwrap();

        // Note: the PartialEq implementation does not support empty ropes, so compare contents directly
        assert!(deserialized.len() == 0);
        assert!(deserialized.read_cells(0..0).count() == 0);
    }

    #[test]
    fn serde_round_trip_single_node() {
        let rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5]);

        let serialized   = serde_json::to_string(&rope).unwrap();
        let deserialized: AttributedRope<u8, ()> = serde_json::from_str(&serialized).unwrap();

        assert!(rope == deserialized);
        assert!(deserialized.read_cells(0..5).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn serde_round_trip_after_edits() {
        let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

        rope.set_attributes(3..6, 2);
        rope.replace(2..4, vec![9, 10]);
        rope.replace_attributes(0..1, vec![42], 1);

        let serialized   = serde_json::to_string(&rope).unwrap();
        let deserialized: AttributedRope<u8, i64> = serde_json::from_str(&serialized).unwrap();

        assert!(rope == deserialized);

        // The deserialized rope should also support further editing
        let mut edited = deserialized;
        edited.replace(0..edited.len(), vec![]);
        assert!(edited.len() == 0);
    }

    #[test]
    fn serde_round_trip_after_splits() {
        let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

        rope.split_at(4);
        rope.split_at(2);
        rope.split_at(6);

        let serialized   = serde_json::to_string(&rope).unwrap();
        let deserialized: AttributedRope<u8, ()> = serde_json::from_str(&serialized).unwrap();

        assert!(rope == deserialized);
        assert!(deserialized.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn serde_round_trip_rope_action() {
        let action = RopeAction::ReplaceAttributes(2..5, vec![1u8, 2, 3], 7i64);

        let serialized   = serde_json::to_string(&action).unwrap();
        let deserialized: RopeAction<u8, i64> = serde_json::from_str(&serialized).unwrap();

        assert!(action == deserialized);
    }

    #[test]
    fn serde_rejects_invalid_action_range() {
        // Ranges with start > end are invalid: applying such an action to a rope
        // panics (e.g. inside Vec::splice for Replace).
        let invalid_actions = [
            r#"{"Replace":[{"start":5,"end":2},[9]]}"#,
            r#"{"SetAttributes":[{"start":5,"end":2},null]}"#,
            r#"{"ReplaceAttributes":[{"start":5,"end":2},[9],null]}"#,
        ];

        for json in invalid_actions {
            let result: Result<RopeAction<u8, ()>, _> = serde_json::from_str(json);
            assert!(result.is_err(),
                "Deserialization should reject a RopeAction range with start > end: {}", json);
        }
    }

    #[test]
    fn serde_rejects_malformed_format() {
        // The format is a list of [ <attribute>, [ <cells> ] ] runs; anything else is rejected
        assert!(serde_json::from_str::<AttributedRope<u8, i64>>(r#"[[5]]"#).is_err(),
            "a run without its cell list should be rejected");
        assert!(serde_json::from_str::<AttributedRope<u8, i64>>(r#"[[5,[1,2]]"#).is_err(),
            "truncated JSON should be rejected");
        assert!(serde_json::from_str::<AttributedRope<u8, i64>>(r#"[5,[1,2]]"#).is_err(),
            "a bare run (not wrapped in a list of runs) should be rejected");
        assert!(serde_json::from_str::<AttributedRope<u8, i64>>(r#"{"nodes":[],"root_node_idx":0,"free_nodes":[]}"#).is_err(),
            "the old internal-structure format should no longer be accepted");
    }

    // Format-compatibility fixtures: this hard-coded JSON must always deserialize to the
    // same rope. If these tests fail, the serialized format has changed — only update the
    // fixtures when a format change is intended (the generating operations are documented
    // so the fixture can be regenerated).

    #[test]
    fn serde_format_fixture_branched_rope() {
        // Generated by: AttributedRope::<u8, i64>::from(vec![1,2,3,4,5,6,7,8]),
        // split_at(4), set_attributes(0..2, 5), replace(6..8, vec![])
        // Covers: multiple attribute runs with different (including non-default) attributes.
        // The format is a list of runs: [ [ <attribute>, [ <cells> ] ], ... ]
        let json = r#"[[5,[1,2]],[0,[3,4,5,6]]]"#;

        let rope: AttributedRope<u8, i64> = serde_json::from_str(json)
            .expect("hard-coded format fixture must keep deserializing");

        assert!(rope.len() == 6);
        assert!(rope.read_cells(0..6).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 4, 5, 6]);
        assert!(rope.read_attributes(0) == (&5, 0..2));
        assert!(rope.read_attributes(2) == (&0, 2..6));

        // Re-serializing must reproduce the fixture exactly, so format drift is caught
        // in both directions
        assert_eq!(serde_json::to_string(&rope).unwrap(), json,
            "serialized format drifted from the hard-coded fixture");
    }

    #[test]
    fn serde_format_fixture_freed_nodes() {
        // Generated by: AttributedRope::<u8, i64>::from(vec![1,2,3,4,5,6,7,8]),
        // split_at(4), replace(0..4, vec![])
        // Covers: a single attribute run with the default attribute.
        let json = r#"[[0,[5,6,7,8]]]"#;

        let rope: AttributedRope<u8, i64> = serde_json::from_str(json)
            .expect("hard-coded format fixture must keep deserializing");

        assert!(rope.len() == 4);
        assert!(rope.read_cells(0..4).cloned().collect::<Vec<_>>() == vec![5, 6, 7, 8]);
        assert!(rope.read_attributes(0) == (&0, 0..4));

        assert_eq!(serde_json::to_string(&rope).unwrap(), json,
            "serialized format drifted from the hard-coded fixture");
    }

    // Tests for the Utf8RopeRef/Utf8RopeBuf adapters, which serialize the cells of u8-cell
    // ropes as strings where they form valid UTF-8

    #[test]
    fn serde_utf8_adapter_serializes_valid_runs_as_strings() {
        let mut rope = AttributedRope::<u8, i64>::new();
        rope.replace(0..0, "hello".bytes());
        rope.set_attributes(0..2, 7);

        let json = serde_json::to_string(&Utf8RopeRef(&rope)).unwrap();
        assert_eq!(json, r#"[[7,"he"],[0,"llo"]]"#);
    }

    #[test]
    fn serde_utf8_adapter_falls_back_to_byte_arrays() {
        // Setting attributes on byte 1 of "héllo" splits the 2-byte 'é' across runs, so
        // those runs aren't valid UTF-8 on their own and must fall back to byte arrays
        // (serializing them as strings would corrupt the data)
        let mut rope = AttributedRope::<u8, i64>::new();
        rope.replace(0..0, "héllo".bytes());
        rope.set_attributes(1..2, 7);

        let json = serde_json::to_string(&Utf8RopeRef(&rope)).unwrap();
        assert_eq!(json, r#"[[0,"h"],[7,[195]],[0,[169,108,108,111]]]"#);
    }

    #[test]
    fn serde_utf8_adapter_round_trip() {
        // Mix of valid-UTF-8 runs (strings) and mid-codepoint runs (byte arrays)
        let mut rope = AttributedRope::<u8, i64>::new();
        rope.replace(0..0, "héllo wörld".bytes());
        rope.set_attributes(1..2, 7);       // splits the 'é'
        rope.set_attributes(8..10, 3);      // covers the whole 'ö'

        let json = serde_json::to_string(&Utf8RopeRef(&rope)).unwrap();
        let Utf8RopeBuf(deserialized) = serde_json::from_str::<Utf8RopeBuf<i64>>(&json).unwrap();

        // Same contents and attributes (PartialEq compares meaning, not structure)
        assert!(rope == deserialized);

        // Re-serializing the rebuilt rope is stable
        assert_eq!(serde_json::to_string(&Utf8RopeRef(&deserialized)).unwrap(), json);
    }

    #[test]
    fn serde_utf8_adapter_deserializes_strings_and_arrays() {
        // Hand-written input mixing string and byte-array cells
        let json = r#"[[0,"h"],[7,[195]],[0,[169,108,108,111]]]"#;
        let Utf8RopeBuf(rope) = serde_json::from_str::<Utf8RopeBuf<i64>>(json).unwrap();

        assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == "héllo".bytes().collect::<Vec<_>>());
        assert!(rope.read_attributes(0) == (&0, 0..1));
        assert!(rope.read_attributes(1) == (&7, 1..2));
        assert!(rope.read_attributes(2) == (&0, 2..6));
    }

    #[test]
    fn serde_utf8_adapter_empty_rope() {
        let rope = AttributedRope::<u8, i64>::new();
        assert_eq!(serde_json::to_string(&Utf8RopeRef(&rope)).unwrap(), r#"[]"#);

        let Utf8RopeBuf(deserialized) = serde_json::from_str::<Utf8RopeBuf<i64>>(r#"[]"#).unwrap();
        assert!(deserialized.len() == 0);
    }

    #[test]
    fn serde_utf8_adapter_buf_derefs_to_rope() {
        // Utf8RopeBuf can be used as a rope directly via Deref/DerefMut
        let mut buf = Utf8RopeBuf::from(AttributedRope::<u8, i64>::new());
        buf.replace(0..0, "hello".bytes());

        assert!(buf.len() == 5);
        assert!(buf.to_string_lossy() == "hello");

        let rope: AttributedRope<u8, i64> = buf.into_inner();
        assert!(rope.len() == 5);
    }
}
