use super::node::*;
use super::branch::*;
use super::attributed_rope_iterator::*;

use crate::api::*;

use std::mem;
use std::iter;
use std::sync::*;
use std::ops::{Range};

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The number of cells where we would rather split the rope than splice an existing cell
///
/// (We don't need to always append at the end of a string as inserting in the middle will still be
/// fast enough: depending on the application it could potentially be valid to allow for quite long 
/// cell sizes)
///
/// Attributes are attached to cells, so setting an attribute on a range will always generate a
/// split in the event it doesn't always cover a whole cell.
const SPLIT_LENGTH: usize = 32;

/// The maximum number of cells stored in a leaf node
///
/// Keeping leaves bounded avoids large memmoves when editing near the end of a leaf. The bound is
/// large enough to avoid excessive tree growth for append-heavy workloads, while still keeping
/// individual leaf edits reasonably cheap.
pub(super) const MAX_LEAF_LENGTH: usize = 4096;

#[cfg(test)]
std::thread_local! {
    /// Number of branch nodes visited by `find_leaf`, used to test algorithmic complexity
    static FIND_LEAF_BRANCH_VISITS: std::cell::Cell<usize> = std::cell::Cell::new(0);

    /// Number of calls to `cap_leaf_size`, used to test the large-insertion fast path
    static CAP_LEAF_SIZE_CALLS: std::cell::Cell<usize> = std::cell::Cell::new(0);
    
    /// Number of branch nodes visited by edit-specific tree and ancestor walks
    static EDIT_BRANCH_VISITS: std::cell::Cell<usize> = std::cell::Cell::new(0);

    /// Number of AVL rotations performed
    static AVL_ROTATION_COUNT: std::cell::Cell<usize> = std::cell::Cell::new(0);
}

#[cfg(test)]
pub(super) fn reset_find_leaf_branch_visits() {
    FIND_LEAF_BRANCH_VISITS.with(|visits| visits.set(0));
}

#[cfg(test)]
pub(super) fn find_leaf_branch_visits() -> usize {
    FIND_LEAF_BRANCH_VISITS.with(|visits| visits.get())
}

#[cfg(test)]
pub(super) fn reset_cap_leaf_size_calls() {
    CAP_LEAF_SIZE_CALLS.with(|calls| calls.set(0));
}

#[cfg(test)]
pub(super) fn cap_leaf_size_calls() -> usize {
    CAP_LEAF_SIZE_CALLS.with(|calls| calls.get())
}

#[cfg(test)]
fn record_edit_branch_visit() {
    EDIT_BRANCH_VISITS.with(|visits| visits.set(visits.get() + 1));
}

#[cfg(test)]
pub(super) fn reset_edit_branch_visits() {
    EDIT_BRANCH_VISITS.with(|visits| visits.set(0));
}

#[cfg(test)]
pub(super) fn edit_branch_visits() -> usize {
    EDIT_BRANCH_VISITS.with(|visits| visits.get())
}

#[cfg(test)]
pub(super) fn reset_avl_rotation_count() {
    AVL_ROTATION_COUNT.with(|count| count.set(0));
}

#[cfg(test)]
pub(super) fn avl_rotation_count() -> usize {
    AVL_ROTATION_COUNT.with(|count| count.get())
}

#[cfg(test)]
fn record_avl_rotation() {
    AVL_ROTATION_COUNT.with(|count| count.set(count.get() + 1));
}

///
/// The attributed rope struct provides the simplest implementation of a generic rope with attributes.
///
/// This struct is suitable for data storage of bulk vectors of data where frequent and arbitrary editing
/// is needed. Structural edits keep the tree AVL-balanced, giving logarithmic lookup and edit paths.
/// Using a `u8` cell to represent UTF-8 makes this a suitable data type for building something
/// like a text editor around, although for interactive applications, the streaming rope classes might be
/// more suitable as they can dynamically notify about their updates.
///
#[derive(Clone)]
pub struct AttributedRope<Cell, Attribute> {
    /// The nodes that make up this rope
    pub (super) nodes: Vec<RopeNode<Cell, Attribute>>,

    /// The index of the root node
    root_node_idx: RopeNodeIndex,

    /// List of nodes that are not being used
    free_nodes: Vec<RopeNodeIndex>,

    /// Tests can suspend rotations to construct deliberately degenerate trees
    #[cfg(test)]
    pub(super) auto_rebalance: bool,
}

