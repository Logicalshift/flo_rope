use crate::*;
use crate::rope::*;
use super::attributed_rope::*;
use super::node::*;

struct CloneCountedCell {
    value:              usize,
    clone_count:        std::rc::Rc<std::cell::Cell<usize>>,
}

impl Clone for CloneCountedCell {
    fn clone(&self) -> Self {
        self.clone_count.set(self.clone_count.get() + 1);

        CloneCountedCell {
            value:          self.value,
            clone_count:    std::rc::Rc::clone(&self.clone_count),
        }
    }
}

fn assert_leaf_sizes<Cell, Attribute>(rope: &AttributedRope<Cell, Attribute>) {
    for node in &rope.nodes {
        if let RopeNode::Leaf(_, cells, _) = node {
            assert!(cells.len() <= MAX_LEAF_LENGTH,
                "Leaf contains {} cells, exceeding the maximum of {}", cells.len(), MAX_LEAF_LENGTH);
        }
    }
}

fn assert_avl<Cell, Attribute>(rope: &AttributedRope<Cell, Attribute>)
where
    Cell:       Clone,
    Attribute:  PartialEq + Clone + Default
{
    rope.verify_tree("AVL test assertion");

    let leaves = rope.leaf_count();
    let depth  = rope.depth();
    assert_eq!(rope.cached_height() as usize, depth, "Cached height differs from actual depth");

    if leaves > 1 {
        let log_leaves = (usize::BITS - (leaves - 1).leading_zeros()) as usize;
        assert!(depth <= 2 * log_leaves,
            "Depth {} is not logarithmic in {} leaves", depth, leaves);
    }
}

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
fn multi_leaf_replace_preserves_boundary_cells_and_inherited_attributes() {
    let mut rope = AttributedRope::<_, usize>::from((0..8).collect::<Vec<_>>());
    for cell in 0..8 {
        rope.set_attributes(cell..(cell+1), cell + 1);
    }

    rope.replace(2..6, vec![42]);

    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![0, 1, 42, 6, 7]);
    for (pos, expected_attribute) in [1, 2, 3, 7, 8].into_iter().enumerate() {
        let (attribute, extent) = rope.read_attributes(pos);
        assert_eq!(*attribute, expected_attribute);
        assert_eq!(extent, pos..(pos+1));
    }
}

#[test]
fn multi_leaf_replace_attributes_from_empty_insertion_leaf() {
    let mut rope = AttributedRope::<_, usize>::from((0..8).collect::<Vec<_>>());
    for cell in 0..8 {
        rope.set_attributes(cell..(cell+1), cell + 1);
    }

    // Different attributes at a non-boundary start create an empty insertion leaf. The new
    // traversal must consume new cells there while deleting the original range to its right.
    rope.replace_attributes(2..6, vec![42], 9);

    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![0, 1, 42, 6, 7]);
    for (pos, expected_attribute) in [1, 2, 9, 7, 8].into_iter().enumerate() {
        assert_eq!(*rope.read_attributes(pos).0, expected_attribute);
    }
}

