use crate::*;

use std::rc::*;
use std::cell::*;

#[test]
fn push_before_remove_middle() {
    let has_changed = Rc::new(RefCell::new(false));
    let set_changed = Rc::clone(&has_changed);

    let rope        = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
    let mut rope    = PushBeforeRope::from(rope, move |action| { assert!(action == &RopeAction::Replace(1..7, vec![])); (*set_changed.borrow_mut()) = true; });

    rope.replace(1..7, vec![]);

    assert!(*has_changed.borrow());
    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 8]);
    assert!(rope.len() == 2);
}

#[test]
fn push_before_after_middle() {
    let has_changed = Rc::new(RefCell::new(false));
    let set_changed = Rc::clone(&has_changed);

    let rope        = AttributedRope::<_, ()>::from(vec![1, 2, 3, 4, 5, 6, 7, 8]);
    let mut rope    = PushAfterRope::from(rope, move |action| { assert!(action == RopeAction::Replace(1..7, vec![])); (*set_changed.borrow_mut()) = true; });

    rope.replace(1..7, vec![]);

    assert!(*has_changed.borrow());
    assert!(rope.read_cells(0..8).cloned().collect::<Vec<_>>() == vec![1, 8]);
    assert!(rope.len() == 2);
}

#[test]
fn pull_basic_change() {
    let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

    rope.replace(0..0, vec![1, 2, 3]);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::Replace(0..0, vec![1, 2, 3])]);
}

#[test]
fn clear_after_pull() {
    let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

    rope.replace(0..0, vec![1, 2, 3]);

    let _       = rope.pull_changes();
    let pulled  = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![]);
}

#[test]
fn pull_overlapping_changes() {
    let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

    rope.replace(0..0, vec![1, 2, 3]);
    rope.replace(1..2, vec![1, 2, 3]);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::Replace(0..0, vec![1, 1, 2, 3, 3])]);
}

#[test]
fn notify_attribute_changes() {
    let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

    rope.replace(0..0, vec![1, 2, 3]);
    rope.replace_attributes(1..2, vec![1, 2, 3], ());

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::ReplaceAttributes(0..0, vec![1, 1, 2, 3, 3], ())]);
}

#[test]
fn pull_with_content_returns_full_state() {
    let mut rope = PullRope::with_content(AttributedRope::<u8, ()>::from(vec![1, 2, 3]), || {});

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::ReplaceAttributes(0..0, vec![1, 2, 3], ())]);

    // Subsequent pulls return no changes until the rope is edited again
    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![]);
}

#[test]
fn pull_with_content_empty_rope() {
    let mut rope = PullRope::with_content(AttributedRope::<u8, ()>::new(), || {});

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![]);
}

#[test]
fn pull_with_content_with_multiple_attributes() {
    let mut source = AttributedRope::<u8, u8>::from(vec![1, 2, 3, 4]);
    source.set_attributes(2..4, 7);

    let mut rope = PullRope::with_content(source, || {});

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    // The full state is returned as a series of insertions, working backwards from the end of the rope
    assert!(pulled == vec![
        RopeAction::ReplaceAttributes(0..0, vec![3, 4], 7),
        RopeAction::ReplaceAttributes(0..0, vec![1, 2], 0)
    ]);
}

#[test]
fn pull_with_content_after_replace_before_pull() {
    let mut rope = PullRope::with_content(AttributedRope::<u8, ()>::from(vec![1, 2, 3]), || {});

    // Change the rope before the initial state has been pulled
    rope.replace(1..2, vec![9, 9]);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::ReplaceAttributes(0..0, vec![1, 9, 9, 3], ())]);
}

#[test]
fn pull_with_content_after_append_before_pull() {
    let mut rope = PullRope::with_content(AttributedRope::<u8, ()>::from(vec![1, 2, 3]), || {});

    // Append to the rope before the initial state has been pulled
    rope.replace(3..3, vec![4, 5]);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::ReplaceAttributes(0..0, vec![1, 2, 3, 4, 5], ())]);
}

#[test]
fn pull_with_content_after_multiple_changes_before_pull() {
    let mut rope = PullRope::with_content(AttributedRope::<u8, ()>::from(vec![1, 2, 3, 4, 5]), || {});

    // Make several changes to the rope before the initial state has been pulled
    rope.replace(1..2, vec![8]);
    rope.replace(3..5, vec![6, 7, 8, 9]);
    rope.replace(0..0, vec![0]);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::ReplaceAttributes(0..0, vec![0, 1, 8, 3, 6, 7, 8, 9], ())]);
}

#[test]
fn pull_with_content_after_attribute_change_before_pull() {
    let source      = AttributedRope::<u8, u8>::from(vec![1, 2, 3, 4]);
    let mut rope    = PullRope::with_content(source, || {});

    // Change the attributes of the rope before the initial state has been pulled
    rope.set_attributes(1..3, 5);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![
        RopeAction::ReplaceAttributes(0..0, vec![4], 0),
        RopeAction::ReplaceAttributes(0..0, vec![2, 3], 5),
        RopeAction::ReplaceAttributes(0..0, vec![1], 0)
    ]);
}

#[test]
fn pull_with_content_actions_rebuild_rope() {
    let mut source = AttributedRope::<u8, u8>::from(vec![1, 2, 3, 4, 5]);
    source.set_attributes(1..3, 9);
    source.replace(3..5, vec![7, 8, 9]);

    let mut rope = PullRope::with_content(source, || {});

    // Apply the pulled actions to an empty rope: the result should match the state of the source rope
    let mut target = AttributedRope::<u8, u8>::new();
    rope.pull_changes().for_each(|action| target.edit(action));

    assert!(target.read_cells(0..target.len()).cloned().collect::<Vec<_>>() == vec![1, 2, 3, 7, 8, 9]);

    let (attr, range) = target.read_attributes(0);
    assert!(attr == &0 && range == (0..1));

    let (attr, range) = target.read_attributes(1);
    assert!(attr == &9 && range == (1..3));

    let (attr, range) = target.read_attributes(3);
    assert!(attr == &0 && range == (3..6));

    let (attr, range) = target.read_attributes(4);
    assert!(attr == &0 && range == (3..6));
}