impl<Cell, Attribute> AttributedRope<Cell, Attribute> 
where   
    Cell:       Clone, 
    Attribute:  PartialEq+Clone+Default,
{
    ///
    /// Creates a new, empty rope
    ///
    pub fn new() -> AttributedRope<Cell, Attribute> {
        AttributedRope {
            nodes:          vec![RopeNode::Leaf(None, vec![], Arc::new(Attribute::default()))],
            root_node_idx:  RopeNodeIndex::new(0),
            free_nodes:     vec![],

            #[cfg(test)]
            auto_rebalance: true
        }
    }

    ///
    /// Verifies arena membership, parent links, cached metadata, and (when enabled) AVL balance.
    /// The traversal is iterative so this is also safe for deliberately degenerate test trees.
    ///
    #[cfg(test)]
    pub(super) fn verify_tree(&self, why: &'static str) {
        assert!(self.root_node().parent().is_none(), "Root has a parent: {}", why);

        // Check free nodes and all local branch invariants.
        for node_idx in 0..self.nodes.len() {
            let index = RopeNodeIndex::new(node_idx);
            match &self.nodes[node_idx] {
                RopeNode::Empty => {
                    assert!(self.free_nodes.contains(&index), "Empty node not in free list: {}", why);
                }

                RopeNode::Leaf(..) => {}

                RopeNode::Branch(branch) => {
                    let left  = &self.nodes[branch.left.idx()];
                    let right = &self.nodes[branch.right.idx()];

                    assert_eq!(left.parent(), Some(index), "Incorrect left parent: {}", why);
                    assert_eq!(right.parent(), Some(index), "Incorrect right parent: {}", why);
                    assert_eq!(branch.length, left.len() + right.len(), "Incorrect branch length: {}", why);
                    assert_eq!(branch.height, left.height().max(right.height()) + 1, "Incorrect branch height: {}", why);

                    if self.rebalancing_enabled() {
                        let balance = left.height() as i16 - right.height() as i16;
                        assert!(balance.abs() <= 1, "AVL balance factor {} at node {}: {}", balance, node_idx, why);
                    }
                }
            }
        }

        for free_idx in self.free_nodes.iter() {
            assert!(matches!(self.nodes[free_idx.idx()], RopeNode::Empty), "Free node not empty: {}", why);
        }

        // Every live node must be reachable from the root exactly once. This catches cycles,
        // detached subtrees, and stale child links left behind by a rotation.
        let mut visited  = vec![false; self.nodes.len()];
        let mut pending  = vec![self.root_node_idx];
        while let Some(node_idx) = pending.pop() {
            assert!(!visited[node_idx.idx()], "Node visited more than once: {}", why);
            visited[node_idx.idx()] = true;

            match &self.nodes[node_idx.idx()] {
                RopeNode::Empty => panic!("Free node reachable from root: {}", why),
                RopeNode::Leaf(..) => {}
                RopeNode::Branch(branch) => {
                    pending.push(branch.right);
                    pending.push(branch.left);
                }
            }
        }

        for (node_idx, node) in self.nodes.iter().enumerate() {
            match node {
                RopeNode::Empty => assert!(!visited[node_idx], "Free node visited: {}", why),
                _               => assert!(visited[node_idx], "Live node detached from root {}: {}", node_idx, why)
            }
        }
     }

    #[cfg(not(test))]
    #[inline]
    fn verify_tree(&self, _why: &str) { }

    ///
    /// Creates a rope from a list of cells
    ///
    pub fn from<NewCells: IntoIterator<Item=Cell>>(cells: NewCells) -> AttributedRope<Cell, Attribute> {
        let cells = cells.into_iter();

        // Avoid the chunk-vector overhead when the iterator guarantees that one leaf is enough.
        if cells.size_hint().1.map_or(false, |upper| upper <= MAX_LEAF_LENGTH) {
            return AttributedRope {
                nodes:          vec![RopeNode::Leaf(None, cells.collect(), Arc::new(Attribute::default()))],
                root_node_idx:  RopeNodeIndex::new(0),
                free_nodes:     vec![],

                #[cfg(test)]
                auto_rebalance: true
            };
        }

        let mut rope       = Self::new();
        let root_node_idx  = rope.root_node_idx;

        // An empty root lets the balanced insertion path consume the iterator directly into
        // final leaf allocations, without first collecting one oversized vector.
        rope.insert_balanced_subtree(root_node_idx, 0, cells);
        rope
    }

    ///
    /// Allocates space for a new node, stores it and returns the index that it was written to
    ///
    fn store_new_node(&mut self, node: RopeNode<Cell, Attribute>) -> RopeNodeIndex {
        // Try to use an existing empty node if there is one
        if let Some(free_node) = self.free_nodes.pop() {
            // Store in this free node
            self.nodes[free_node.idx()] = node;
            free_node
        } else {
            // Create a new node
            let free_node = self.nodes.len();
            self.nodes.push(node);
            RopeNodeIndex::new(free_node)
        }
    }

    ///
    /// Retrieves the root node for this rope
    ///
    fn root_node<'a>(&'a self) -> &'a RopeNode<Cell, Attribute> {
        &self.nodes[self.root_node_idx.idx()]
    }

    #[inline]
    fn rebalancing_enabled(&self) -> bool {
        #[cfg(test)]
        { self.auto_rebalance }

        #[cfg(not(test))]
        { true }
    }

    /// Returns the children and parent of a branch without holding a borrow into the arena.
    #[inline]
    fn branch_parts(&self, node_idx: RopeNodeIndex) -> (RopeNodeIndex, RopeNodeIndex, Option<RopeNodeIndex>) {
        match &self.nodes[node_idx.idx()] {
            RopeNode::Branch(branch) => (branch.left, branch.right, branch.parent),
            _                        => panic!("Expected a branch node")
        }
    }

    #[inline]
    fn set_parent(&mut self, node_idx: RopeNodeIndex, parent: Option<RopeNodeIndex>) {
        match &mut self.nodes[node_idx.idx()] {
            RopeNode::Leaf(node_parent, _, _) => { *node_parent = parent; }
            RopeNode::Branch(branch)          => { branch.parent = parent; }
            RopeNode::Empty                   => panic!("Cannot set the parent of a free node")
        }
    }

    /// Recomputes all cached metadata for a branch from its current children.
    fn refresh_branch(&mut self, node_idx: RopeNodeIndex) {
        let (left_idx, right_idx, _) = self.branch_parts(node_idx);
        let left   = &self.nodes[left_idx.idx()];
        let right  = &self.nodes[right_idx.idx()];
        let length = left.len() + right.len();
        let height = left.height().max(right.height()).checked_add(1).expect("Rope height exceeds u8");

        match &mut self.nodes[node_idx.idx()] {
            RopeNode::Branch(branch) => {
                branch.length = length;
                branch.height = height;
            }
            _ => unreachable!()
        }
    }

    /// Connects a rotated subtree root where the previous root was attached.
    fn attach_subtree_root(&mut self, previous_root: RopeNodeIndex, new_root: RopeNodeIndex) {
        if previous_root == new_root {
            return;
        }

        let parent = self.nodes[new_root.idx()].parent();
        match parent {
            Some(parent_idx) => {
                match &mut self.nodes[parent_idx.idx()] {
                    RopeNode::Branch(branch) => {
                        if branch.left == previous_root {
                            branch.left = new_root;
                        } else if branch.right == previous_root {
                            branch.right = new_root;
                        } else {
                            panic!("Rotated subtree was not linked to its parent");
                        }
                    }
                    _ => panic!("Parent of a rotated subtree was not a branch")
                }
            }

            None => {
                debug_assert_eq!(self.root_node_idx, previous_root);
                self.root_node_idx = new_root;
            }
        }
    }

    /// Rotates left around `root_idx`, returning the new subtree root.
    fn rotate_left(&mut self, root_idx: RopeNodeIndex) -> RopeNodeIndex {
        let (_, right_idx, parent) = self.branch_parts(root_idx);
        let (transfer_idx, _, right_parent) = self.branch_parts(right_idx);
        debug_assert_eq!(right_parent, Some(root_idx));

        // Move the right child's left subtree to become the old root's right subtree.
        match &mut self.nodes[root_idx.idx()] {
            RopeNode::Branch(branch) => { branch.right = transfer_idx; }
            _                        => unreachable!()
        }
        self.set_parent(transfer_idx, Some(root_idx));

        // Put the old root below the new root and connect the new root to the old parent.
        match &mut self.nodes[right_idx.idx()] {
            RopeNode::Branch(branch) => {
                branch.left   = root_idx;
                branch.parent = parent;
            }
            _ => unreachable!()
        }
        self.set_parent(root_idx, Some(right_idx));
        self.attach_subtree_root(root_idx, right_idx);

        // The old root is now lower in the tree, so its metadata must be refreshed first.
        self.refresh_branch(root_idx);
        self.refresh_branch(right_idx);

        #[cfg(test)]
        record_avl_rotation();

        right_idx
    }

    /// Rotates right around `root_idx`, returning the new subtree root.
    fn rotate_right(&mut self, root_idx: RopeNodeIndex) -> RopeNodeIndex {
        let (left_idx, _, parent) = self.branch_parts(root_idx);
        let (_, transfer_idx, left_parent) = self.branch_parts(left_idx);
        debug_assert_eq!(left_parent, Some(root_idx));

        // Move the left child's right subtree to become the old root's left subtree.
        match &mut self.nodes[root_idx.idx()] {
            RopeNode::Branch(branch) => { branch.left = transfer_idx; }
            _                        => unreachable!()
        }
        self.set_parent(transfer_idx, Some(root_idx));

        // Put the old root below the new root and connect the new root to the old parent.
        match &mut self.nodes[left_idx.idx()] {
            RopeNode::Branch(branch) => {
                branch.right  = root_idx;
                branch.parent = parent;
            }
            _ => unreachable!()
        }
        self.set_parent(root_idx, Some(left_idx));
        self.attach_subtree_root(root_idx, left_idx);

        self.refresh_branch(root_idx);
        self.refresh_branch(left_idx);

        #[cfg(test)]
        record_avl_rotation();

        left_idx
    }

    #[inline]
    fn balance_factor(&self, node_idx: RopeNodeIndex) -> i16 {
        match &self.nodes[node_idx.idx()] {
            RopeNode::Branch(branch) => {
                self.nodes[branch.left.idx()].height() as i16 - self.nodes[branch.right.idx()].height() as i16
            }
            _ => 0
        }
    }

    /// Refreshes one branch and performs any rotation needed to restore the AVL invariant.
    /// The returned subtree root remains attached to the branch's original parent.
    fn rebalance_node(&mut self, node_idx: RopeNodeIndex) -> RopeNodeIndex {
        self.refresh_branch(node_idx);

        if !self.rebalancing_enabled() {
            return node_idx;
        }

        let (left_idx, right_idx, _) = self.branch_parts(node_idx);
        let left_height  = self.nodes[left_idx.idx()].height() as i16;
        let right_height = self.nodes[right_idx.idx()].height() as i16;
        let balance      = left_height - right_height;

        if balance.abs() <= 1 {
            return node_idx;
        }

        let new_root = if balance > 1 {
            let (left_left, left_right, _) = self.branch_parts(left_idx);
            if self.nodes[left_left.idx()].height() >= self.nodes[left_right.idx()].height() {
                self.rotate_right(node_idx)
            } else {
                self.rotate_left(left_idx);
                self.rotate_right(node_idx)
            }
        } else {
            let (right_left, right_right, _) = self.branch_parts(right_idx);
            if self.nodes[right_left.idx()].height() <= self.nodes[right_right.idx()].height() {
                self.rotate_left(node_idx)
            } else {
                self.rotate_right(right_idx);
                self.rotate_left(node_idx)
            }
        };

        // A multi-leaf edit can change a child's height by more than one, so unlike
        // single-leaf AVL insertion/deletion, one rotation is not always sufficient.
        // Both roots were refreshed by the rotation; avoid recursive work in the common
        // case where they are already balanced.
        let old_balance = self.balance_factor(node_idx);
        let new_balance = self.balance_factor(new_root);
        if old_balance.abs() <= 1 && new_balance.abs() <= 1 {
            return new_root;
        }

        // The old root is now a direct child of new_root. Repair it first, then repair
        // the new root because repairing its child can change its own balance factor.
        if old_balance.abs() > 1 {
            let repaired_old_root = self.rebalance_node(node_idx);
            debug_assert_eq!(self.nodes[repaired_old_root.idx()].parent(), Some(new_root));
        }
        self.rebalance_node(new_root)
    }

    /// Rebalances all ancestors from `start` to the root.
    fn rebalance_path(&mut self, start: Option<RopeNodeIndex>) {
        let mut next_node = start;

        while let Some(node_idx) = next_node {
            #[cfg(test)]
            record_edit_branch_visit();

            let parent = self.nodes[node_idx.idx()].parent();
            let old_height = self.nodes[node_idx.idx()].height();
            let new_root = self.rebalance_node(node_idx);
            debug_assert_eq!(self.nodes[new_root.idx()].parent(), parent);

            // Cell lengths are maintained by the editing operation itself. If the subtree
            // height is unchanged, every ancestor's height and balance factor is also unchanged.
            if old_height == self.nodes[new_root.idx()].height() {
                break;
            }
            next_node = parent;
        }
    }

    ///
    /// Used by tests to force a split at a particular position
    ///
    #[cfg(test)]
    pub (super) fn split_at(&mut self, pos: usize) {
        let (offset, node_idx) = self.find_leaf(pos);
        self.split(node_idx, pos-offset);
    }

    ///
    /// Divides a node into two (replacing a leaf node with a branch node). Returns the left-hand node of the split
    ///
    fn split(&mut self, leaf_node_idx: RopeNodeIndex, split_index: usize) -> RopeNodeIndex {
        // Take the leaf node (this leaves it empty)
        let leaf_node = self.nodes[leaf_node_idx.idx()].take();

        match leaf_node {
            RopeNode::Leaf(parent, cells, attribute) => {
                // Split the cells into two halves
                let mut cells       = cells;
                let right_cells     = cells.drain(split_index..cells.len()).collect::<Vec<_>>();
                let mut left_cells  = cells;
                let length          = left_cells.len() + right_cells.len();

                left_cells.shrink_to_fit();

                // Generate the left and right nodes (the current leaf node will become the branch node)
                let left_node       = RopeNode::Leaf(Some(leaf_node_idx), left_cells, attribute.clone());
                let right_node      = RopeNode::Leaf(Some(leaf_node_idx), right_cells, attribute.clone());

                let left_idx        = self.store_new_node(left_node);
                let right_idx       = self.store_new_node(right_node);

                // Replace the leaf node with the new node
                self.nodes[leaf_node_idx.idx()] = RopeNode::Branch(RopeBranch {
                    left:       left_idx,
                    right:      right_idx,
                    length:     length,
                    parent:     parent,
                    height:     1
                });

                self.rebalance_path(parent);
                self.verify_tree("Post-split");

                left_idx
            }

            leaf_node => {
                debug_assert!(false, "Tried to split non-leaf nodes");

                // Not a leaf node: put the node back in the array
                self.nodes[leaf_node_idx.idx()] = leaf_node;

                leaf_node_idx
            }
        }
    }

    ///
    /// Splits an oversized leaf into a balanced subtree of leaves no larger than `MAX_LEAF_LENGTH`
    ///
    /// The subtree keeps the original node index and parent, so the total length and all links
    /// above it remain unchanged. Cells are moved into the new leaves without being cloned.
    ///
    fn cap_leaf_size(&mut self, leaf_node_idx: RopeNodeIndex) {
        #[cfg(test)]
        CAP_LEAF_SIZE_CALLS.with(|calls| calls.set(calls.get() + 1));

        let leaf_len = match &self.nodes[leaf_node_idx.idx()] {
            RopeNode::Leaf(_, cells, _) if cells.len() > MAX_LEAF_LENGTH => cells.len(),
            _ => return,
        };

        // Take the leaf node (this leaves it empty while its replacement subtree is built)
        let leaf_node = self.nodes[leaf_node_idx.idx()].take();

        match leaf_node {
            RopeNode::Leaf(parent, cells, attribute) => {
                let chunk_count   = 1 + (leaf_len - 1) / MAX_LEAF_LENGTH;
                let mut chunks    = Vec::with_capacity(chunk_count);
                let mut cells     = cells.into_iter();

                // Collect each chunk directly from the original vector. In particular, do not
                // repeatedly split at MAX_LEAF_LENGTH: that would copy the remaining cells on
                // every split and make a bulk insertion quadratic.
                for chunk_idx in 0..chunk_count {
                    let remaining_cells = leaf_len - chunk_idx * MAX_LEAF_LENGTH;
                    let chunk_len       = remaining_cells.min(MAX_LEAF_LENGTH);
                    chunks.push(cells.by_ref().take(chunk_len).collect::<Vec<_>>());
                }

                debug_assert!(cells.next().is_none());

                let mut chunks = chunks.into_iter();
                let length = self.store_balanced_leaf_chunks(
                    &mut chunks,
                    chunk_count,
                    leaf_node_idx,
                    parent,
                    &attribute
                );

                debug_assert!(length == leaf_len);
                debug_assert!(chunks.next().is_none());

                self.rebalance_path(parent);
            }

            leaf_node => {
                debug_assert!(false, "Tried to cap a non-leaf node");
                self.nodes[leaf_node_idx.idx()] = leaf_node;
            }
        }

        self.verify_tree("Post leaf size cap");
    }

    ///
    /// Stores a balanced subtree of leaf chunks at `node_idx`, returning its total cell count
    ///
    fn store_balanced_leaf_chunks(
        &mut self,
        chunks:      &mut std::vec::IntoIter<Vec<Cell>>,
        chunk_count: usize,
        node_idx:    RopeNodeIndex,
        parent:      Option<RopeNodeIndex>,
        attribute:   &Arc<Attribute>
    ) -> usize {
        assert!(chunk_count > 0, "Cannot build a leaf subtree with no chunks");

        if chunk_count == 1 {
            let cells  = chunks.next().unwrap();
            let length = cells.len();

            debug_assert!(length <= MAX_LEAF_LENGTH);
            self.nodes[node_idx.idx()] = RopeNode::Leaf(parent, cells, Arc::clone(attribute));

            length
        } else {
            let left_chunk_count  = chunk_count / 2;
            let right_chunk_count = chunk_count - left_chunk_count;

            // Reserve both child indices before recursing. Empty placeholders are always replaced
            // before this operation finishes, and using store_new_node lets us recycle free nodes.
            let left_idx  = self.store_new_node(RopeNode::Empty);
            let right_idx = self.store_new_node(RopeNode::Empty);

            let left_len = self.store_balanced_leaf_chunks(
                chunks, left_chunk_count, left_idx, Some(node_idx), attribute
            );
            let right_len = self.store_balanced_leaf_chunks(
                chunks, right_chunk_count, right_idx, Some(node_idx), attribute
            );
            let length = left_len + right_len;
            let height = self.nodes[left_idx.idx()].height().max(self.nodes[right_idx.idx()].height()) + 1;

            self.nodes[node_idx.idx()] = RopeNode::Branch(RopeBranch {
                left:   left_idx,
                right:  right_idx,
                length,
                parent,
                height
            });

            length
        }
    }

    ///
    /// Inserts a blank node into an existing leaf node (useful when inserting cells with different attributes
    /// to their surroundings). Returns the index of the blank node.
    ///
    fn insert_blank_node(&mut self, leaf_node_idx: RopeNodeIndex, split_index: usize) -> RopeNodeIndex {
        // If the split is right at the start of the node, then this is just a normal split operation at index 0
        if split_index == 0 {
            // As the split is right at the start, we can just add a new item right there
            self.split(leaf_node_idx, 0)
        } else {
            // Take the leaf node (this leaves it empty)
            let leaf_node = &self.nodes[leaf_node_idx.idx()];

            match leaf_node {
                RopeNode::Leaf(_, cells, _) => {
                    if split_index >= cells.len() {
                        // Result is the RHS of the leaf node generated after a single split
                        let lhs_idx = self.split(leaf_node_idx, split_index);
                        let rhs_idx = self.next_leaf_to_the_right(lhs_idx).expect("Split failed to create RHS leaf node");

                        self.verify_tree("insert_blank at end");

                        rhs_idx
                    } else {
                        // Need to make two splits to divide the existing node
                        let lhs_idx     = self.split(leaf_node_idx, split_index);
                        let rhs_idx     = self.next_leaf_to_the_right(lhs_idx).expect("Split failed to create RHS leaf node");
                        let empty_leaf  = self.split(rhs_idx, 0);

                        self.verify_tree("insert blank in middle");

                        empty_leaf
                    }
                }

                _ => {
                    // Can only perform this operation on leaf nodes
                    panic!("Tried to split non-leaf nodes");
                }
            }
        }
    }

    ///
    /// Inserts cells at a leaf position as a balanced subtree of bounded leaves
    ///
    /// The input is chunked directly into its final leaf allocations, avoiding an oversized
    /// intermediate leaf and the subsequent copy performed by `cap_leaf_size`.
    ///
    fn insert_balanced_subtree<NewCells: Iterator<Item=Cell>>(&mut self, leaf_node_idx: RopeNodeIndex, leaf_pos: usize, new_cells: NewCells) {
        let min_chunk_count = 1 + new_cells.size_hint().0.saturating_sub(1) / MAX_LEAF_LENGTH;
        let mut chunks      = Vec::with_capacity(min_chunk_count);
        let mut new_cells   = new_cells;

        // Move each cell directly into its final bounded leaf. Bounded iterators retain the
        // specialized `Take::collect` path used by vectors and other exact-size inputs.
        if new_cells.size_hint().1.is_some() {
            loop {
                let chunk     = new_cells.by_ref().take(MAX_LEAF_LENGTH).collect::<Vec<_>>();
                let chunk_len = chunk.len();

                if chunk_len == 0 {
                    break;
                }

                chunks.push(chunk);
                if chunk_len < MAX_LEAF_LENGTH {
                    break;
                }
            }
        } else {
            // Unknown-size streams cannot use a trusted-length collection. Fill chunks directly,
            // reserving full chunks after the first one and trimming only the final partial chunk.
            let mut chunk = Vec::new();
            for cell in new_cells.by_ref() {
                if chunk.len() == MAX_LEAF_LENGTH {
                    chunks.push(chunk);
                    chunk = Vec::with_capacity(MAX_LEAF_LENGTH);
                }
                chunk.push(cell);
            }

            if !chunk.is_empty() {
                chunk.shrink_to_fit();
                chunks.push(chunk);
            }
        }

        if chunks.is_empty() {
            return;
        }

        let chunk_count = chunks.len();

        // Release the input iterator before allocating tree nodes. For vector-backed iterators
        // this also releases the original input allocation before the subtree is linked.
        drop(new_cells);

        // Reuse an existing empty leaf when possible. Otherwise, split the target leaf and link
        // a new empty leaf at the insertion point. Both cases preserve the surrounding order.
        let leaf_len     = self.nodes[leaf_node_idx.idx()].len();
        let split_index  = leaf_pos.min(leaf_len);
        let insert_node_idx = if leaf_len == 0 {
            leaf_node_idx
        } else {
            self.insert_blank_node(leaf_node_idx, split_index)
        };

        let (parent, attribute) = match &self.nodes[insert_node_idx.idx()] {
            RopeNode::Leaf(parent, cells, attribute) => {
                debug_assert!(cells.is_empty());
                (*parent, Arc::clone(attribute))
            }
            _ => panic!("Balanced insertion point was not an empty leaf")
        };

        let mut chunks = chunks.into_iter();
        let inserted_len = self.store_balanced_leaf_chunks(
            &mut chunks,
            chunk_count,
            insert_node_idx,
            parent,
            &attribute
        );

        debug_assert!(chunks.next().is_none());
        debug_assert_eq!(self.nodes[insert_node_idx.idx()].len(), inserted_len);

        // The insertion point previously had length zero, so every ancestor grows by exactly
        // the size of the new subtree. A root insertion has no ancestors to update.
        let mut next_parent = parent;
        while let Some(branch_idx) = next_parent {
            next_parent = match &mut self.nodes[branch_idx.idx()] {
                RopeNode::Branch(branch) => {
                    branch.length += inserted_len;
                    branch.parent
                }
                _ => {
                    debug_assert!(false, "Parent node is not a branch");
                    None
                }
            };
        }

        self.rebalance_path(parent);
        self.verify_tree("Post balanced insertion");
    }

    /// 
    /// Testing method that calls join_to_right on a specific leaf node
    ///
    #[cfg(test)]
    pub (super) fn join_at(&mut self, pos: usize) {
        self.join_to_right(self.find_leaf(pos).1);
    }

    ///
    /// Corrects the length of a branch node (and its parents if needed) by adding the lengths of its child nodes
    ///
    fn correct_branch_length(&mut self, branch_node_idx: RopeNodeIndex) {
        let mut next_node = Some(branch_node_idx);

        // Process the node and move to the parent
        while let Some(current_node) = next_node {
            #[cfg(test)]
            record_edit_branch_visit();

            match &self.nodes[current_node.idx()] {
                RopeNode::Branch(branch) => { 
                    // Fetch the current length of the branch
                    let current_len = branch.length;

                    // Calculate the 'actual' length of the branch based on its children
                    let actual_len  = self.nodes[branch.left.idx()].len() + self.nodes[branch.right.idx()].len();

                    // If the lengths differ, update the branch and move up the tree
                    if actual_len != current_len {
                        // Continue with the branch's parent
                        next_node = branch.parent;

                        // Update the branch
                        match &mut self.nodes[current_node.idx()] {
                            RopeNode::Branch(branch)    => branch.length = actual_len,
                            _                           => unreachable!()
                        }
                    } else {
                        // No change was needed, nodes have accurate lengths
                        next_node = None;
                    }
                }

                _ => { next_node = None; }
            }
        }
    }

    ///
    /// Joins a leaf node to the node immediately to the right
    ///
    fn join_to_right(&mut self, leaf_node_idx: RopeNodeIndex) {
        self.verify_tree("pre-join");

        // Fetch the node to the right (we do nothing if there's no node to the right)
        let right_node_idx = match self.next_leaf_to_the_right(leaf_node_idx) { Some(rhs) => rhs, None => { return; } };

        // Take the leaf node, leaving it empty
        let leaf_node = self.nodes[leaf_node_idx.idx()].take();
        let mut rebalance_from = None;

        // Remove the branch node for this leaf
        match leaf_node {
            RopeNode::Leaf(parent_node_idx, lhs_cells, _)   => {
                // Fetch the parent node
                let parent_node_idx = match parent_node_idx { Some(idx) => idx, None => { return; } };

                // Take the parent node too
                let parent_node     = self.nodes[parent_node_idx.idx()].take();

                // Should be a branch with one branch being our leaf: pick the other side of the branch
                let (remaining_node_idx, grandparent_node_idx) = match parent_node {
                    RopeNode::Branch(branch) => {
                        if branch.left == leaf_node_idx {
                            (branch.right, branch.parent)
                        } else {
                            debug_assert!(branch.right == leaf_node_idx);
                            (branch.left, branch.parent)
                        }
                    }

                    _ => panic!("Parent node must be a branch node")
                };

                rebalance_from = grandparent_node_idx;

                // Change the grandparent to point at the remaining node
                match grandparent_node_idx {
                    Some(grandparent_node_idx) => {
                        match &mut self.nodes[grandparent_node_idx.idx()] {
                            RopeNode::Branch(grandparent_branch) => {
                                // Replace the left/right node with the remaining node from the original branch
                                if grandparent_branch.left == parent_node_idx {
                                    grandparent_branch.left = remaining_node_idx;
                                } else {
                                    debug_assert!(grandparent_branch.right == parent_node_idx);
                                    grandparent_branch.right = remaining_node_idx;
                                }
                            }

                            _ => panic!("Grandparent node must be a branch node")
                        }
                    }

                    None => {
                        // Found a new root node
                        self.root_node_idx = remaining_node_idx;
                    }
                }

                // Change the remaining node so its parent is the grandparent node
                match &mut self.nodes[remaining_node_idx.idx()] {
                    RopeNode::Leaf(parent, _, _)    => { *parent = grandparent_node_idx; }
                    RopeNode::Branch(branch)        => { branch.parent = grandparent_node_idx; }
                    RopeNode::Empty                 => { panic!("Found an unexpected empty node"); }
                }

                // The parent and leaf node are no longer referenced
                self.free_nodes.push(leaf_node_idx);
                self.free_nodes.push(parent_node_idx);

                // Join the text if the original leaf node is non-empty
                let joined_cells = !lhs_cells.is_empty();
                if joined_cells {
                    match &mut self.nodes[right_node_idx.idx()] {
                        RopeNode::Leaf(parent_idx, rhs_cells, _) => {
                            // The LHS cells are at the start of the new node, so swap them into the existing node
                            let mut cells = lhs_cells;
                            mem::swap(&mut cells, rhs_cells);

                            // After the swap, lhs_cells contain the cells to append to the end
                            rhs_cells.extend(cells);

                            // Fix this node's length
                            parent_idx.map(|parent_idx| self.correct_branch_length(parent_idx));
                        }

                        _ => {
                            panic!("RHS of a join operation was not a leaf node");
                        }
                    }
                }

                // Fix the grandparent node length
                grandparent_node_idx.map(|grandparent_node_idx| self.correct_branch_length(grandparent_node_idx));

                // Joining two bounded leaves can still exceed the limit, so cap the result too
                if joined_cells {
                    self.cap_leaf_size(right_node_idx);
                }
            }

            leaf_node => {
                // Not a leaf node: replace it and stop
                debug_assert!(false, "Tried to join a non-leaf node");
                self.nodes[leaf_node_idx.idx()] = leaf_node;
            }
        }

        self.rebalance_path(rebalance_from);
        self.verify_tree("post-join");
    }

    ///
    /// Given a leaf-node, replaces a range of cells with some new values
    ///
    fn replace_cells<Cells: Iterator<Item=Cell>>(&mut self, leaf_node_idx: RopeNodeIndex, range: Range<usize>, new_cells: Cells) {
        self.verify_tree("Pre replace_cells");

        if let RopeNode::Leaf(parent_idx, cells, attributes) = &mut self.nodes[leaf_node_idx.idx()] {
            // Adjust the range to fit in the cell range
            let mut range = range;
            if range.start > cells.len()    { range.start = cells.len(); }
            if range.end > cells.len()      { range.end = cells.len(); }

            // Work out the length difference
            let old_length = cells.len() as i64;

            // Substitute in the new cells
            cells.splice(range, new_cells);
            let length_diff = (cells.len() as i64) - old_length;

            if cells.is_empty() {
                // Empty nodes are always considered to have the default attributes
                *attributes = Arc::new(Attribute::default());
            }

            // Update the lengths in the branches above this node
            let mut parent_idx = *parent_idx;

            while let Some(branch_idx) = parent_idx {
                #[cfg(test)]
                record_edit_branch_visit();

                if let RopeNode::Branch(branch) = &mut self.nodes[branch_idx.idx()] {
                    // Adjust the branch length according to this replacement
                    branch.length = ((branch.length as i64) + length_diff) as usize;

                    // Continue with the parent of this node
                    parent_idx = branch.parent;
                } else {
                    // The tree is malformed
                    debug_assert!(false, "Parent node is not a branch");
                    parent_idx = None;
                }
            }

            self.verify_tree("Post replace cells");
        } else {
            debug_assert!(false, "Tried to replace text in a leaf node");
        }
    }

    ///
    /// Finds the leaf node containing the specified index. The value returned is the leaf node and the
    /// offset from the rope start of the node start
    ///
    fn find_leaf(&self, idx: usize) -> (usize, RopeNodeIndex) {
        // Start at the current node
        let mut current_node    = self.root_node_idx;
        let mut offset          = 0;

        // Hunt for the leaf node that will contain this index
        // For the purposes of this search, the last node contains all following indexes
        while let RopeNode::Branch(branch) = &self.nodes[current_node.idx()] {
            #[cfg(test)]
            FIND_LEAF_BRANCH_VISITS.with(|visits| visits.set(visits.get() + 1));

            // Get the left and right-hand nodes
            let left_idx    = branch.left;
            let right_idx   = branch.right;

            // Decide whether or not to follow to the left or right-hand side. If the offset is between nodes, we choose the left-hand side.
            let left_len    = self.nodes[left_idx.idx()].len();

            if (idx - offset) <= left_len {
                current_node    = left_idx;
            } else {
                offset          += left_len;
                current_node    = right_idx;
            }
        }

        // Result is the leaf node we found
        (offset, current_node)
    }

    ///
    /// Finds the next leaf-node to the right of a particular node (None for the last node in the tree)
    ///
    pub (super) fn next_leaf_to_the_right(&self, node_idx: RopeNodeIndex) -> Option<RopeNodeIndex> {
        // The initial node is the 'left' node which we're trying to find the RHS for
        let mut left_node_idx           = node_idx;
        let mut maybe_parent_node_idx   = self.nodes[left_node_idx.idx()].parent();

        // Move up the tree until the left node is on the left-hand side
        let mut right_node_idx          = None;

        while let Some(parent_node_idx) = maybe_parent_node_idx {
            #[cfg(test)]
            record_edit_branch_visit();

            if let RopeNode::Branch(parent_branch) = &self.nodes[parent_node_idx.idx()] {
                if left_node_idx == parent_branch.left {
                    // We can follow the RHS of the parent node to find the neighboring element
                    right_node_idx = Some(parent_branch.right);
                    break;
                } else {
                    // Move up the tree
                    debug_assert!(left_node_idx == parent_branch.right);

                    maybe_parent_node_idx   = parent_branch.parent;
                    left_node_idx           = parent_node_idx;
                }
            } else {
                debug_assert!(false, "Parent node was not a branch");
                maybe_parent_node_idx = None;
            }
        }

        // Move right then down from the parent node until we reach a leaf node
        if let Some(right_node_idx) = right_node_idx {
            let mut next_node = right_node_idx;

            while let RopeNode::Branch(branch) = &self.nodes[next_node.idx()] {
                #[cfg(test)]
                record_edit_branch_visit();

                next_node = branch.left;
            }

            Some(next_node)
        } else {
            None
        }
    }

    ///
    /// Finishes a branch after its edited children have been processed. Empty children are
    /// collapsed here, bottom-up, rather than by repeatedly joining leaves and walking parents.
    ///
    fn finish_replace_branch(
        &mut self,
        branch_node_idx: RopeNodeIndex,
        left_result:     (RopeNodeIndex, usize),
        right_result:    (RopeNodeIndex, usize)
    ) -> (RopeNodeIndex, usize) {
        let parent = match &self.nodes[branch_node_idx.idx()] {
            RopeNode::Branch(branch) => branch.parent,
            _                        => panic!("Replacement finish node was not a branch")
        };

        if left_result.1 > 0 && right_result.1 > 0 {
            match &mut self.nodes[branch_node_idx.idx()] {
                RopeNode::Branch(branch) => {
                    branch.left  = left_result.0;
                    branch.right = right_result.0;
                }

                _ => unreachable!()
            }

            let new_root = self.rebalance_node(branch_node_idx);
            let length   = self.nodes[new_root.idx()].len();
            return (new_root, length);
        }

        // A zero-length result is always represented by one empty leaf. Keep the non-empty
        // side where possible; if both sides are empty, retaining the left leaf gives the root
        // the same default-attribute empty-rope representation as the old join path.
        let (survivor, discarded) = if left_result.1 > 0 {
            (left_result, right_result)
        } else if right_result.1 > 0 {
            (right_result, left_result)
        } else {
            (left_result, right_result)
        };

        debug_assert_eq!(discarded.1, 0);
        debug_assert!(matches!(&self.nodes[discarded.0.idx()], RopeNode::Leaf(_, cells, _) if cells.is_empty()));
        self.nodes[discarded.0.idx()].take();
        self.free_nodes.push(discarded.0);

        let mut survivor_node = self.nodes[survivor.0.idx()].take();
        match &mut survivor_node {
            RopeNode::Leaf(survivor_parent, _, _) => { *survivor_parent = parent; }
            RopeNode::Branch(branch)              => { branch.parent = parent; }
            RopeNode::Empty                       => { panic!("Replacement survivor was empty"); }
        }
        self.nodes[survivor.0.idx()] = survivor_node;

        debug_assert!(matches!(&self.nodes[branch_node_idx.idx()], RopeNode::Branch(..)));
        self.nodes[branch_node_idx.idx()].take();
        self.free_nodes.push(branch_node_idx);

        (survivor.0, survivor.1)
    }

    ///
    /// Replaces a range that continues beyond its initial leaf. An explicit post-order stack
    /// visits affected branches once, using their original lengths for offsets. Branch lengths
    /// are then written once on the way back up, and empty branches are collapsed bottom-up.
    ///
    /// This avoids the old sequence of per-leaf ancestor updates, successor searches, and joins.
    /// The explicit stack also keeps the operation safe on arbitrarily degenerate trees.
    ///
    fn replace_across_leaves<NewCells: Iterator<Item=Cell>>(
        &mut self,
        absolute_range: Range<usize>,
        leaf_offset:    usize,
        leaf_node_idx:  RopeNodeIndex,
        leaf_len:       usize,
        new_cells:      NewCells
    ) {
        enum Frame {
            Visit {
                node_idx: RopeNodeIndex,
                offset:   usize
            },
            Emit(RopeNodeIndex, usize),
            AfterLeft {
                branch_idx:  RopeNodeIndex,
                right_idx:   RopeNodeIndex,
                right_offset: usize,
                right_len:   usize,
                visit_right: bool
            },
            AfterRight {
                branch_idx:   RopeNodeIndex,
                left_result:  (RopeNodeIndex, usize)
            }
        }

        let overlaps = |offset: usize, len: usize| {
            absolute_range.start < offset + len && absolute_range.end > offset
        };
        let contains_target = |offset: usize, len: usize| {
            if leaf_len == 0 {
                // An empty insertion leaf can lie exactly on a child boundary. Visiting both
                // boundary paths is still O(depth); only the matching node index is modified.
                leaf_offset >= offset && leaf_offset <= offset + len
            } else {
                leaf_offset >= offset && leaf_offset < offset + len
            }
        };

        let root_node_idx = self.root_node_idx;
        let mut new_cells  = Some(new_cells);
        let mut stack      = vec![Frame::Visit { node_idx: root_node_idx, offset: 0 }];
        let mut last_result = None;

        while let Some(frame) = stack.pop() {
            match frame {
                Frame::Emit(node_idx, len) => {
                    last_result = Some((node_idx, len));
                }

                Frame::Visit { node_idx, offset } => {
                    let node_len = self.nodes[node_idx.idx()].len();

                    match &self.nodes[node_idx.idx()] {
                        RopeNode::Leaf(..) => {
                            let is_target = node_idx == leaf_node_idx;
                            if !is_target && !overlaps(offset, node_len) {
                                last_result = Some((node_idx, node_len));
                                continue;
                            }

                            let start = absolute_range.start.saturating_sub(offset).min(node_len);
                            let end   = absolute_range.end.saturating_sub(offset).min(node_len);
                            debug_assert!(start <= end, "Replacement range was not ordered within its leaf");

                            let new_len = match &mut self.nodes[node_idx.idx()] {
                                RopeNode::Leaf(_, cells, attributes) => {
                                    if is_target {
                                        let replacement = new_cells.take().expect("Replacement leaf was visited more than once");
                                        cells.splice(start..end, replacement);
                                    } else {
                                        cells.splice(start..end, iter::empty());
                                    }

                                    if cells.is_empty() {
                                        *attributes = Arc::new(Attribute::default());
                                    }

                                    cells.len()
                                }

                                _ => unreachable!()
                            };

                            last_result = Some((node_idx, new_len));
                        }

                        RopeNode::Branch(branch) => {
                            #[cfg(test)]
                            record_edit_branch_visit();

                            let left_idx   = branch.left;
                            let right_idx  = branch.right;
                            let left_len   = self.nodes[left_idx.idx()].len();
                            let right_len  = self.nodes[right_idx.idx()].len();
                            let right_offset = offset + left_len;

                            let visit_left = contains_target(offset, left_len) || overlaps(offset, left_len);
                            let visit_right = contains_target(right_offset, right_len) || overlaps(right_offset, right_len);
                            debug_assert!(visit_left || visit_right, "Replacement did not intersect the current branch");

                            stack.push(Frame::AfterLeft {
                                branch_idx: node_idx,
                                right_idx,
                                right_offset,
                                right_len,
                                visit_right
                            });

                            if visit_left {
                                stack.push(Frame::Visit { node_idx: left_idx, offset });
                            } else {
                                stack.push(Frame::Emit(left_idx, left_len));
                            }
                        }

                        RopeNode::Empty => { panic!("Replacement encountered a free node"); }
                    }
                }

                Frame::AfterLeft { branch_idx, right_idx, right_offset, right_len, visit_right } => {
                    let left_result = last_result.take().expect("Missing left replacement result");
                    stack.push(Frame::AfterRight { branch_idx, left_result });

                    if visit_right {
                        stack.push(Frame::Visit { node_idx: right_idx, offset: right_offset });
                    } else {
                        stack.push(Frame::Emit(right_idx, right_len));
                    }
                }

                Frame::AfterRight { branch_idx, left_result } => {
                    let right_result = last_result.take().expect("Missing right replacement result");
                    last_result = Some(self.finish_replace_branch(branch_idx, left_result, right_result));
                }
            }
        }

        let (new_root_idx, _) = last_result.take().expect("Replacement produced no root result");
        self.root_node_idx = new_root_idx;

        debug_assert!(new_cells.is_none(), "Replacement leaf was not visited");
        debug_assert!(self.nodes[new_root_idx.idx()].parent().is_none(), "Replacement root retained a parent");
    }

    ///
    /// Performs a replacement operation on a particular leaf node
    ///
    fn replace_leaf<NewCells: Iterator<Item=Cell>>(&mut self, absolute_range: Range<usize>, leaf_offset: usize, leaf_node_idx: RopeNodeIndex, new_cells: NewCells) {
        // Get the initial leaf length
        let leaf_len    = self.nodes[leaf_node_idx.idx()].len();
        let leaf_pos    = absolute_range.start - leaf_offset;

        // Exact-size iterators can bypass the oversized intermediate leaf entirely. Keep the
        // existing path for smaller and unknown-size inputs rather than buffering every edit.
        if absolute_range.start == absolute_range.end && new_cells.size_hint().0 > MAX_LEAF_LENGTH {
            self.insert_balanced_subtree(leaf_node_idx, leaf_pos, new_cells);
            return;
        }

        if leaf_pos + absolute_range.len() > leaf_len {
            self.replace_across_leaves(absolute_range, leaf_offset, leaf_node_idx, leaf_len, new_cells);

            // Capping preserves the subtree length, so the lengths computed by the post-order
            // traversal remain valid. The target may have been freed if it became empty.
            if matches!(&self.nodes[leaf_node_idx.idx()], RopeNode::Leaf(..)) {
                self.cap_leaf_size(leaf_node_idx);
            }

            self.verify_tree("Post multi-leaf replace");
            return;
        }

        // Replace within the leaf node
        self.replace_cells(leaf_node_idx, (absolute_range.start-leaf_offset)..(absolute_range.end-leaf_offset), new_cells);

        // If the original target node is empty, join it to the right
        if self.nodes[leaf_node_idx.idx()].len() == 0 {
            self.join_to_right(leaf_node_idx);
        }

        // A replacement can add any number of cells to its target leaf. If the leaf was empty it
        // may have been freed by join_to_right, so only cap it if it is still a leaf.
        if matches!(&self.nodes[leaf_node_idx.idx()], RopeNode::Leaf(..)) {
            self.cap_leaf_size(leaf_node_idx);
        }

        self.verify_tree("Post replace leaf");
    }

    ///
    /// Replaces cells, optionally inheriting attributes from the first replaced cell.
    ///
    /// `find_leaf` chooses the left leaf at a boundary, which is useful for insertions but
    /// means that a non-empty replacement can otherwise inherit attributes from the cell
    /// before the replacement range. When `inherit_first_replaced_cell` is set, move to the
    /// leaf containing the first replaced cell before doing the replacement.
    ///
    fn replace_with_inheritance<NewCells: Iterator<Item=Cell>>(
        &mut self, 
        range:                          Range<usize>, 
        new_cells:                      NewCells,
        inherit_first_replaced_cell:    bool
    ) {
        // Find the replacement position
        let (mut leaf_offset, mut leaf_node) = self.find_leaf(range.start);

        if inherit_first_replaced_cell && range.start < range.end {
            // A non-empty range starts in the leaf to the right when find_leaf returns a
            // leaf ending at range.start. Skip empty leaves as they contain no replaced cell.
            loop {
                let leaf_end = leaf_offset + self.nodes[leaf_node.idx()].len();
                if range.start != leaf_end {
                    break;
                }

                match self.next_leaf_to_the_right(leaf_node) {
                    Some(next_leaf) => {
                        leaf_offset = leaf_end;
                        leaf_node   = next_leaf;
                    }
                    None => break,
                }
            }
        }

        // Split the leaf node if necessary (ie, if we need to insert cells more than SPLIT_LENGTH cells before the end)
        let position_in_leaf = range.start - leaf_offset;
        if self.nodes[leaf_node.idx()].len()-position_in_leaf > SPLIT_LENGTH {
            // Split the leaf node
            let lhs_idx = self.split(leaf_node, position_in_leaf);

            if inherit_first_replaced_cell && range.start < range.end {
                // Use the leaf returned by split directly. A fresh find_leaf can select
                // an earlier leaf when the split is at the start of a boundary leaf.
                // Both halves have the same attributes, so the LHS is suitable here.
                leaf_node = lhs_idx;
            } else {
                // Preserve the left-hand insertion behavior for empty ranges and the
                // explicit-attribute replacement path.
                let (new_leaf_offset, new_leaf_node) = self.find_leaf(range.start);
                debug_assert!(leaf_offset == new_leaf_offset);
                leaf_node   = new_leaf_node;
                leaf_offset = new_leaf_offset;
            }
        }

        // Delegate the replacement to replace_leaf
        self.replace_leaf(range, leaf_offset, leaf_node, new_cells);
    }

    ///
    /// Reads the cell values for a range in this rope
    ///
    pub fn read_cells<'a>(&'a self, range: Range<usize>) -> AttributedRopeIterator<'a, Cell, Attribute> {
        // Find the first cell in the range
        let (node_offset, node_idx) = self.find_leaf(range.start);

        // Create an iterator for the remaining cells
        AttributedRopeIterator {
            rope:               self,
            node_idx:           node_idx,
            node_offset:        range.start-node_offset,
            remaining_cells:    range.end-range.start
        }
    }

    ///
    /// Rebuilds the tree of this rope so that it is balanced, without compacting attribute runs
    ///
    /// Editing keeps the tree AVL-balanced automatically. This method additionally rebuilds a
    /// perfectly balanced tree and releases unused arena slots, which can be useful after a batch
    /// of edits or before measuring memory usage.
    ///
    /// This only changes the tree topology. Non-empty leaves are reused as-is, preserving their
    /// cell allocations, capacities, boundaries, and attribute Arcs. Adjacent leaves are not
    /// combined even when their attributes compare equal, and no cells are visited or moved.
    /// Empty leaves are discarded. The running time is O(L), where L is the number of leaves.
    ///
    /// Use `rebalance_and_compact` to also combine adjacent equal-attribute runs and split oversized runs.
    ///
    pub fn rebalance(&mut self) {
        // Take the old nodes so the leaves and attribute Arcs can be moved into the new tree
        let mut old_nodes = mem::take(&mut self.nodes);
        let leaves        = Self::take_leaves(&mut old_nodes, self.root_node_idx);

        self.rebuild_balanced(leaves, "post-rebalance");
    }

    ///
    /// Combines adjacent leaves with matching attributes and splits runs into bounded leaves
    ///
    /// Unlike `rebalance`, this operation may move cells and replace their allocations. Complete
    /// bounded runs are reused where possible. The resulting leaves are arranged in a balanced
    /// tree, and the sequence of cells and their effective attributes are preserved.
    ///
    pub fn rebalance_and_compact(&mut self) {
        let mut old_nodes = mem::take(&mut self.nodes);
        let leaves        = Self::take_leaves(&mut old_nodes, self.root_node_idx);
        let runs          = Self::combine_runs(leaves);

        self.rebuild_balanced(runs, "post-run-compaction");
    }

    ///
    /// Replaces the node arena with a balanced tree containing the supplied leaves in order
    ///
    fn rebuild_balanced(&mut self, leaves: Vec<(Vec<Cell>, Arc<Attribute>)>, why: &'static str) {
        let leaf_count = leaves.len();

        // A tree with n leaves has n-1 branch nodes. Empty ropes have one empty leaf instead.
        let node_capacity = if leaf_count == 0 { 1 } else { leaf_count.saturating_mul(2) - 1 };
        let mut nodes     = Vec::with_capacity(node_capacity);

        let root_node_idx = if leaf_count == 0 {
            // Empty ropes are represented by a single empty leaf node with the default attributes
            nodes.push(RopeNode::Leaf(None, vec![], Arc::new(Attribute::default())));
            RopeNodeIndex::new(0)
        } else {
            let mut leaves = leaves.into_iter();
            Self::build_balanced_tree(&mut leaves, leaf_count, &mut nodes)
        };

        // Replace the tree, discarding all of the old nodes
        self.nodes          = nodes;
        self.root_node_idx  = root_node_idx;
        self.free_nodes     = vec![];

        self.verify_tree(why);
    }

    ///
    /// Takes the non-empty leaves from a tree in order without combining or splitting them
    ///
    fn take_leaves(nodes: &mut [RopeNode<Cell, Attribute>], root_node_idx: RopeNodeIndex) -> Vec<(Vec<Cell>, Arc<Attribute>)> {
        // An explicit stack avoids recursion on degenerate trees. Push right before left so the
        // leaves are taken in rope order.
        let mut leaves  = vec![];
        let mut pending = vec![root_node_idx];

        while let Some(node_idx) = pending.pop() {
            match nodes[node_idx.idx()].take() {
                RopeNode::Leaf(_, cells, attributes) => {
                    if !cells.is_empty() {
                        leaves.push((cells, attributes));
                    }
                }

                RopeNode::Branch(branch) => {
                    pending.push(branch.right);
                    pending.push(branch.left);
                }

                RopeNode::Empty => {}
            }
        }

        leaves
    }

    ///
    /// Combines adjacent leaves with matching attributes and splits the result into leaves no
    /// larger than `MAX_LEAF_LENGTH`. Cells are moved without cloning, and chunks of a split run
    /// share their attribute Arc.
    ///
    fn combine_runs(leaves: Vec<(Vec<Cell>, Arc<Attribute>)>) -> Vec<(Vec<Cell>, Arc<Attribute>)> {
        // Work out the final attribute run sizes before moving any cells. This lets each output
        // leaf allocate once, avoiding both repeated reallocations and cloning the cells.
        let mut run_sizes = vec![];
        let mut start     = 0;

        while start < leaves.len() {
            let mut end        = start + 1;
            let mut cell_count = leaves[start].0.len();

            while end < leaves.len() && leaves[end].1.as_ref() == leaves[start].1.as_ref() {
                cell_count += leaves[end].0.len();
                end        += 1;
            }

            run_sizes.push((end-start, cell_count));
            start = end;
        }

        // Move each cell directly from its old leaf into its final bounded leaf without cloning.
        // A leaf that crosses a chunk boundary is drained only at the boundary.
        let mut leaves = leaves.into_iter();
        let run_capacity = run_sizes.iter()
            .map(|(_, cell_count)| 1 + (cell_count - 1) / MAX_LEAF_LENGTH)
            .sum();
        let mut runs = Vec::with_capacity(run_capacity);

        for (leaf_count, cell_count) in run_sizes {
            // A single bounded leaf already is the complete output run. Preserve its cell
            // allocation, capacity, and attribute Arc instead of copying it into a new leaf.
            if leaf_count == 1 && cell_count <= MAX_LEAF_LENGTH {
                runs.push(leaves.next().unwrap());
                continue;
            }

            let (mut remaining_cells, attributes) = leaves.next().unwrap();
            let mut attributes                    = Some(attributes);
            let mut leaves_remaining              = leaf_count - 1;
            let chunk_count                       = 1 + (cell_count - 1) / MAX_LEAF_LENGTH;

            for chunk_idx in 0..chunk_count {
                let remaining_in_run = cell_count - chunk_idx * MAX_LEAF_LENGTH;
                let chunk_len        = remaining_in_run.min(MAX_LEAF_LENGTH);
                let mut cells        = Vec::with_capacity(chunk_len);

                while cells.len() < chunk_len {
                    let needed = chunk_len - cells.len();

                    if remaining_cells.len() > needed {
                        // Keep the unused tail in its original allocation for the next chunk
                        cells.extend(remaining_cells.drain(..needed));
                    } else {
                        cells.append(&mut remaining_cells);

                        if cells.len() < chunk_len {
                            let (next_cells, _) = leaves.next().unwrap();
                            debug_assert!(leaves_remaining > 0);
                            leaves_remaining -= 1;
                            remaining_cells = next_cells;
                        }
                    }
                }

                // Reuse the original Arc for the final chunk and only clone the Arc (not the
                // attribute itself) when one run needs to be spread over multiple leaves.
                let chunk_attributes = if chunk_idx + 1 == chunk_count {
                    attributes.take().unwrap()
                } else {
                    Arc::clone(attributes.as_ref().unwrap())
                };

                runs.push((cells, chunk_attributes));
            }

            debug_assert!(remaining_cells.is_empty());
            debug_assert!(leaves_remaining == 0);
            debug_assert!(attributes.is_none());
        }

        debug_assert!(leaves.next().is_none());
        runs
    }

    ///
    /// Builds a balanced tree by consuming (cells, attributes) leaves in order, appending the nodes
    /// to `nodes` and returning the index of the root of the resulting tree
    ///
    fn build_balanced_tree(leaves: &mut std::vec::IntoIter<(Vec<Cell>, Arc<Attribute>)>, leaf_count: usize, nodes: &mut Vec<RopeNode<Cell, Attribute>>) -> RopeNodeIndex {
        assert!(leaf_count > 0, "Cannot build a balanced tree with no leaves");

        if leaf_count == 1 {
            // The final node is a leaf
            let (cells, attributes) = leaves.next().unwrap();

            nodes.push(RopeNode::Leaf(None, cells, attributes));
            RopeNodeIndex::new(nodes.len()-1)
        } else {
            // Build the left and right subtrees from consecutive halves of the leaves
            let left_leaf_count  = leaf_count/2;
            let right_leaf_count = leaf_count-left_leaf_count;
            let left_idx         = Self::build_balanced_tree(leaves, left_leaf_count, nodes);
            let right_idx        = Self::build_balanced_tree(leaves, right_leaf_count, nodes);

            // Combine the two subtrees into a branch
            let length = nodes[left_idx.idx()].len() + nodes[right_idx.idx()].len();
            let height = nodes[left_idx.idx()].height().max(nodes[right_idx.idx()].height()) + 1;

            nodes.push(RopeNode::Branch(RopeBranch {
                left:   left_idx,
                right:  right_idx,
                length: length,
                parent: None,
                height
            }));

            let branch_idx = RopeNodeIndex::new(nodes.len()-1);

            // The children of the new branch now have this node as their parent
            Self::set_node_parent(nodes, left_idx, branch_idx);
            Self::set_node_parent(nodes, right_idx, branch_idx);

            branch_idx
        }
    }

    ///
    /// Updates the parent of a node in a list of nodes
    ///
    fn set_node_parent(nodes: &mut [RopeNode<Cell, Attribute>], node_idx: RopeNodeIndex, parent: RopeNodeIndex) {
        match &mut nodes[node_idx.idx()] {
            RopeNode::Leaf(parent_idx, _, _)    => { *parent_idx = Some(parent); }
            RopeNode::Branch(branch)            => { branch.parent = Some(parent); }
            RopeNode::Empty                     => { debug_assert!(false, "Cannot set the parent of an empty node"); }
        }
    }

    ///
    /// Returns the cached root height in O(1).
    ///
    #[cfg(test)]
    pub(super) fn cached_height(&self) -> u8 {
        self.root_node().height()
    }

    /// Returns the depth of the tree (the number of branches on the longest path from the root to a leaf)
    ///
    #[cfg(test)]
    pub (super) fn depth(&self) -> usize {
        self.depth_of_node(self.root_node_idx)
    }

    ///
    /// Returns the depth of the subtree rooted at a particular node
    ///
    #[cfg(test)]
    fn depth_of_node(&self, node_idx: RopeNodeIndex) -> usize {
        match &self.nodes[node_idx.idx()] {
            RopeNode::Branch(branch)    => 1 + self.depth_of_node(branch.left).max(self.depth_of_node(branch.right)),
            _                           => 0
        }
    }

    ///
    /// Returns the number of leaf nodes in the tree
    ///
    #[cfg(test)]
    pub (super) fn leaf_count(&self) -> usize {
        self.nodes.iter().filter(|node| matches!(node, RopeNode::Leaf(..))).count()
    }
}