#[test]
fn multi_leaf_replace_matches_model_for_all_small_ranges() {
    for leaf_layout in 0..2 {
            for explicit_attributes in [false, true] {
                for start in 0..=8 {
                    for end in start..=8 {
                        for replacement_len in [0, 1, 3] {
                            let mut rope = AttributedRope::<_, usize>::from((0..8).collect::<Vec<_>>());
                            let mut model = (0..8).map(|cell| (cell, 0usize)).collect::<Vec<_>>();

                            if leaf_layout == 0 {
                                // One cell per leaf.
                                for cell in 0..8 {
                                    rope.set_attributes(cell..(cell+1), cell + 1);
                                    model[cell].1 = cell + 1;
                                }
                            } else {
                                // Multi-cell boundary leaves exercise partial deletes at both ends.
                                for (range_start, range_end, attribute) in [(0, 3, 1), (3, 6, 2), (6, 8, 3)] {
                                    rope.set_attributes(range_start..range_end, attribute);
                                    for cell in range_start..range_end {
                                        model[cell].1 = attribute;
                                    }
                                }
                            }

                            let new_cells = (100..(100+replacement_len)).collect::<Vec<_>>();
                            let attribute = if explicit_attributes {
                                99
                            } else if start < end {
                                model[start].1
                            } else if start == 0 {
                                model[0].1
                            } else {
                                model[start-1].1
                            };

                            if explicit_attributes {
                                rope.replace_attributes(start..end, new_cells.clone(), attribute);
                            } else {
                                rope.replace(start..end, new_cells.clone());
                            }
                            model.splice(start..end, new_cells.into_iter().map(|cell| (cell, attribute)));

                            let context = format!("layout={leaf_layout}, explicit={explicit_attributes}, range={start}..{end}, replacement_len={replacement_len}");
                            assert_eq!(
                                rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>(),
                                model.iter().map(|(cell, _)| *cell).collect::<Vec<_>>(),
                                "Cells differed for {context}"
                            );

                            for pos in 0..model.len() {
                                let (actual_attribute, extent) = rope.read_attributes(pos);
                                assert_eq!(*actual_attribute, model[pos].1, "Attribute differed at {pos} for {context}");

                                assert!(extent.start <= pos && pos < extent.end && extent.end <= model.len(),
                                    "Invalid extent {extent:?} at {pos} for {context}");
                                assert!(model[extent.start..extent.end].iter().all(|(_, attribute)| *attribute == model[pos].1),
                                    "Extent contained a different attribute at {pos} for {context}");
                            }
                        }
                    }
                }
        }
    }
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
    // An empty replacement has no first replaced cell; retain the existing left-hand
    // inheritance rule for insertions at a boundary.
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
    // A non-empty replacement inherits attributes from its first replaced cell, which is
    // in the range to the right when the replacement starts at an attribute boundary.
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);

    assert!(rope.len() == 8);
    rope.replace_attributes(3..6, vec![9, 10], 2);
    rope.replace(5..7, vec![11, 12]);

    assert!(rope.len() == 7);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![1,2,3,9,10,11,12]);

    assert!(rope.read_attributes(0) == (&0, 0..3));
    assert!(rope.read_attributes(3) == (&2, 3..5));
    assert!(rope.read_attributes(5) == (&0, 5..7));
}

#[test]
fn replace_at_attribute_boundary_after_split_uses_first_replaced_cell_attributes() {
    let mut rope = AttributedRope::<_, i64>::from((0..80).collect::<Vec<_>>());
    rope.set_attributes(0..40, 10);
    rope.set_attributes(40..80, 20);

    // The right-hand leaf is larger than SPLIT_LENGTH, so this exercises the split path
    // as well as the boundary leaf selection.
    rope.replace(40..41, vec![99]);

    assert!(rope.read_cells(40..41).cloned().collect::<Vec<_>>() == vec![99]);
    assert!(rope.read_attributes(39) == (&10, 0..40));
    assert!(rope.read_attributes(40) == (&20, 40..80));
}

