use super::branch::*;

use std::mem;
use std::sync::*;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

///
/// Describes a node index
///
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RopeNodeIndex(u32);

impl RopeNodeIndex {
    /// Converts a vector index to a node index, rejecting indexes that cannot
    /// be represented by the u32 node representation.
    ///
    /// Keeping the check here, rather than at each call site, lets the hot
    /// path inline to a single comparison followed by a truncating cast. The
    /// cast is safe because of the preceding check.
    #[inline]
    pub fn new(idx: usize) -> Self {
        assert!(idx <= u32::MAX as usize, "Rope node index exceeds u32::MAX");
        RopeNodeIndex(idx as u32)
    }

    #[inline]
    pub fn idx(self) -> usize {
        self.0 as usize
    }
}

impl From<RopeNodeIndex> for usize {
    #[inline]
    fn from(idx: RopeNodeIndex) -> usize {
        idx.0 as usize
    }
}

///
/// A node in a rope
///
#[derive(Clone, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum RopeNode<Cell, Attribute> {
    /// An empty rope node
    Empty,

    /// A leaf node represents a substring of cells. The node index indicates the parent node
    Leaf(Option<RopeNodeIndex>, Vec<Cell>, Arc<Attribute>),

    /// A rope branch represents a point where a rope is split into two substrings
    Branch(RopeBranch)
}

impl<Cell, Attribute> RopeNode<Cell, Attribute> {
    ///
    /// Takes the value from this node and sets it to empty
    ///
    pub fn take(&mut self) -> RopeNode<Cell, Attribute> {
        let mut result = RopeNode::Empty;
        mem::swap(self, &mut result);
        result
    }

    ///
    /// Retrieves the length of the substring in this node and its decendents
    ///
    pub fn len(&self) -> usize {
        match self {
            RopeNode::Empty             => 0,
            RopeNode::Leaf(_, cells, _) => cells.len(),
            RopeNode::Branch(branch)    => branch.length
        }
    }

    ///
    /// Retrieves the height of this subtree. Leaves and empty nodes have height zero.
    ///
    #[inline]
    pub fn height(&self) -> u8 {
        match self {
            RopeNode::Empty | RopeNode::Leaf(..)   => 0,
            RopeNode::Branch(branch)               => branch.height
        }
    }

    ///
    /// Retrieves the parent for this node
    ///
    pub fn parent(&self) -> Option<RopeNodeIndex> {
        match self {
            RopeNode::Empty                 => None,
            RopeNode::Leaf(parent, _, _)    => *parent,
            RopeNode::Branch(branch)        => branch.parent
        }
    }
}