impl<Cell, Attribute> Rope for AttributedRope<Cell, Attribute> 
where   
Cell:       Clone, 
Attribute:  PartialEq+Clone+Default {
    type Cell           = Cell;
    type Attribute      = Attribute;

    ///
    /// Returns the number of cells in this rope
    ///
    fn len(&self) -> usize {
        match self.root_node() {
            RopeNode::Empty                         => 0,
            RopeNode::Leaf(_parent, cells, _attr)   => cells.len(),
            RopeNode::Branch(branch)                => branch.length
        }
    }

    ///
    /// Reads the cell values for a range in this rope
    ///
    fn read_cells<'a>(&'a self, range: Range<usize>) -> Box<dyn 'a+Iterator<Item=&'a Self::Cell>> {
        Box::new(self.read_cells(range))
    }

    ///
    /// Returns the attributes set at the specified location and their extent
    ///
    fn read_attributes<'a>(&'a self, pos: usize) -> (&'a Attribute, Range<usize>) {
        // Find the node at the requested location
        let (leaf_offset, leaf_node_idx)    = self.find_leaf(pos);
        let leaf_node                       = &self.nodes[leaf_node_idx.idx()];
        let leaf_node_len                   = leaf_node.len();

        // Move to the right if the position is at the end of the node
        let (leaf_offset, leaf_node_idx)    = if pos >= leaf_offset + leaf_node_len {
            match self.next_leaf_to_the_right(leaf_node_idx) {
                Some(new_idx)   => (leaf_offset + leaf_node_len, new_idx),
                None            => (leaf_offset, leaf_node_idx)
            }
        } else {
            (leaf_offset, leaf_node_idx)
        };

        let leaf_node                       = &self.nodes[leaf_node_idx.idx()];
        let leaf_node_len                   = leaf_node.len();

        // Read the attributes of the node we found
        let attributes                      = match leaf_node {
            RopeNode::Leaf(_, _, attr)  => attr,
            _                           => panic!("Found node was not a leaf node")
        };
        let mut extent                      = leaf_offset..(leaf_offset+leaf_node_len);

        // Move to the right to find the full extent of the attributes
        let mut last_node_idx = leaf_node_idx;
        loop {
            // Move to the right
            let next_node_idx = match self.next_leaf_to_the_right(last_node_idx) {
                Some(idx)   => idx,
                None        => { break; }
            };

            // Check that the attributes match the previous node
            let next_node = &self.nodes[next_node_idx.idx()];
            match next_node {
                RopeNode::Leaf(_, _, next_attr)  => {
                    if !(**next_attr).eq(&**attributes) {
                        break;
                    }
                }
                _ => { debug_assert!(false, "Neighboring node was not a leaf node"); break; }
            }

            // Grow the extent if the attributes match
            extent.end += next_node.len();

            // Keep going from this next node
            last_node_idx = next_node_idx;
        }

        (&**attributes, extent)
    }
}