#[test]
fn replace_attributes_at_boundary_keeps_explicit_attributes() {
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4]);
    rope.set_attributes(0..2, 10);

    // The left leaf already has attribute 10, but the first replaced cell has attribute 0.
    // ReplaceAttributes must still apply its explicit attribute rather than inheriting 0.
    rope.replace_attributes(2..3, vec![9], 10);

    assert!(rope.read_cells(0..4).cloned().collect::<Vec<_>>() == vec![1, 2, 9, 4]);
    assert!(rope.read_attributes(2) == (&10, 0..3));
    assert!(rope.read_attributes(3) == (&0, 3..4));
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
fn equal_empty() {
    let rope1 = AttributedRope::<u8, i64>::new();
    let rope2 = AttributedRope::<u8, i64>::new();

    assert!(rope1 == rope2);

    let mut rope3 = AttributedRope::<u8, i64>::from(vec![1, 2, 3]);
    rope3.set_attributes(0..3, 42);
    rope3.replace(0..3, vec![]);

    assert!(rope1 == rope3);
    assert!(rope3 == rope1);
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

#[test]
fn from_builds_bounded_leaves_at_boundaries() {
    for cell_count in [0, 1, MAX_LEAF_LENGTH - 1, MAX_LEAF_LENGTH, MAX_LEAF_LENGTH + 1,
                       MAX_LEAF_LENGTH * 2, MAX_LEAF_LENGTH * 2 + 1] {
        let cells = (0..cell_count).collect::<Vec<_>>();

        reset_cap_leaf_size_calls();
        let rope = AttributedRope::<_, ()>::from(cells.clone());

        assert_eq!(cap_leaf_size_calls(), 0, "Construction used the oversized-leaf capping path");
        let expected_leaves = if cell_count == 0 { 1 } else { 1 + (cell_count - 1) / MAX_LEAF_LENGTH };
        assert_eq!(rope.leaf_count(), expected_leaves, "Unexpected leaf count for {} cells", cell_count);
        assert_leaf_sizes(&rope);
        assert!(rope.read_cells(0..cell_count).cloned().collect::<Vec<_>>() == cells);
    }
}

#[test]
fn from_streams_unknown_size_input_into_bounded_chunks() {
    for cell_count in [MAX_LEAF_LENGTH * 2, MAX_LEAF_LENGTH * 2 + 3] {
        let expected = (0..cell_count).collect::<Vec<_>>();
        let mut values = expected.clone().into_iter();
        let stream = std::iter::from_fn(move || values.next());

        reset_cap_leaf_size_calls();
        let rope = AttributedRope::<_, ()>::from(stream);

        let expected_leaves = 1 + (cell_count - 1) / MAX_LEAF_LENGTH;
        let expected_depth = (usize::BITS - (expected_leaves - 1).leading_zeros()) as usize;
        assert_eq!(cap_leaf_size_calls(), 0);
        assert_eq!(rope.leaf_count(), expected_leaves);
        assert_eq!(rope.depth(), expected_depth);
        assert_leaf_sizes(&rope);
        assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == expected);
    }
}

#[test]
fn repeated_appends_cap_leaf_sizes() {
    let cell_count = MAX_LEAF_LENGTH * 4 + 7;
    let mut rope   = AttributedRope::<_, ()>::new();

    reset_avl_rotation_count();
    for cell in 0..cell_count {
        let pos = rope.len();
        rope.replace(pos..pos, vec![cell]);
    }

    assert_leaf_sizes(&rope);
    assert_avl(&rope);
    assert!(avl_rotation_count() > 0, "Capping append paths never required a rotation");
    assert!(rope.leaf_count() > 1, "Appending should not leave one unbounded leaf");
    assert!(rope.read_cells(0..cell_count).cloned().collect::<Vec<_>>() == (0..cell_count).collect::<Vec<_>>());
}

#[test]
fn automatic_rebalancing_balances_appends_and_prepends() {
    const COUNT: u64 = 512;

    for prepend in [false, true] {
        let mut rope = AttributedRope::<u64, u64>::new();
        reset_avl_rotation_count();

        for value in 0..COUNT {
            if prepend {
                rope.replace_attributes(0..0, std::iter::once(value), value + 1);
            } else {
                let pos = rope.len();
                rope.replace_attributes(pos..pos, std::iter::once(value), value + 1);
            }

            if value % 64 == 0 {
                assert_avl(&rope);
            }
        }

        assert_avl(&rope);
        assert!(avl_rotation_count() > 0, "No rotations performed for prepend={}", prepend);

        let expected = if prepend {
            (0..COUNT).rev().collect::<Vec<_>>()
        } else {
            (0..COUNT).collect::<Vec<_>>()
        };
        assert!(rope.read_cells(0..COUNT as usize).cloned().collect::<Vec<_>>() == expected);
        for (pos, value) in expected.into_iter().enumerate() {
            assert_eq!(rope.read_attributes(pos).0, &(value + 1));
        }
    }
}

#[test]
fn bulk_insert_links_balanced_subtree_and_preserves_attributes() {
    let inserted = (0..MAX_LEAF_LENGTH * 2 + 3).collect::<Vec<_>>();
    let mut rope = AttributedRope::<_, i64>::from(vec![1, 2, 3, 4]);
    rope.set_attributes(0..4, 5);

    reset_cap_leaf_size_calls();
    rope.replace(2..2, inserted.clone());

    assert_eq!(cap_leaf_size_calls(), 0, "Large insertion used the oversized-leaf capping path");

    let mut expected = vec![1, 2];
    expected.extend(inserted);
    expected.extend(vec![3, 4]);

    assert_leaf_sizes(&rope);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == expected);
    assert!(rope.read_attributes(0) == (&5, 0..rope.len()));
}

