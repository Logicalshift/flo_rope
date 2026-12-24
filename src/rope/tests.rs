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
    fn serde_rejects_out_of_range_root_node() {
        let rope = AttributedRope::<u8, ()>::from(vec![1, 2, 3]);
        let mut value: serde_json::Value = serde_json::to_value(&rope).unwrap();

        value["root_node_idx"] = serde_json::json!(99);

        let result: Result<AttributedRope<u8, ()>, _> = serde_json::from_value(value);
        assert!(result.is_err());
    }

    #[test]
    fn serde_rejects_incorrect_branch_length() {
        let mut rope = AttributedRope::<u8, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        rope.split_at(4);

        let mut value: serde_json::Value = serde_json::to_value(&rope).unwrap();

        // Find the branch node and corrupt its length
        let nodes = value["nodes"].as_array_mut().unwrap();
        let branch = nodes.iter_mut()
            .find(|node| node.get("Branch").is_some())
            .expect("Rope should contain a branch node");
        branch["Branch"]["length"] = serde_json::json!(999);

        let result: Result<AttributedRope<u8, ()>, _> = serde_json::from_value(value);
        assert!(result.is_err());
    }

    #[test]
    fn serde_rejects_non_empty_free_node() {
        let mut rope = AttributedRope::<u8, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        rope.split_at(4);
        rope.replace(0..4, vec![]);

        let mut value: serde_json::Value = serde_json::to_value(&rope).unwrap();

        // Mark a non-empty node as free (node 2 is the remaining leaf node after the split and replace)
        let free_nodes = value["free_nodes"].as_array_mut().unwrap();
        free_nodes.push(serde_json::json!(2));

        let result: Result<AttributedRope<u8, ()>, _> = serde_json::from_value(value);
        assert!(result.is_err());
    }

    #[test]
    fn serde_round_trip_rope_action() {
        let action = RopeAction::ReplaceAttributes(2..5, vec![1u8, 2, 3], 7i64);

        let serialized   = serde_json::to_string(&action).unwrap();
        let deserialized: RopeAction<u8, i64> = serde_json::from_str(&serialized).unwrap();

        assert!(action == deserialized);
    }

    // The following tests cover validation gaps: they assert the behaviour we want
    // (rejection of malformed input) and currently FAIL against the existing validation.

    #[test]
    fn serde_rejects_inconsistent_parent() {
        let mut rope = AttributedRope::<u8, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        rope.split_at(4);

        let mut value: serde_json::Value = serde_json::to_value(&rope).unwrap();

        // Find the leaf nodes and point one leaf's parent at another leaf instead of
        // the branch that actually references it. Editing operations walk parent
        // pointers (replace_cells, join_to_right, correct_branch_length), so a rope
        // with inconsistent parents panics or silently corrupts lengths on the next
        // edit.
        let nodes = value["nodes"].as_array().unwrap();
        let leaf_indices: Vec<usize> = nodes.iter().enumerate()
            .filter(|(_, node)| node.get("Leaf").is_some())
            .map(|(idx, _)| idx)
            .collect();
        assert!(leaf_indices.len() >= 2, "Test requires at least two leaf nodes");

        let wrong_parent = leaf_indices[1];
        value["nodes"][leaf_indices[0]]["Leaf"][0] = serde_json::json!(wrong_parent);

        let result: Result<AttributedRope<u8, ()>, _> = serde_json::from_value(value);
        assert!(result.is_err(),
            "Deserialization should reject a node whose parent pointer does not match the branch that references it");
    }

    #[test]
    fn serde_rejects_duplicate_free_nodes() {
        let mut rope = AttributedRope::<u8, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        rope.split_at(4);
        rope.replace(0..4, vec![]);

        let mut value: serde_json::Value = serde_json::to_value(&rope).unwrap();

        // Duplicate an entry in the free node list. store_new_node pops from this
        // list, so a duplicated index is allocated twice and the second allocation
        // overwrites a live node.
        let free_nodes = value["free_nodes"].as_array().unwrap();
        assert!(!free_nodes.is_empty(), "Test requires at least one free node");
        let duplicate = free_nodes[0].clone();
        value["free_nodes"].as_array_mut().unwrap().push(duplicate);

        let result: Result<AttributedRope<u8, ()>, _> = serde_json::from_value(value);
        assert!(result.is_err(),
            "Deserialization should reject duplicate entries in the free node list");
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

    // Format-compatibility fixtures: this hard-coded JSON must always deserialize to the
    // same rope. If these tests fail, the serialized format has changed — only update the
    // fixtures when a format change is intended (the generating operations are documented
    // so the fixture can be regenerated).

    #[test]
    fn serde_format_fixture_branched_rope() {
        // Generated by: AttributedRope::<u8, i64>::from(vec![1,2,3,4,5,6,7,8]),
        // split_at(4), set_attributes(0..2, 5), replace(6..8, vec![])
        // Covers: nested Branch nodes (null and non-null parents), Leaf nodes with parent
        // indices, non-default attribute values and branch lengths.
        let json = r#"{"nodes":[{"Branch":{"left":1,"right":2,"length":6,"parent":null}},{"Branch":{"left":3,"right":4,"length":4,"parent":0}},{"Leaf":[0,[5,6],0]},{"Leaf":[1,[1,2],5]},{"Leaf":[1,[3,4],0]}],"root_node_idx":0,"free_nodes":[]}"#;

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
        // Covers: Empty nodes, a non-empty free_nodes list and a non-zero root_node_idx.
        let json = r#"{"nodes":["Empty","Empty",{"Leaf":[null,[5,6,7,8],0]}],"root_node_idx":2,"free_nodes":[1,0]}"#;

        let rope: AttributedRope<u8, i64> = serde_json::from_str(json)
            .expect("hard-coded format fixture must keep deserializing");

        assert!(rope.len() == 4);
        assert!(rope.read_cells(0..4).cloned().collect::<Vec<_>>() == vec![5, 6, 7, 8]);
        assert!(rope.read_attributes(0) == (&0, 0..4));

        assert_eq!(serde_json::to_string(&rope).unwrap(), json,
            "serialized format drifted from the hard-coded fixture");
    }
}