impl<Cell, Attribute> RopeMut for AttributedRope<Cell, Attribute> 
where
    Cell:       Clone, 
    Attribute:  PartialEq+Clone+Default,
{
    ///
    /// Performs the specified editing action to this rope
    ///
    fn edit(&mut self, action: RopeAction<Self::Cell, Self::Attribute>) {
        match action {
            RopeAction::Replace(range, new_cells)                               => { self.replace(range, new_cells); }
            RopeAction::SetAttributes(range, new_attributes)                    => { self.set_attributes(range, new_attributes); }
            RopeAction::ReplaceAttributes(range, new_cells, new_attributes)     => { self.replace_attributes(range, new_cells, new_attributes); }
        }
    }

    ///
    /// Replaces a range of cells. The attributes applied to the new cells will be the same
    /// as the attributes that were applied to the first cell in the replacement range
    ///
    fn replace<NewCells: IntoIterator<Item=Self::Cell>>(&mut self, range: Range<usize>, new_cells: NewCells) {
        self.replace_with_inheritance(range, new_cells.into_iter(), true);
    }

    ///
    /// Sets the attributes for a range of cells
    ///
    fn set_attributes(&mut self, range: Range<usize>, new_attributes: Self::Attribute) {
        let len                 = self.len();
        let mut remaining_range = range;
        let new_attributes      = Arc::new(new_attributes);

        // Algorithm won't teminate if we try to set attributes beyond the end of the rope
        if remaining_range.start > len  { remaining_range.start = len; }
        if remaining_range.end > len    { remaining_range.end = len; }

        // Get the current leaf node
        let (mut leaf_offset, mut leaf_node_idx) = self.find_leaf(remaining_range.start);

        // Iterate until we've covered the entire range
        while remaining_range.start < remaining_range.end {
            let leaf_node   = &self.nodes[leaf_node_idx.idx()];
            let leaf_len    = leaf_node.len();
            let leaf_attr   = match leaf_node { RopeNode::Leaf(_, _, leaf_attributes) => leaf_attributes, _ => { break; } };

            // remaining_range.start must be within the current leaf node
            if (**leaf_attr).eq(&*new_attributes) {
                // This region already has the correct attributes, so move to the right
                remaining_range.start = leaf_offset + leaf_len;
                leaf_offset     += leaf_len;
                leaf_node_idx   = match self.next_leaf_to_the_right(leaf_node_idx) { Some(idx) => idx, None => { break; } };

            } else if remaining_range.start >= leaf_offset + leaf_len {
                // Range starts at the end of the current leaf node, so move to the right
                leaf_offset     += leaf_len;
                leaf_node_idx   = match self.next_leaf_to_the_right(leaf_node_idx) { Some(idx) => idx, None => { break; } };

            } else if remaining_range.start != leaf_offset {
                // The attributes start in the middle of the current leaf node, so split it and try again
                let split_pos   = remaining_range.start - leaf_offset;
                leaf_node_idx   = self.split(leaf_node_idx, split_pos);
                leaf_node_idx   = match self.next_leaf_to_the_right(leaf_node_idx) { Some(idx) => idx, None => { break; } };
                leaf_offset     += split_pos;

            } else if remaining_range.end < leaf_offset + leaf_len {
                // The attributes end before the end of the current leaf node, so split it and try again
                let split_pos   = remaining_range.end - leaf_offset;
                leaf_node_idx   = self.split(leaf_node_idx, split_pos);

            } else {
                // The entire range is to be set with the new attribute
                match &mut self.nodes[leaf_node_idx.idx()] {
                    RopeNode::Leaf(_, _, leaf_attributes)   => { *leaf_attributes = Arc::clone(&new_attributes); }
                    _                                       => { debug_assert!(false, "Missing leaf node"); }
                }

                // Move to the right to continue setting attributes
                remaining_range.start = leaf_offset + leaf_len;
                leaf_offset     += leaf_len;
                leaf_node_idx   = match self.next_leaf_to_the_right(leaf_node_idx) { Some(idx) => idx, None => { break; } };

            }
        }
    }

    ///
    /// Replaces a range of cells and sets the attributes for them.
    ///
    fn replace_attributes<NewCells: IntoIterator<Item=Self::Cell>>(&mut self, range: Range<usize>, new_cells: NewCells, new_attributes: Self::Attribute) {
        // There are three cases to deal with here:
        //   * range starts in an existing cell with different attributes (we insert a blank cell and set the attributes there)
        //   * range is in an existing cell with the same attributes (just add to the cell)
        //   * range is at the start of an existing cell with different attributes but covers the entire cell (change the attributes and replace the cell)

        let (leaf_offset, leaf_node_idx)    = self.find_leaf(range.start);
        let leaf_node                       = &self.nodes[leaf_node_idx.idx()];
        let leaf_attributes                 = match leaf_node {
            RopeNode::Leaf(_, _, attributes)    => attributes,
            _                                   => { debug_assert!(false, "Failed to find leafnode while replacing text"); return; }
        };

        if (&**leaf_attributes).eq(&new_attributes) {
            // Attributes are unchanged for this node
            // TODO: a small optimisation would be to avoid searching for the node again in this step
            self.replace_with_inheritance(range, new_cells.into_iter(), false);
        } else if leaf_offset == range.start && leaf_node.len() < range.len() {
            // Leaf node has different attributes but the entire node is covered, so we can just replace the attributes of the existing node

            // Replace attributes
            match &mut self.nodes[leaf_node_idx.idx()] {
                RopeNode::Leaf(_, _, attributes)    => *attributes = Arc::new(new_attributes),
                _                                   => debug_assert!(false, "Failed to find a leaf node to set attributes on")
            }

            // Replace contents
            // TODO: same optimisation as before
            self.replace_with_inheritance(range, new_cells.into_iter(), false);
        } else {
            // Create a blank node and insert the attributes there
            let empty_node_idx = self.insert_blank_node(leaf_node_idx, range.start - leaf_offset);

            // Replace attributes
            match &mut self.nodes[empty_node_idx.idx()] {
                RopeNode::Leaf(_, _, attributes)    => *attributes = Arc::new(new_attributes),
                _                                   => debug_assert!(false, "Failed to find a leaf node to set attributes on")
            }

            // Replace contents
            // TODO: same optimisation as before
            let range_start = range.start;
            self.replace_leaf(range, range_start, empty_node_idx, new_cells.into_iter());
        }
    }
}