#[test]
fn pull_with_content_then_normal_pulls() {
    let mut rope = PullRope::with_content(AttributedRope::<u8, ()>::from(vec![1, 2, 3]), || {});

    // The first pull returns the full state of the rope
    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::ReplaceAttributes(0..0, vec![1, 2, 3], ())]);

    // Subsequent pulls return changes from the last pull as normal
    rope.replace(1..2, vec![9]);

    let pulled = rope.pull_changes().collect::<Vec<_>>();
    assert!(pulled == vec![RopeAction::Replace(1..2, vec![9])]);
}

#[test]
fn empty_rope_filled_then_attribute_change_pulls_correct_state() {
    let mut rope = PullRope::from(AttributedRope::<u8, u8>::new(), || {});

    // Fill an initially-empty rope with [1, 2, 3, 4, 5]: this creates the same pending change that
    // a PullRope created with content is created with
    rope.replace_attributes(0..0, vec![1, 2, 3, 4, 5], 0);

    // Edit the rope before the initial state has been pulled
    rope.set_attributes(1..3, 5);
    rope.replace(3..5, vec![6, 7, 8, 9]);

    // The pulled changes should reproduce the rope exactly when applied to an empty rope
    let mut target = AttributedRope::<u8, u8>::new();
    rope.pull_changes().for_each(|action| target.edit(action));

    let expected_cells = rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>();
    let actual_cells   = target.read_cells(0..target.len()).cloned().collect::<Vec<_>>();
    assert!(actual_cells == expected_cells, "Cells differ: pulled {:?} != rope {:?}", actual_cells, expected_cells);

    // Check the attribute runs too
    let mut pos = 0;
    while pos < rope.len() {
        let (expected_attr, expected_range) = rope.read_attributes(pos);
        let (actual_attr, actual_range)     = target.read_attributes(pos);

        assert!(actual_attr == expected_attr && actual_range == expected_range,
            "Attribute run at {} differs: pulled {:?} {:?} != rope {:?} {:?}",
            pos, actual_attr, actual_range, expected_attr, expected_range);

        pos = expected_range.end;
    }
}

#[test]
fn empty_rope_filled_then_extend_past_end_pulls_correct_state() {
    let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

    // Fill an initially-empty rope with [1, 2, 3]: this creates the same pending change that a
    // PullRope created with content is created with
    rope.replace(0..0, vec![1, 2, 3]);

    // Replace a range that extends beyond the end of the rope before the initial state is pulled
    rope.replace(1..5, vec![9]);

    // The pulled changes should reproduce the rope exactly when applied to an empty rope
    let mut target = AttributedRope::<u8, ()>::new();
    rope.pull_changes().for_each(|action| target.edit(action));

    let expected_cells = rope.read_cells(0..rope.len()).cloned().collect::<Vec<_>>();
    let actual_cells   = target.read_cells(0..target.len()).cloned().collect::<Vec<_>>();
    assert!(actual_cells == expected_cells, "Cells differ: pulled {:?} != rope {:?}", actual_cells, expected_cells);
}

#[test]
fn concat_str() {
    // Two pull ropes to represent the left and right-hand side of the stream
    let mut lhs             = PullRope::from(AttributedRope::<u8, ()>::new(), || {});
    let mut rhs             = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

    // An attributed rope to contain the results of the operation
    let mut concatenated    = AttributedRope::<u8, ()>::new();

    // A concatenator to join the edits to the LHS and RHS of the two ropes
    let mut concatenator    = RopeConcatenator::new();

    // LHS: 'Hello,'
    lhs.replace(0..0, "Hello,".bytes());
    concatenator.send_left(lhs.pull_changes()).for_each(|edit| concatenated.edit(edit));

    assert!(concatenated.to_string_lossy() == "Hello,");

    // RHS: ' World'
    rhs.replace(0..0, " World".bytes());
    concatenator.send_right(rhs.pull_changes()).for_each(|edit| concatenated.edit(edit));

    assert!(concatenated.to_string_lossy() == "Hello, World");

    // LHS: replace 'Hello' with 'Goodbye'
    lhs.replace(0..5, "Goodbye".bytes());
    concatenator.send_left(lhs.pull_changes()).for_each(|edit| concatenated.edit(edit));

    assert!(concatenated.to_string_lossy() == "Goodbye, World");

    // RHS: replace 'orl' with 'ilfre'
    rhs.replace(2..5, "ilfre".bytes());
    concatenator.send_right(rhs.pull_changes()).for_each(|edit| concatenated.edit(edit));

    assert!(concatenated.to_string_lossy() == "Goodbye, Wilfred");

    // LHS: replace 'bye' with ' day'
    lhs.replace(4..7, " day".bytes());
    concatenator.send_left(lhs.pull_changes()).for_each(|edit| concatenated.edit(edit));

    assert!(concatenated.to_string_lossy() == "Good day, Wilfred");

    // RHS: replace 'Wil' with 'Al'
    rhs.replace(1..4, "Al".bytes());
    concatenator.send_right(rhs.pull_changes()).for_each(|edit| concatenated.edit(edit));

    assert!(concatenated.to_string_lossy() == "Good day, Alfred");
}
