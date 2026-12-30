use crate::api::*;

use std::mem;
use std::ops::{Range};

///
/// Indicates a range of values that has been updated since the last pull from a rope
///
struct RopePendingChange {
    /// Where these values were originally in the rope
    original_range: Range<usize>,

    /// Where the replacement values appear in the updated rope
    new_range: Range<usize>,

    /// True if the attributes for this range have changed
    changed_attributes: bool
}

///
/// A pull rope will notify its function when changes are available and will gather changes into
/// a single batch when they're 'pulled' from the rope. This is useful in circumstances where
/// updates are scheduled but not performed immediately, for example when updating a UI. Pulling
/// changes only when the UI is ready to redraw will reduce the number of updates required to
/// end up with a representation of the most recent state of the rope.
///
pub struct PullRope<BaseRope, PullFn> 
where 
    BaseRope:   RopeMut, 
    PullFn:     Fn() -> (),
{
    /// The rope that this will pull changes from
    rope: BaseRope,

    /// A function that is called whenever the state of this rope changes from 'no changes' to 'changes waiting to be pulled'
    pull_fn: PullFn,

    /// The changes that have ocurred since the last time this rope was pulled from (kept in ascending order)
    changes: Vec<RopePendingChange>,
}

impl<BaseRope, PullFn> PullRope<BaseRope, PullFn>
where 
    BaseRope:   RopeMut, 
    PullFn:     Fn() -> (),
{
    ///
    /// Creates a new pull rope from a base rope and a pull function
    /// 
    /// The base rope is used as storage for this pull rope, and the pull function is called whenever the state of
    /// the rope changes from 'no changes' to 'changes waiting to be pulled'
    ///
    pub fn from(rope: BaseRope, pull_fn: PullFn) -> PullRope<BaseRope, PullFn> {
        PullRope {
            rope:       rope,
            pull_fn:    pull_fn,
            changes:    vec![],
        }
    }

    ///
    /// Creates a new pull rope from a base rope and a pull function, with the rope's current
    /// content included in the first pull
    ///
    /// The first call to `pull_changes` will return the entire current state of the rope rather
    /// than changes from the last pull: this allows a consumer to build up a complete
    /// representation of the rope. Any changes made to the rope before the first pull are
    /// included in the state returned by that pull. The pull function is not called when the
    /// rope is created: the consumer is responsible for making the initial pull.
    ///
    pub fn with_content(rope: BaseRope, pull_fn: PullFn) -> PullRope<BaseRope, PullFn> {
        // Set up as if the rope had just been created from empty and then filled with its entire
        // contents: queue the whole rope as a single insertion change
        let mut pull_rope = PullRope {
            rope:       rope,
            pull_fn:    pull_fn,
            changes:    vec![],
        };

        let rope_len = pull_rope.rope.len();
        if rope_len > 0 {
            pull_rope.mark_change(0..0, rope_len, true);
        }

        pull_rope
    }

    ///
    /// Returns the index in the changes list that is either before or just after the specified position,
    /// along with the difference in position from the original at that point
    ///
    fn find_change(&self, pos: usize) -> (usize, i64) {
        let mut diff = 0;

        // Changes can only replace or insert, they can't move things around: this means that both
        // the 'old' and 'new' ranges will always be in order.
        for idx in 0..self.changes.len() {
            let change = &self.changes[idx];

            if change.new_range.start <= pos && change.new_range.end > pos {
                // Position is in the range of this change
                return (idx, diff);
            } else if change.new_range.start > pos {
                // We've passed the change
                return (idx, diff);
            }

            // Update the difference in position from this point
            let old_len = change.original_range.len() as i64;
            let new_len = change.new_range.len() as i64;

            diff += old_len - new_len;
        }

        // Change not found: must be beyond the end of the change range
        (self.changes.len(), diff)
    }

    #[cfg(test)]
    fn check_integrity(&self) {
        for change_idx in 1..self.changes.len() {
            let last_change = &self.changes[change_idx-1];
            let this_change = &self.changes[change_idx];

            assert!(last_change.original_range.end <= this_change.original_range.start);
            assert!(last_change.new_range.end <= this_change.new_range.start);
        }
    }

    #[cfg(not(test))]
    #[inline]
    fn check_integrity(&self) {

    }

    ///
    /// Marks a region as changed for the next pull request
    ///
    fn mark_change(&mut self, original_range: Range<usize>, new_length: usize, attribute_change: bool) {
        // The new cells replace the range [.., edit_end) in the updated rope
        let edit_end    = original_range.end;

        // Find the existing change corresponding to the start of the range
        let (mut change_idx, mut diff)  = self.find_change(original_range.start);
        let mut remaining_range         = original_range;
        let mut remaining_length        = new_length;

        loop {
            self.check_integrity();

            // If the index is beyond the end of the existing changes, then just add the edit range to the end
            if change_idx >= self.changes.len() {
                // Adjust the original range to match the new range
                let original_start  = (remaining_range.start as i64) + diff;
                let original_end    = (remaining_range.end as i64) + diff;
                let original_start  = original_start as usize;
                let original_end    = original_end as usize;

                self.changes.push(RopePendingChange {
                    original_range:     original_start..original_end,
                    new_range:          remaining_range.start..(remaining_range.start+remaining_length),
                    changed_attributes: attribute_change
                });

                break;
            } else if self.changes[change_idx].new_range.start <= remaining_range.start {
                // We overlap with an existing range
                self.changes[change_idx].changed_attributes = self.changes[change_idx].changed_attributes || attribute_change;
                let change = &self.changes[change_idx];

                if remaining_range.end < change.new_range.end {
                    // New change is entirely within the existing change
                    let max_diff        = change.new_range.len() as i64;
                    let length_diff     = (remaining_range.len() as i64) - (remaining_length as i64);
                    let length_change   = max_diff.min(length_diff);

                    if length_diff != 0 {
                        // Adjust the length of the changed range
                        self.changes[change_idx].new_range.end = (self.changes[change_idx].new_range.end as i64 - length_change) as usize;

                        // Adjust the position of the following ranges
                        for move_idx in (change_idx+1)..self.changes.len() {
                            self.changes[move_idx].new_range.start  = (self.changes[move_idx].new_range.start as i64 - length_change) as usize;
                            self.changes[move_idx].new_range.end    = (self.changes[move_idx].new_range.end as i64 - length_change) as usize;
                        }
                    }

                    break;
                } else {
                    // Continue with the following range, by using all of the existing range
                    let overlap_start       = remaining_range.start.max(change.new_range.start);
                    let used_length         = change.new_range.end - remaining_range.start;
                    remaining_range.start   += used_length;

                    if remaining_length >= used_length {
                        // The new items all fit within this range, so keep it as is
                        remaining_length        -= used_length;
                    } else {
                        // The new edit is shorter than the portion of this change that it replaces.
                        // Work out how many of this change's cells the edit replaces and how many
                        // new cells replace them, so we know how much the change needs to shrink
                        let replaced_old_len    = edit_end.min(change.new_range.end) - overlap_start;
                        let replacement_len     = remaining_length.min(replaced_old_len);
                        let length_diff         = replaced_old_len - replacement_len;

                        self.changes[change_idx].new_range.end -= length_diff;

                        for move_idx in (change_idx+1)..self.changes.len() {
                            self.changes[move_idx].new_range.start  = self.changes[move_idx].new_range.start - length_diff;
                            self.changes[move_idx].new_range.end    = self.changes[move_idx].new_range.end - length_diff;
                        }

                        // The edit is fully consumed by this change
                        remaining_range.start   -= length_diff;
                        remaining_range.end     -= length_diff;
                        remaining_length        = 0;

                        if remaining_range.start == remaining_range.end {
                            break;
                        }
                    }

                    // New range will be overlapping or before the next change
                    let change  = &self.changes[change_idx];
                    let old_len = change.original_range.len() as i64;
                    let new_len = change.new_range.len() as i64;

                    diff        += old_len - new_len;
                    change_idx  += 1;
                }
            } else {
                // The range does not overlap an existing range
                let next_range_start = if change_idx < self.changes.len() {
                    self.changes[change_idx].new_range.start
                } else {
                    usize::MAX
                };

                if next_range_start >= remaining_range.end {
                    // If the next range fits within the gap, then insert it and stop
                    let original_start  = (remaining_range.start as i64) + diff;
                    let original_end    = (remaining_range.end as i64) + diff;
                    let original_start  = original_start as usize;
                    let original_end    = original_end as usize;

                    self.changes.insert(change_idx, RopePendingChange {
                        original_range:     original_start..original_end,
                        new_range:          remaining_range.start..(remaining_range.start+remaining_length),
                        changed_attributes: attribute_change
                    });

                    // New change is entirely within the existing gap
                    let length_diff = (remaining_range.len() as i64) - (remaining_length as i64);

                    if length_diff != 0 {
                        // Adjust the position of the following ranges
                        for move_idx in (change_idx+1)..self.changes.len() {
                            self.changes[move_idx].new_range.start  = (self.changes[move_idx].new_range.start as i64 - length_diff) as usize;
                            self.changes[move_idx].new_range.end    = (self.changes[move_idx].new_range.end as i64 - length_diff) as usize;
                        }
                    }

                    break;
                } else {
                    // Fill in as much as possible from the gap and continue from here
                    let gap_length      = next_range_start - remaining_range.start;
                    let original_start  = (remaining_range.start as i64) + diff;
                    let original_start  = original_start as usize;
                    let gap_end         = original_start + gap_length;

                    if gap_length <= remaining_length {
                        // The new range covers the entire gap
                        self.changes.insert(change_idx, RopePendingChange {
                            original_range:     original_start..gap_end,
                            new_range:          remaining_range.start..(remaining_range.start+gap_length),
                            changed_attributes: attribute_change
                        });

                        remaining_range.start   += gap_length;
                        remaining_length        -= gap_length;
                        change_idx              += 1;
                    } else {
                        // The new range needs to shrink the gap
                        self.changes.insert(change_idx, RopePendingChange {
                            original_range:     original_start..gap_end,
                            new_range:          remaining_range.start..(remaining_range.start+remaining_length),
                            changed_attributes: attribute_change
                        });

                        // Shrink the future changes
                        let length_diff = gap_length - remaining_length;

                        // Adjust the position of the following ranges
                        for move_idx in (change_idx+1)..self.changes.len() {
                            self.changes[move_idx].new_range.start  = self.changes[move_idx].new_range.start - length_diff;
                            self.changes[move_idx].new_range.end    = self.changes[move_idx].new_range.end - length_diff;
                        }

                        remaining_range.start   += remaining_length;
                        remaining_range.end     -= gap_length-remaining_length;
                        remaining_length        = 0;

                        // Move to the next range
                        let change              = &self.changes[change_idx];

                        let old_len             = change.original_range.len() as i64;
                        let new_len             = change.new_range.len() as i64;

                        diff                    += old_len - new_len;
                        change_idx              += 1;
                    }
                }
            }
        }

        self.check_integrity();
    }

    ///
    /// Pulls the pending changes from this rope
    ///
    /// There will be no pending changes after this function returns
    ///
    pub fn pull_changes<'a>(&'a mut self) -> impl 'a+Iterator<Item=RopeAction<BaseRope::Cell, BaseRope::Attribute>> {
        // Remove the pending changes from the rope
        let mut pending_changes = vec![];
        mem::swap(&mut self.changes, &mut pending_changes);

        // Merge adjacent changes that are contiguous in both the original and new rope when they
        // belong to the same attribute run. Attribute runs can span the boundary between two
        // changes, so they must be treated as a single region when reading the attributes back
        // (otherwise the run is split incorrectly and the later part inherits the wrong
        // attributes when the actions are applied). Merging is safe because the merged region is
        // contiguous in both ropes and shares one attribute run, so replacing it as a whole has
        // the same effect as replacing its parts.
        let mut merged_changes: Vec<RopePendingChange> = vec![];
        for change in pending_changes {
            if let Some(last_change) = merged_changes.last_mut() {
                let contiguous = last_change.original_range.end == change.original_range.start
                    && last_change.new_range.end == change.new_range.start;

                // The change belongs to the same attribute run if it explicitly changed the
                // attributes, or if the run in the rope spans the whole merged region.
                let same_run = contiguous && {
                    let (_, run) = self.rope.read_attributes(last_change.new_range.start);
                    run.end >= change.new_range.end
                };

                if contiguous && (last_change.changed_attributes || change.changed_attributes || same_run) {
                    last_change.original_range.end  = change.original_range.end;
                    last_change.new_range.end       = change.new_range.end;
                    last_change.changed_attributes  = last_change.changed_attributes || change.changed_attributes;
                    continue;
                }
            }

            merged_changes.push(change);
        }
        let pending_changes = merged_changes;

        // Create an iterator to return the actions for these changes
        // Changes are returned in reverse so these edits can be applied directly to another rope in the original state
        pending_changes.into_iter()
            .rev()
            .filter(|change| change.original_range.len() > 0 || change.new_range.len() > 0)
            .flat_map(move |change| {
                // Read the cells for this change
                if change.changed_attributes && change.new_range.len() > 0 {
                    // Replace the cells and attributes in this range

                    // Usually the attribute covers the whole range but it's possible to create
                    // multiple attributes in a range via several updates. Collect the runs by
                    // walking forwards from the start of the range: `read_attributes` reports the
                    // extent of the run from the supplied position onwards, so starting at the
                    // range start finds each full run (which may span several leaves).
                    let mut runs = vec![];
                    let mut pos  = change.new_range.start;

                    while pos < change.new_range.end {
                        let (attribute, attribute_range) = self.rope.read_attributes(pos);
                        let end = attribute_range.end.min(change.new_range.end);
                        runs.push((pos..end, attribute.clone()));
                        pos = end;
                    }

                    // Generate the actions working backwards so that earlier actions do not
                    // invalidate the original coordinates used by later ones. The final run
                    // replaces the whole original range; the runs before it are inserted at its
                    // start.
                    let mut original_range = change.original_range.clone();
                    let mut changes        = vec![];

                    for (run, attribute) in runs.into_iter().rev() {
                        let new_cells = self.read_cells(run).cloned().collect();
                        changes.push(RopeAction::ReplaceAttributes(original_range.clone(), new_cells, attribute));
                        original_range = original_range.start..original_range.start;
                    }

                    changes
                } else {
                    // Just replace the cells in this range
                    let new_cells = self.rope.read_cells(change.new_range.clone()).cloned().collect::<Vec<_>>();

                    vec![RopeAction::Replace(change.original_range, new_cells)]
                }
            })
    }
}