impl<Cell, Attribute> Default for AttributedRope<Cell, Attribute>
where   
    Cell:       Clone, 
    Attribute:  PartialEq+Clone+Default,
{
    fn default() -> AttributedRope<Cell, Attribute> {
        Self::new()
    }
}

#[cfg(feature = "serde")]
impl<Cell, Attribute> AttributedRope<Cell, Attribute>
where
    Cell:       Clone,
    Attribute:  PartialEq+Clone+Default,
{
    ///
    /// Collects the attribute runs that make up this rope: the maximal ranges of cells
    /// sharing the same attribute, in order (as reported by `read_attributes`)
    ///
    pub (crate) fn attribute_runs(&self) -> Vec<(&Attribute, Vec<&Cell>)> {
        let mut runs = vec![];
        let mut pos  = 0;

        while pos < self.len() {
            let (attributes, range) = self.read_attributes(pos);
            let cells: Vec<&Cell>   = self.read_cells(range.clone()).collect();

            runs.push((attributes, cells));
            pos = range.end;
        }

        runs
    }

    ///
    /// Builds a rope from a list of attribute runs directly as a balanced tree. Empty runs are
    /// skipped, adjacent runs with matching attributes are combined, and leaves are capped at
    /// `MAX_LEAF_LENGTH`.
    ///
    pub (crate) fn from_attribute_runs(runs: Vec<(Attribute, Vec<Cell>)>) -> AttributedRope<Cell, Attribute> {
        let leaves = runs.into_iter()
            .filter(|(_, cells)| !cells.is_empty())
            .map(|(attributes, cells)| (cells, Arc::new(attributes)))
            .collect::<Vec<_>>();
        let runs       = Self::combine_runs(leaves);
        let run_count  = runs.len();
        let mut runs   = runs.into_iter();

        // A tree with n leaves has n-1 branch nodes. Empty ropes have one empty leaf instead.
        let node_capacity = if run_count == 0 { 1 } else { run_count.saturating_mul(2) - 1 };
        let mut nodes     = Vec::with_capacity(node_capacity);

        let root_node_idx = if run_count == 0 {
            nodes.push(RopeNode::Leaf(None, vec![], Arc::new(Attribute::default())));
            RopeNodeIndex::new(0)
        } else {
            Self::build_balanced_tree(&mut runs, run_count, &mut nodes)
        };

        debug_assert!(runs.next().is_none());

        let rope = AttributedRope {
            nodes,
            root_node_idx,
            free_nodes:     vec![],

            #[cfg(test)]
            auto_rebalance: true
        };

        rope.verify_tree("post from_attribute_runs");
        rope
    }
}