#[test]
fn bulk_replace_attributes_links_balanced_subtree() {
    let inserted = (0..MAX_LEAF_LENGTH * 2 + 3).collect::<Vec<_>>();
    let mut rope = AttributedRope::<_, i64>::new();

    reset_cap_leaf_size_calls();
    rope.replace_attributes(0..0, inserted.clone(), 7);

    assert_eq!(cap_leaf_size_calls(), 0, "Large attributed insertion used the oversized-leaf capping path");

    assert_leaf_sizes(&rope);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == inserted);
    assert!(rope.read_attributes(0) == (&7, 0..rope.len()));
}

#[test]
fn bulk_insert_into_empty_rope_builds_a_balanced_subtree() {
    let inserted = (0..MAX_LEAF_LENGTH * 2).collect::<Vec<_>>();
    let mut rope = AttributedRope::<_, ()>::new();

    reset_cap_leaf_size_calls();
    rope.replace(0..0, inserted.clone());

    assert_eq!(cap_leaf_size_calls(), 0);
    assert_eq!(rope.leaf_count(), 2);
    assert_eq!(rope.depth(), 1);
    assert_leaf_sizes(&rope);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == inserted);
}

#[test]
fn large_insert_with_unknown_size_hint_preserves_contents() {
    let inserted = (0..MAX_LEAF_LENGTH * 2 + 3).collect::<Vec<_>>();
    let mut rope = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4]);
    let mut values = inserted.clone().into_iter();
    let unknown_size = std::iter::from_fn(move || values.next());

    rope.replace(2..2, unknown_size);

    let mut expected = vec![1, 2];
    expected.extend(inserted);
    expected.extend(vec![3, 4]);

    assert_leaf_sizes(&rope);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == expected);
}

#[test]
fn joining_leaves_caps_the_result() {
    let cells = (0..MAX_LEAF_LENGTH * 2).collect::<Vec<_>>();
    let mut rope = AttributedRope::<_, ()>::from(cells.clone());
    assert_eq!(rope.leaf_count(), 2);

    rope.join_at(0);

    assert_leaf_sizes(&rope);
    assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == cells);
}

#[test]
fn multi_leaf_replace_visits_each_branch_once() {
    const RUN_COUNT: usize = 64;

    let mut rope = AttributedRope::<usize, usize>::new();
    for cell in 0..RUN_COUNT {
        let pos = rope.len();
        rope.replace_attributes(pos..pos, vec![cell], cell);
    }
    assert_avl(&rope);

    reset_edit_branch_visits();
    rope.replace(0..RUN_COUNT, vec![]);

    // A full binary tree with RUN_COUNT leaves has RUN_COUNT-1 branches. The post-order edit
    // visits each once; the old per-leaf parent updates and joins revisit them quadratically.
    assert_eq!(edit_branch_visits(), RUN_COUNT - 1);
    assert_eq!(rope.len(), 0);
    assert_eq!(rope.leaf_count(), 1);
    assert_eq!(rope.read_attributes(0), (&0, 0..0));
}

#[test]
fn capping_does_not_clone_cells() {
    let clone_count = std::rc::Rc::new(std::cell::Cell::new(0));
    let cells = (0..MAX_LEAF_LENGTH * 2 + 1).map(|value| CloneCountedCell {
        value,
        clone_count:    std::rc::Rc::clone(&clone_count),
    }).collect::<Vec<_>>();

    let rope = AttributedRope::<_, usize>::from(cells);
    assert!(clone_count.get() == 0, "Capping leaves cloned {} cells", clone_count.get());

    assert!(rope.read_cells(0..rope.len()).map(|cell| cell.value).collect::<Vec<_>>()
        == (0..MAX_LEAF_LENGTH * 2 + 1).collect::<Vec<_>>());
    assert!(clone_count.get() == 0,
        "Capping cloned {} cells instead of moving them", clone_count.get());
}