impl<BaseRope, PullFn> Rope for PullRope<BaseRope, PullFn>
where 
    BaseRope:   RopeMut, 
    PullFn:     Fn() -> (),
{
    /// A 'cell' or character in the rope. For a UTF-8 rope this could be `u8`, for xample
    type Cell = BaseRope::Cell;

    /// The type of an attribute in the rope. Every cell range has an attribute attached to it
    type Attribute = BaseRope::Attribute;

    ///
    /// Returns the number of cells in this rope
    ///
    #[inline]
    fn len(&self) -> usize {
        self.rope.len()
    }

    ///
    /// Reads the cell values for a range in this rope
    ///
    #[inline]
    fn read_cells<'a>(&'a self, range: Range<usize>) -> Box<dyn 'a+Iterator<Item=&'a Self::Cell>> {
        self.rope.read_cells(range)
    }

    ///
    /// Returns the attributes set at the specified location and their extent
    ///
    #[inline]
    fn read_attributes<'a>(&'a self, pos: usize) -> (&'a Self::Attribute, Range<usize>) {
        self.rope.read_attributes(pos)
    }
}

impl<BaseRope, PullFn> RopeMut for PullRope<BaseRope, PullFn>
where 
BaseRope:   RopeMut, 
PullFn:     Fn() -> () {
    ///
    /// Performs the specified editing action to this rope
    ///
    fn edit(&mut self, action: RopeAction<Self::Cell, Self::Attribute>) {
        let need_pull = self.changes.len() == 0;

        // Store the change
        match &action {
            RopeAction::Replace(range, new_values)                  => self.mark_change(range.clone(), new_values.len(), false),
            RopeAction::SetAttributes(range, _attr)                 => self.mark_change(range.clone(), range.len(), true),
            RopeAction::ReplaceAttributes(range, new_values, _attr) => self.mark_change(range.clone(), new_values.len(), true)
        }

        // Pass on to the base rope
        self.rope.edit(action);

        // Indicate that there are pending changes
        if need_pull && self.changes.len() > 0 {
            (self.pull_fn)();
        }
    }

    ///
    /// Replaces a range of cells. The attributes applied to the new cells will be the same
    /// as the attributes that were applied to the first cell in the replacement range
    ///
    fn replace<NewCells: IntoIterator<Item=Self::Cell>>(&mut self, range: Range<usize>, new_cells: NewCells) {
        let need_pull = self.changes.len() == 0;

        let new_cells = new_cells.into_iter().collect::<Vec<_>>();

        self.mark_change(range.clone(), new_cells.len(), false);
        self.rope.replace(range, new_cells);

        // Indicate that there are pending changes
        if need_pull && self.changes.len() > 0 {
            (self.pull_fn)();
        }
    }

    ///
    /// Sets the attributes for a range of cells
    ///
    fn set_attributes(&mut self, range: Range<usize>, new_attributes: Self::Attribute) {
        let need_pull = self.changes.len() == 0;

        self.mark_change(range.clone(), range.len(), true);
        self.rope.set_attributes(range, new_attributes);

        // Indicate that there are pending changes
        if need_pull && self.changes.len() > 0 {
            (self.pull_fn)();
        }
    }

    ///
    /// Replaces a range of cells and sets the attributes for them.
    ///
    fn replace_attributes<NewCells: IntoIterator<Item=Self::Cell>>(&mut self, range: Range<usize>, new_cells: NewCells, new_attributes: Self::Attribute) {
        let need_pull = self.changes.len() == 0;

        let new_cells = new_cells.into_iter().collect::<Vec<_>>();

        self.mark_change(range.clone(), new_cells.len(), true);
        self.rope.replace_attributes(range, new_cells, new_attributes);

        // Indicate that there are pending changes
        if need_pull && self.changes.len() > 0 {
            (self.pull_fn)();
        }
    }
}