#[cfg(feature = "serde")]
impl<Cell, Attribute> Serialize for AttributedRope<Cell, Attribute>
where
    Cell:       Clone+Serialize,
    Attribute:  PartialEq+Clone+Default+Serialize,
{
    ///
    /// Serializes the rope as a list of attribute runs: `[ [ <attribute>, [ <cells> ] ], ... ]`.
    /// Each run is a maximal range of cells that share the same attribute (as reported by
    /// `read_attributes`), so this preserves the contents and attributes of the rope but
    /// not its internal tree structure.
    ///
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
    S:      Serializer {
        // Tuples serialize as arrays, so each run becomes [ <attribute>, [ <cells> ] ]
        self.attribute_runs().serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de, Cell, Attribute> Deserialize<'de> for AttributedRope<Cell, Attribute>
where
    Cell:       Clone+Deserialize<'de>,
    Attribute:  PartialEq+Clone+Default+Deserialize<'de>,
{
    ///
    /// Deserializes a rope from a list of attribute runs: `[ [ <attribute>, [ <cells> ] ], ... ]`.
    /// The rope is rebuilt directly as a balanced tree. The original internal tree structure is
    /// not preserved: only the contents and attributes of the rope are.
    ///
    fn deserialize<D>(deserializer: D) -> Result<AttributedRope<Cell, Attribute>, D::Error>
    where
    D:      Deserializer<'de> {
        let runs: Vec<(Attribute, Vec<Cell>)> = Vec::deserialize(deserializer)?;

        Ok(Self::from_attribute_runs(runs))
    }
}