#[test]
fn leaf_cap_random_edits_match_model() {
    // Deterministic mixed edits compare both cells and attributes with a simple Vec model
    let mut random = 0x4d595df4d0f33173u64;
    let mut next_random = || {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (random >> 32) as usize
    };

    let initial = (0..MAX_LEAF_LENGTH + 17).collect::<Vec<_>>();
    let mut rope = AttributedRope::<_, usize>::from(initial.clone());
    let mut model = initial.into_iter().map(|cell| (cell, 0usize)).collect::<Vec<_>>();

    // Long enough to cover multi-leaf edits that change a subtree height by more than
    // one; those require further repair after the first rotation.
    for step in 0..3000 {
        if model.len() > MAX_LEAF_LENGTH * 2 {
            let start = next_random() % (model.len() - MAX_LEAF_LENGTH);
            let end = model.len();
            rope.replace(start..end, vec![]);
            model.drain(start..end);
        } else {
            let start = next_random() % (model.len() + 1);
            let end = start + next_random() % (model.len() - start + 1);
            let action = next_random() % 5;

            match action {
                0 | 1 => {
                    let cell_count = if step % 17 == 0 { MAX_LEAF_LENGTH + 5 } else { next_random() % 80 };
                    let cells = (0..cell_count).map(|_| next_random()).collect::<Vec<_>>();
                    let attribute = if action == 0 {
                        if start < end {
                            model[start].1
                        } else if model.is_empty() {
                            0
                        } else if start == 0 {
                            model[0].1
                        } else {
                            model[start - 1].1
                        }
                    } else {
                        next_random() % 11
                    };

                    if action == 0 {
                        rope.replace(start..end, cells.clone());
                    } else {
                        rope.replace_attributes(start..end, cells.clone(), attribute);
                    }
                    model.splice(start..end, cells.into_iter().map(|cell| (cell, attribute)));
                }

                2 => {
                    let attribute = next_random() % 11;
                    rope.set_attributes(start..end, attribute);
                    for cell in &mut model[start..end] {
                        cell.1 = attribute;
                    }
                }

                3 => {
                    rope.replace(start..end, vec![]);
                    model.drain(start..end);
                }

                _ => {
                    let attribute = step % 11;
                    rope.set_attributes(start..end, attribute);
                    for cell in &mut model[start..end] {
                        cell.1 = attribute;
                    }
                }
            }
        }

        assert_leaf_sizes(&rope);
        assert_avl(&rope);
        assert_eq!(rope.len(), model.len(), "Length differs at step {}", step);
        assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>()
            == model.iter().map(|cell| cell.0).collect::<Vec<_>>(), "Cells differ at step {}", step);

        let mut pos = 0;
        while pos < model.len() {
            let (attribute, range) = rope.read_attributes(pos);
            assert_eq!(*attribute, model[pos].1, "Attribute differs at step {}, position {}", step, pos);
            assert!(model[pos..range.end].iter().all(|cell| cell.1 == model[pos].1),
                "Attribute run differs at step {}, position {}", step, pos);
            pos = range.end;
        }
    }
}

///
/// Applies some edits to a rope between two pulls, then checks that the pulled changes have the same
/// effect when they're applied to a copy of the original rope
///
fn assert_pull_reproduces_edits(original: AttributedRope<u8, u8>, edits: Vec<RopeAction<u8, u8>>) {
    let mut target  = original.clone();
    let mut rope    = PullRope::from(original, || {});

    edits.into_iter().for_each(|action| rope.edit(action));

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    pulled.iter().cloned().for_each(|action| target.edit(action));

    assert_eq!(target.read_cells(0..target.len()).collect::<Vec<_>>(), rope.read_cells(0..rope.len()).collect::<Vec<_>>(),
        "Cells differ after applying {:?}", pulled);
    assert_eq!((0..target.len()).map(|pos| *target.read_attributes(pos).0).collect::<Vec<_>>(),
        (0..rope.len()).map(|pos| *rope.read_attributes(pos).0).collect::<Vec<_>>(),
        "Attributes differ after applying {:?}", pulled);
}

#[test]
fn pull_attribute_change_before_an_existing_change() {
    // The second edit is in the gap before the first one, and must still be sent with its attributes
    assert_pull_reproduces_edits(AttributedRope::from(vec![1, 2, 3, 4, 5, 6]), vec![
        RopeAction::SetAttributes(3..5, 2),
        RopeAction::ReplaceAttributes(0..0, vec![9], 3),
    ]);
}