#[cfg(test)]
mod test {
    use crate::*;
    use super::*;

    #[test]
    fn add_initial_change_range() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(4..10, 15, false);

        assert!(rope.changes[0].original_range == (4..10));
        assert!(rope.changes[0].new_range == (4..19));
        assert!(rope.changes.len() == 1);
    }

    #[test]
    fn shrink_range() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..45, 1, false);

        assert!(rope.changes[0].original_range == (5..45));
        assert!(rope.changes[0].new_range == (5..6));
        assert!(rope.changes.len() == 1);
    }

    #[test]
    fn add_multiple_changes_at_end() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(4..10, 15, false);
        rope.mark_change(20..25, 5, false);

        assert!(rope.changes[1].original_range == (11..16));
        assert!(rope.changes[1].new_range == (20..25));

        assert!(rope.changes[0].original_range == (4..10));
        assert!(rope.changes[0].new_range == (4..19));
        assert!(rope.changes.len() == 2);
    }

    #[test]
    fn add_overlapping_range_with_no_size_change() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(4..10, 15, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(6..11, 5, false);

        assert!(rope.changes[1].original_range == (11..16));
        assert!(rope.changes[1].new_range == (20..25));

        assert!(rope.changes[0].original_range == (4..10));
        assert!(rope.changes[0].new_range == (4..19));
        assert!(rope.changes.len() == 2);
    }

    #[test]
    fn add_overlapping_range_with_size_change() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(4..10, 15, false);
        rope.mark_change(20..25, 5, false);

        rope.mark_change(6..12, 5, false);

        assert!(rope.changes[0].original_range == (4..10));
        assert!(rope.changes[0].new_range == (4..18));

        assert!(rope.changes[1].original_range == (11..16));
        assert!(rope.changes[1].new_range == (19..24));

        assert!(rope.changes.len() == 2);
    }

    #[test]
    fn add_overlapping_range_partially_at_end() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(4..10, 15, false);
        rope.mark_change(4..30, 20, false);

        assert!(rope.changes[0].original_range == (4..10));
        assert!(rope.changes[0].new_range == (4..19));

        assert!(rope.changes[1].original_range == (10..21));
        assert!(rope.changes[1].new_range == (19..24));

        assert!(rope.changes.len() == 2);
    }

    #[test]
    fn add_range_covering_existing_ranges() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 15, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(5..30, 40, false);

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (25..45));

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (20..25));

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..20));
        assert!(rope.changes.len() == 3);
    }

    #[test]
    fn add_range_in_gap() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 10, false);
        rope.mark_change(15..20, 10, false);

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (15..25));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (25..35));

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..15));
        assert!(rope.changes.len() == 3);
    }

    #[test]
    fn add_range_partially_in_gap() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 10, false);
        rope.mark_change(15..18, 8, false);

        assert!(rope.changes[1].original_range == (10..13));
        assert!(rope.changes[1].new_range == (15..23));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (25..35));

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..15));
        assert!(rope.changes.len() == 3);
    }

    #[test]
    fn shrink_gap() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 10, false);
        rope.mark_change(15..20, 1, false);

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (15..16));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (16..26));

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..15));
        assert!(rope.changes.len() == 3);
    }

    #[test]
    fn add_range_overlapping_gap() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 10, false);
        rope.mark_change(5..20, 20, false);

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (15..25));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (25..35));

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..15));
        assert!(rope.changes.len() == 3);
    }

    #[test]
    fn add_range_partially_overlapping_gap() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 10, false);
        rope.mark_change(5..18, 18, false);

        assert!(rope.changes[1].original_range == (10..13));
        assert!(rope.changes[1].new_range == (15..23));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (25..35));

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..15));
        assert!(rope.changes.len() == 3);
    }

    #[test]
    fn add_range_with_gap_between_existing_ranges() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(5..30, 40, false);

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (15..20));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (20..25));

        assert!(rope.changes[3].original_range == (20..25));
        assert!(rope.changes[3].new_range == (25..45));

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..15));
        assert!(rope.changes.len() == 4);
    }

    #[test]
    fn add_and_shrink_range() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(5..30, 40, false);
        rope.mark_change(5..45, 1, false);

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..6));

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (6..6));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (6..6));

        assert!(rope.changes[3].original_range == (20..25));
        assert!(rope.changes[3].new_range == (6..6));

        assert!(rope.changes.len() == 4);
    }

    #[test]
    fn add_and_shrink_at_end() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(5..45, 1, false);

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..6));

        assert!(rope.changes[1].original_range == (10..40));
        assert!(rope.changes[1].new_range == (6..6));

        assert!(rope.changes.len() == 2);
    }

    #[test]
    fn add_and_shrink_range_across_gap_1() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(5..45, 1, false);

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..6));

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (6..6));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (6..6));

        assert!(rope.changes[3].original_range == (20..40));
        assert!(rope.changes[3].new_range == (6..6));

        assert!(rope.changes.len() == 4);
    }

    #[test]
    fn add_and_shrink_range_across_gap_2() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 5, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(5..45, 1, false);

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..6));

        assert!(rope.changes[1].original_range == (10..20));
        assert!(rope.changes[1].new_range == (6..6));

        assert!(rope.changes[2].original_range == (20..25));
        assert!(rope.changes[2].new_range == (6..6));

        assert!(rope.changes[3].original_range == (25..45));
        assert!(rope.changes[3].new_range == (6..6));

        assert!(rope.changes.len() == 4);
    }

    #[test]
    fn add_and_shrink_range_into_gap() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(5..18, 1, false);

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..6));

        assert!(rope.changes[1].original_range == (10..13));
        assert!(rope.changes[1].new_range == (6..6));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (8..13));

        assert!(rope.changes.len() == 3);
    }

    #[test]
    fn add_and_erase_range() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(5..10, 10, false);
        rope.mark_change(20..25, 5, false);
        rope.mark_change(5..30, 40, false);
        rope.mark_change(5..45, 0, false);

        assert!(rope.changes[0].original_range == (5..10));
        assert!(rope.changes[0].new_range == (5..5));

        assert!(rope.changes[1].original_range == (10..15));
        assert!(rope.changes[1].new_range == (5..5));

        assert!(rope.changes[2].original_range == (15..20));
        assert!(rope.changes[2].new_range == (5..5));

        assert!(rope.changes[3].original_range == (20..25));
        assert!(rope.changes[3].new_range == (5..5));

        assert!(rope.changes.len() == 4);
    }

    #[test]
    fn extend_initial_range() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        rope.mark_change(0..0, 3, false);

        assert!(rope.changes[0].original_range == (0..0));
        assert!(rope.changes[0].new_range == (0..3));
        assert!(rope.find_change(0) == (0, 0));

        rope.mark_change(1..2, 3, false);

        assert!(rope.changes[0].original_range == (0..0));
        assert!(rope.changes[0].new_range == (0..5));
        assert!(rope.changes.len() == 1);
    }

    #[test]
    fn shrink_end_of_initial_range() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        // Insert 3 cells at the start of the rope
        rope.mark_change(0..0, 3, false);
        assert!(rope.changes[0].original_range == (0..0));
        assert!(rope.changes[0].new_range == (0..3));

        // Shrink the end of the insertion: the existing change should now cover the
        // single replacement cell alongside the cells before it
        rope.mark_change(1..3, 1, false);

        assert!(rope.changes[0].original_range == (0..0));
        assert!(rope.changes[0].new_range == (0..2));
    }

    #[test]
    fn shrink_middle_of_initial_range() {
        let mut rope = PullRope::from(AttributedRope::<u8, ()>::new(), || {});

        // Insert 5 cells at the start of the rope
        rope.mark_change(0..0, 5, false);
        assert!(rope.changes[0].original_range == (0..0));
        assert!(rope.changes[0].new_range == (0..5));

        // Shrink a range in the middle of the insertion: the existing change should shrink by
        // exactly the number of cells removed, keeping the cells after the replaced range
        rope.mark_change(1..3, 1, false);

        assert!(rope.changes[0].original_range == (0..0));
        assert!(rope.changes[0].new_range == (0..4));
    }
}
