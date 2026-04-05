//! AC decomposition — breaks non-atomic criteria into 2-5 children.

use crate::execution::ac_tree::{AcNode, AcTree};
use crate::llm::{CompletionConfig, LlmAdapter, ProviderError};
use crate::seed::AcceptanceCriterion;

/// Decomposes acceptance criteria into sub-tasks.
pub struct AcDecomposer {
    max_depth: u32,
    min_children: usize,
    max_children: usize,
}

impl AcDecomposer {
    pub fn new(max_depth: u32) -> Self {
        Self {
            max_depth,
            min_children: 2,
            max_children: 5,
        }
    }

    /// Check if a criterion is atomic (can be executed directly without decomposition).
    pub fn is_atomic(description: &str) -> bool {
        let word_count = description.split_whitespace().count();
        let has_conjunction = description.contains(" and ")
            || description.contains(" or ")
            || description.contains(", ");
        let has_multiple_verbs = description
            .split_whitespace()
            .filter(|w| {
                w.ends_with("ed")
                    || w.ends_with("ing")
                    || w.ends_with("es")
                    || w.ends_with("ly")
            })
            .count()
            > 2;

        // Short descriptions without conjunctions are likely atomic
        word_count < 15 && !has_conjunction && !has_multiple_verbs
    }

    /// Build an AC tree from a list of acceptance criteria.
    pub fn build_tree(&self, criteria: &[AcceptanceCriterion]) -> AcTree {
        let mut tree = AcTree::new();
        for ac in criteria {
            tree.add_root(AcNode::root(&ac.id, &ac.description, ac.priority));
        }
        tree
    }

    /// Decompose a non-atomic AC using LLM.
    pub async fn decompose(
        &self,
        tree: &mut AcTree,
        node_id: &str,
        llm: &dyn LlmAdapter,
    ) -> Result<Vec<String>, DecomposeError> {
        let node = tree
            .get(node_id)
            .ok_or_else(|| DecomposeError::NodeNotFound(node_id.to_string()))?;

        if node.depth >= self.max_depth {
            return Err(DecomposeError::MaxDepthReached(self.max_depth));
        }

        let description = node.description.clone();
        let depth = node.depth;
        let priority = node.priority;

        let prompt = format!(
            "Break this acceptance criterion into {}-{} smaller, atomic sub-criteria:\n\n\
            \"{}\"\n\n\
            Each sub-criterion should be independently testable.\n\
            Respond with JSON array: [\"sub-criterion 1\", \"sub-criterion 2\", ...]",
            self.min_children, self.max_children, description
        );

        let response = llm
            .complete(CompletionConfig::with_system(
                "You are a requirements decomposition expert. Break complex criteria into atomic, testable pieces.",
                &prompt,
            ))
            .await
            .map_err(DecomposeError::LlmError)?;

        let children = self.parse_children(&response)?;
        let child_count = children.len();

        if child_count < self.min_children || child_count > self.max_children {
            return Err(DecomposeError::InvalidChildCount(child_count));
        }

        let mut child_ids = Vec::new();
        for (i, desc) in children.iter().enumerate() {
            let child_id = format!("{}.{}", node_id, i + 1);
            let child = AcNode::child(&child_id, desc, priority, node_id, depth + 1);
            tree.add_child(child, self.max_depth)
                .map_err(|e| DecomposeError::TreeError(e))?;
            child_ids.push(child_id);
        }

        Ok(child_ids)
    }

    fn parse_children(&self, response: &str) -> Result<Vec<String>, DecomposeError> {
        // Try to find JSON array in response
        let json_str = if let Some(start) = response.find('[') {
            if let Some(end) = response.rfind(']') {
                &response[start..=end]
            } else {
                return Err(DecomposeError::ParseError("No closing bracket".into()));
            }
        } else {
            return Err(DecomposeError::ParseError("No JSON array found".into()));
        };

        let parsed: Vec<String> = serde_json::from_str(json_str)
            .map_err(|e| DecomposeError::ParseError(e.to_string()))?;

        Ok(parsed)
    }
}