#[test]
fn pull_replacement_overlapping_an_existing_change_across_attributes() {
    let mut original = AttributedRope::from(vec![1, 2, 3, 4, 5, 6]);
    original.set_attributes(2..4, 1);

    // All the cells in the second edit inherit the attributes from cell 3, including the one that
    // was already changed by the first edit
    assert_pull_reproduces_edits(original, vec![
        RopeAction::Replace(4..5, vec![9]),
        RopeAction::Replace(3..5, vec![7, 8]),
    ]);
}

#[test]
fn pull_attribute_change_across_capped_leaves_is_a_single_action() {
    // Long enough that the rope has to store the run in several leaves
    const CELL_COUNT: usize = 20_000;

    let mut rope = PullRope::from(AttributedRope::<u8, u8>::from(vec![1; CELL_COUNT]), || {});
    rope.set_attributes(0..CELL_COUNT, 2);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert_eq!(pulled.len(), 1, "Expected one action for a single run of attributes");
    assert!(pulled == vec![RopeAction::ReplaceAttributes(0..CELL_COUNT, vec![1; CELL_COUNT], 2)]);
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
    fn serde_deserializes_many_runs_into_a_balanced_tree() {
        const RUN_COUNT: usize = 1024;

        let runs = (0..RUN_COUNT)
            .map(|value| (value, vec![value]))
            .collect::<Vec<_>>();
        let json = serde_json::to_string(&runs).unwrap();

        reset_find_leaf_branch_visits();
        let rope: AttributedRope<usize, usize> = serde_json::from_str(&json).unwrap();

        // Construction should not descend through a successively deeper tree for every run
        assert!(find_leaf_branch_visits() == 0);
        assert!(rope.leaf_count() == RUN_COUNT);

        let max_depth = (usize::BITS - (RUN_COUNT - 1).leading_zeros()) as usize;
        assert!(rope.depth() <= max_depth,
            "Deserialized rope is too deep: {} (maximum {})", rope.depth(), max_depth);

        assert!(rope.read_cells(0..RUN_COUNT).cloned().collect::<Vec<_>>()
            == (0..RUN_COUNT).collect::<Vec<_>>());
        for cell in 0..RUN_COUNT {
            assert!(rope.read_attributes(cell) == (&cell, cell..(cell+1)));
        }
    }

    #[test]
    fn from_attribute_runs_skips_empty_runs() {
        let empty = AttributedRope::<u8, i64>::from_attribute_runs(vec![
            (1, vec![]),
            (2, vec![]),
        ]);

        assert!(empty.len() == 0);
        assert!(empty.leaf_count() == 1);
        assert!(empty.depth() == 0);
        assert!(empty.read_attributes(0) == (&0, 0..0));

        let rope = AttributedRope::<u8, i64>::from_attribute_runs(vec![
            (7, vec![]),
            (1, vec![1, 2]),
            (8, vec![]),
            (2, vec![3]),
            (9, vec![]),
        ]);

        assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>() == vec![1, 2, 3]);
        assert!(rope.read_attributes(0) == (&1, 0..2));
        assert!(rope.read_attributes(2) == (&2, 2..3));
        assert!(rope.leaf_count() == 2);
    }

    #[test]
    fn from_attribute_runs_combines_and_caps_large_runs() {
        let cell_count = MAX_LEAF_LENGTH * 2 + 1;
        let rope = AttributedRope::<usize, usize>::from_attribute_runs(vec![
            (7, (0..MAX_LEAF_LENGTH).collect()),
            (7, (MAX_LEAF_LENGTH..cell_count).collect()),
            (8, vec![cell_count]),
        ]);

        assert_leaf_sizes(&rope);
        assert!(rope.leaf_count() == 4);
        assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>()
            == (0..=cell_count).collect::<Vec<_>>());
        assert!(rope.read_attributes(0) == (&7, 0..cell_count));
        assert!(rope.read_attributes(cell_count) == (&8, cell_count..(cell_count+1)));
    }

    #[test]
    fn from_attribute_runs_still_splits_a_single_oversized_run() {
        let cell_count = MAX_LEAF_LENGTH * 2 + 1;
        let rope = AttributedRope::<usize, usize>::from_attribute_runs(vec![
            (7, (0..cell_count).collect()),
        ]);

        assert_leaf_sizes(&rope);
        assert_eq!(rope.leaf_count(), 3);
        assert!(rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>()
            == (0..cell_count).collect::<Vec<_>>());
        assert!(rope.read_attributes(0) == (&7, 0..cell_count));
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
