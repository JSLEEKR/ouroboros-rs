//! Acceptance criteria tree — hierarchical decomposition structure.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A node in the acceptance criteria tree.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcNode {
    /// Unique identifier.
    pub id: String,
    /// Human-readable description.
    pub description: String,
    /// Priority (1 = highest).
    pub priority: u32,
    /// Depth in the tree (0 = root).
    pub depth: u32,
    /// Parent node ID (None for root nodes).
    pub parent_id: Option<String>,
    /// Child node IDs.
    pub children: Vec<String>,
    /// Whether this node is atomic (leaf — can be executed directly).
    pub is_atomic: bool,
    /// Execution status.
    pub status: AcStatus,
    /// Dependencies (IDs of nodes that must complete before this one).
    pub dependencies: Vec<String>,
}

/// Status of an acceptance criterion node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AcStatus {
    Pending,
    InProgress,
    Passed,
    Failed,
    Skipped,
}

impl AcNode {
    /// Create a new root-level AC node.
    pub fn root(id: impl Into<String>, description: impl Into<String>, priority: u32) -> Self {
        Self {
            id: id.into(),
            description: description.into(),
            priority,
            depth: 0,
            parent_id: None,
            children: Vec::new(),
            is_atomic: true,
            status: AcStatus::Pending,
            dependencies: Vec::new(),
        }
    }

    /// Create a child AC node.
    pub fn child(
        id: impl Into<String>,
        description: impl Into<String>,
        priority: u32,
        parent_id: impl Into<String>,
        depth: u32,
    ) -> Self {
        Self {
            id: id.into(),
            description: description.into(),
            priority,
            depth,
            parent_id: Some(parent_id.into()),
            children: Vec::new(),
            is_atomic: true,
            status: AcStatus::Pending,
            dependencies: Vec::new(),
        }
    }

    /// Add a dependency.
    pub fn add_dependency(&mut self, dep_id: impl Into<String>) {
        self.dependencies.push(dep_id.into());
    }
}

/// The acceptance criteria tree.
pub struct AcTree {
    nodes: HashMap<String, AcNode>,
    root_ids: Vec<String>,
}

impl AcTree {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            root_ids: Vec::new(),
        }
    }

    /// Add a root node.
    pub fn add_root(&mut self, node: AcNode) {
        let id = node.id.clone();
        self.root_ids.push(id.clone());
        self.nodes.insert(id, node);
    }

    /// Add a child node to a parent. Returns error if parent not found or max depth exceeded.
    pub fn add_child(&mut self, mut node: AcNode, max_depth: u32) -> Result<(), String> {
        let parent_id = node
            .parent_id
            .as_ref()
            .ok_or_else(|| "Child node must have a parent_id".to_string())?
            .clone();

        if node.depth > max_depth {
            return Err(format!(
                "Max decomposition depth {} exceeded (node depth: {})",
                max_depth, node.depth
            ));
        }

        let parent = self
            .nodes
            .get_mut(&parent_id)
            .ok_or_else(|| format!("Parent node '{}' not found", parent_id))?;

        parent.children.push(node.id.clone());
        parent.is_atomic = false;

        let id = node.id.clone();
        // Validate child count
        if parent.children.len() > 5 {
            parent.children.pop();
            return Err("Maximum 5 children per node".into());
        }
        node.is_atomic = true;
        self.nodes.insert(id, node);
        Ok(())
    }

    /// Get a node by ID.
    pub fn get(&self, id: &str) -> Option<&AcNode> {
        self.nodes.get(id)
    }

    /// Get a mutable node by ID.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut AcNode> {
        self.nodes.get_mut(id)
    }

    /// Get root node IDs.
    pub fn root_ids(&self) -> &[String] {
        &self.root_ids
    }

    /// Get all leaf (atomic) nodes.
    pub fn leaves(&self) -> Vec<&AcNode> {
        self.nodes.values().filter(|n| n.is_atomic).collect()
    }

    /// Get all nodes at a given depth.
    pub fn nodes_at_depth(&self, depth: u32) -> Vec<&AcNode> {
        self.nodes.values().filter(|n| n.depth == depth).collect()
    }

    /// Total node count.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Check if tree is empty.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Get maximum depth in the tree.
    pub fn max_depth(&self) -> u32 {
        self.nodes.values().map(|n| n.depth).max().unwrap_or(0)
    }

    /// Update the status of a node.
    pub fn set_status(&mut self, id: &str, status: AcStatus) -> Result<(), String> {
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| format!("Node '{}' not found", id))?;
        node.status = status;
        Ok(())
    }

    /// Count nodes by status.
    pub fn count_by_status(&self, status: &AcStatus) -> usize {
        self.nodes.values().filter(|n| &n.status == status).count()
    }

    /// Get children of a node.
    pub fn children_of(&self, id: &str) -> Vec<&AcNode> {
        if let Some(node) = self.nodes.get(id) {
            node.children
                .iter()
                .filter_map(|cid| self.nodes.get(cid))
                .collect()
        } else {
            Vec::new()
        }
    }
}