/// Errors during AC decomposition.
#[derive(Debug)]
pub enum DecomposeError {
    NodeNotFound(String),
    MaxDepthReached(u32),
    LlmError(ProviderError),
    ParseError(String),
    InvalidChildCount(usize),
    TreeError(String),
}

impl std::fmt::Display for DecomposeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NodeNotFound(id) => write!(f, "Node '{}' not found", id),
            Self::MaxDepthReached(d) => write!(f, "Max decomposition depth {} reached", d),
            Self::LlmError(e) => write!(f, "LLM error: {}", e),
            Self::ParseError(msg) => write!(f, "Parse error: {}", msg),
            Self::InvalidChildCount(n) => write!(f, "Invalid child count: {}", n),
            Self::TreeError(msg) => write!(f, "Tree error: {}", msg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::MockLlmAdapter;

    #[test]
    fn test_is_atomic_short() {
        assert!(AcDecomposer::is_atomic("Parses CLI arguments"));
        assert!(AcDecomposer::is_atomic("Returns exit code 0"));
    }

    #[test]
    fn test_is_not_atomic_conjunction() {
        assert!(!AcDecomposer::is_atomic(
            "Parses arguments and validates config and writes output"
        ));
    }

    #[test]
    fn test_is_not_atomic_long() {
        let long = "The system should parse all input files, validate their schema against the configured rules, transform the data into the output format, and write results to the specified directory";
        assert!(!AcDecomposer::is_atomic(long));
    }

    #[test]
    fn test_build_tree() {
        let decomposer = AcDecomposer::new(5);
        let criteria = vec![
            AcceptanceCriterion::new("AC-1", "Parse input", 1),
            AcceptanceCriterion::new("AC-2", "Generate output", 2),
        ];
        let tree = decomposer.build_tree(&criteria);
        assert_eq!(tree.len(), 2);
        assert_eq!(tree.root_ids().len(), 2);
    }

    #[tokio::test]
    async fn test_decompose_success() {
        let mock = MockLlmAdapter::with_default(
            r#"["Parse CSV files", "Parse JSON files", "Validate parsed data"]"#,
        );
        let decomposer = AcDecomposer::new(5);
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Parse and validate all input formats", 1));

        let children = decomposer.decompose(&mut tree, "AC-1", &mock).await.unwrap();
        assert_eq!(children.len(), 3);
        assert_eq!(tree.len(), 4); // 1 root + 3 children
    }

    #[tokio::test]
    async fn test_decompose_max_depth() {
        let mock = MockLlmAdapter::with_default("[]");
        let decomposer = AcDecomposer::new(1);
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Root", 1));
        let child = AcNode::child("AC-1.1", "Child at depth 1", 1, "AC-1", 1);
        tree.add_child(child, 5).unwrap();

        let result = decomposer.decompose(&mut tree, "AC-1.1", &mock).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_decompose_node_not_found() {
        let mock = MockLlmAdapter::with_default("[]");
        let decomposer = AcDecomposer::new(5);
        let mut tree = AcTree::new();

        let result = decomposer.decompose(&mut tree, "nonexistent", &mock).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_decompose_too_many_children() {
        let mock = MockLlmAdapter::with_default(
            r#"["a", "b", "c", "d", "e", "f"]"#,
        );
        let decomposer = AcDecomposer::new(5);
        let mut tree = AcTree::new();
        tree.add_root(AcNode::root("AC-1", "Complex", 1));

        let result = decomposer.decompose(&mut tree, "AC-1", &mock).await;
        assert!(result.is_err()); // 6 children > max 5
    }

    #[test]
    fn test_parse_children_valid() {
        let decomposer = AcDecomposer::new(5);
        let result = decomposer.parse_children(r#"["a", "b", "c"]"#).unwrap();
        assert_eq!(result, vec!["a", "b", "c"]);
    }

    #[test]
    fn test_parse_children_wrapped() {
        let decomposer = AcDecomposer::new(5);
        let result = decomposer
            .parse_children("Here are the sub-criteria: [\"x\", \"y\"]")
            .unwrap();
        assert_eq!(result, vec!["x", "y"]);
    }

    #[test]
    fn test_parse_children_no_array() {
        let decomposer = AcDecomposer::new(5);
        let result = decomposer.parse_children("no array here");
        assert!(result.is_err());
    }
}