impl Default for AcTree {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tree_creation() {
        let tree = AcTree::new();
        assert!(tree.is_empty());
        assert_eq!(tree.len(), 0);
    }

    #[test]
    fn test_add_root() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "First criterion", 1));
        assert_eq!(tree.len(), 1);
        assert_eq!(tree.root_ids().len(), 1);
    }

    #[test]
    fn test_add_child() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Parent", 1));
        let child = AcNode::child("AC-1.1", "Child 1", 1, "AC-1", 1);
        tree.add_child(child, 5).unwrap();

        assert_eq!(tree.len(), 2);
        let parent = tree.get("AC-1").unwrap();
        assert!(!parent.is_atomic);
        assert_eq!(parent.children.len(), 1);
    }

    #[test]
    fn test_max_depth_exceeded() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Root", 1));

        let deep_child = AcNode::child("AC-deep", "Too deep", 1, "AC-1", 6);
        let result = tree.add_child(deep_child, 5);
        assert!(result.is_err());
    }

    #[test]
    fn test_max_children() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Root", 1));

        for i in 1..=5 {
            let child = AcNode::child(format!("AC-1.{i}"), format!("Child {i}"), 1, "AC-1", 1);
            tree.add_child(child, 5).unwrap();
        }

        // 6th child should fail
        let child6 = AcNode::child("AC-1.6", "Child 6", 1, "AC-1", 1);
        assert!(tree.add_child(child6, 5).is_err());
    }

    #[test]
    fn test_leaves() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Parent", 1));
        tree.add_root(AcNode::root("AC-2", "Leaf root", 2));
        tree.add_child(AcNode::child("AC-1.1", "Child", 1, "AC-1", 1), 5)
            .unwrap();

        let leaves = tree.leaves();
        assert_eq!(leaves.len(), 2); // AC-2 and AC-1.1
    }

    #[test]
    fn test_status_tracking() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Test", 1));

        assert_eq!(tree.count_by_status(&AcStatus::Pending), 1);

        tree.set_status("AC-1", AcStatus::Passed).unwrap();
        assert_eq!(tree.count_by_status(&AcStatus::Passed), 1);
        assert_eq!(tree.count_by_status(&AcStatus::Pending), 0);
    }

    #[test]
    fn test_set_status_unknown_node() {
        let mut tree = AcTree::new();
        assert!(tree.set_status("unknown", AcStatus::Passed).is_err());
    }

    #[test]
    fn test_children_of() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Parent", 1));
        tree.add_child(AcNode::child("AC-1.1", "C1", 1, "AC-1", 1), 5).unwrap();
        tree.add_child(AcNode::child("AC-1.2", "C2", 2, "AC-1", 1), 5).unwrap();

        let children = tree.children_of("AC-1");
        assert_eq!(children.len(), 2);
    }

    #[test]
    fn test_nodes_at_depth() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Root", 1));
        tree.add_child(AcNode::child("AC-1.1", "D1", 1, "AC-1", 1), 5).unwrap();

        assert_eq!(tree.nodes_at_depth(0).len(), 1);
        assert_eq!(tree.nodes_at_depth(1).len(), 1);
        assert_eq!(tree.nodes_at_depth(2).len(), 0);
    }

    #[test]
    fn test_max_depth() {
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Root", 1));
        assert_eq!(tree.max_depth(), 0);

        tree.add_child(AcNode::child("AC-1.1", "D1", 1, "AC-1", 1), 5).unwrap();
        assert_eq!(tree.max_depth(), 1);
    }

    #[test]
    fn test_dependency() {
        let mut node = AcNode::root("AC-1", "Test", 1);
        node.add_dependency("AC-0");
        assert_eq!(node.dependencies, vec!["AC-0"]);
    }
}
