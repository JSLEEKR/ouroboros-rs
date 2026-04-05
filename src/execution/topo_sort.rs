//! Topological sort using Kahn's algorithm — determines parallel execution levels.

use std::collections::{HashMap, HashSet, VecDeque};

/// A group of nodes that can be executed in parallel.
#[derive(Debug, Clone)]
pub struct ExecutionLevel {
    /// Level number (0 = first to execute).
    pub level: usize,
    /// Node IDs in this level (can run in parallel).
    pub node_ids: Vec<String>,
}

/// Topological sort for AC dependency graphs.
pub struct TopoSort;

impl TopoSort {
    /// Compute execution levels using Kahn's algorithm.
    ///
    /// Returns levels where each level's nodes can be executed in parallel,
    /// and levels must be executed in order.
    ///
    /// Returns Err if the graph contains a cycle.
    pub fn compute_levels(
        nodes: &[String],
        dependencies: &HashMap<String, Vec<String>>,
    ) -> Result<Vec<ExecutionLevel>, String> {
        if nodes.is_empty() {
            return Ok(Vec::new());
        }

        // Build adjacency and in-degree maps
        let node_set: HashSet<&String> = nodes.iter().collect();
        let mut in_degree: HashMap<String, usize> = HashMap::new();
        let mut adjacency: HashMap<String, Vec<String>> = HashMap::new();

        for node in nodes {
            in_degree.insert(node.clone(), 0);
            adjacency.insert(node.clone(), Vec::new());
        }

        for (node, deps) in dependencies {
            if !node_set.contains(node) {
                continue;
            }
            for dep in deps {
                if !node_set.contains(dep) {
                    continue;
                }
                // dep -> node (dep must finish before node)
                adjacency.get_mut(dep).unwrap().push(node.clone());
                *in_degree.get_mut(node).unwrap() += 1;
            }
        }

        // Kahn's algorithm with level tracking
        let mut queue: VecDeque<String> = VecDeque::new();
        for (node, &degree) in &in_degree {
            if degree == 0 {
                queue.push_back(node.clone());
            }
        }

        let mut levels = Vec::new();
        let mut processed = 0;

        while !queue.is_empty() {
            let level_nodes: Vec<String> = queue.drain(..).collect();
            processed += level_nodes.len();

            for node in &level_nodes {
                for neighbor in &adjacency[node] {
                    let deg = in_degree.get_mut(neighbor).unwrap();
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(neighbor.clone());
                    }
                }
            }

            levels.push(ExecutionLevel {
                level: levels.len(),
                node_ids: level_nodes,
            });
        }

        if processed != nodes.len() {
            return Err("Cycle detected in dependency graph".into());
        }

        Ok(levels)
    }

    /// Simple sort returning just the order (not grouped by level).
    pub fn sort(
        nodes: &[String],
        dependencies: &HashMap<String, Vec<String>>,
    ) -> Result<Vec<String>, String> {
        let levels = Self::compute_levels(nodes, dependencies)?;
        Ok(levels.into_iter().flat_map(|l| l.node_ids).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_graph() {
        let levels = TopoSort::compute_levels(&[], &HashMap::new()).unwrap();
        assert!(levels.is_empty());
    }

    #[test]
    fn test_single_node() {
        let nodes = vec!["A".into()];
        let deps = HashMap::new();
        let levels = TopoSort::compute_levels(&nodes, &deps).unwrap();
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].node_ids, vec!["A"]);
    }

    #[test]
    fn test_no_dependencies() {
        let nodes = vec!["A".into(), "B".into(), "C".into()];
        let deps = HashMap::new();
        let levels = TopoSort::compute_levels(&nodes, &deps).unwrap();
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].node_ids.len(), 3);
    }

    #[test]
    fn test_linear_chain() {
        let nodes = vec!["A".into(), "B".into(), "C".into()];
        let mut deps = HashMap::new();
        deps.insert("B".into(), vec!["A".into()]); // B depends on A
        deps.insert("C".into(), vec!["B".into()]); // C depends on B

        let levels = TopoSort::compute_levels(&nodes, &deps).unwrap();
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[0].node_ids, vec!["A"]);
        assert_eq!(levels[1].node_ids, vec!["B"]);
        assert_eq!(levels[2].node_ids, vec!["C"]);
    }

    #[test]
    fn test_diamond_dependency() {
        // A -> B, A -> C, B -> D, C -> D
        let nodes = vec!["A".into(), "B".into(), "C".into(), "D".into()];
        let mut deps = HashMap::new();
        deps.insert("B".into(), vec!["A".into()]);
        deps.insert("C".into(), vec!["A".into()]);
        deps.insert("D".into(), vec!["B".into(), "C".into()]);

        let levels = TopoSort::compute_levels(&nodes, &deps).unwrap();
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[0].node_ids, vec!["A"]);
        assert_eq!(levels[1].node_ids.len(), 2); // B and C in parallel
        assert_eq!(levels[2].node_ids, vec!["D"]);
    }

    #[test]
    fn test_cycle_detection() {
        let nodes = vec!["A".into(), "B".into()];
        let mut deps = HashMap::new();
        deps.insert("A".into(), vec!["B".into()]);
        deps.insert("B".into(), vec!["A".into()]);

        let result = TopoSort::compute_levels(&nodes, &deps);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Cycle"));
    }

    #[test]
    fn test_sort_flat() {
        let nodes = vec!["A".into(), "B".into(), "C".into()];
        let mut deps = HashMap::new();
        deps.insert("B".into(), vec!["A".into()]);
        deps.insert("C".into(), vec!["B".into()]);

        let sorted = TopoSort::sort(&nodes, &deps).unwrap();
        assert_eq!(sorted, vec!["A", "B", "C"]);
    }

    #[test]
    fn test_parallel_groups() {
        // A, B independent. C depends on both.
        let nodes = vec!["A".into(), "B".into(), "C".into()];
        let mut deps = HashMap::new();
        deps.insert("C".into(), vec!["A".into(), "B".into()]);

        let levels = TopoSort::compute_levels(&nodes, &deps).unwrap();
        assert_eq!(levels.len(), 2);
        assert_eq!(levels[0].node_ids.len(), 2); // A and B
        assert_eq!(levels[1].node_ids, vec!["C"]);
    }

    #[test]
    fn test_ignores_unknown_dependencies() {
        let nodes = vec!["A".into(), "B".into()];
        let mut deps = HashMap::new();
        deps.insert("B".into(), vec!["X".into()]); // X not in nodes

        let levels = TopoSort::compute_levels(&nodes, &deps).unwrap();
        // B's dep on X is ignored since X isn't in the node set
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].node_ids.len(), 2);
    }

    #[test]
    fn test_complex_graph() {
        // A -> C, B -> C, B -> D, C -> E, D -> E
        let nodes: Vec<String> = vec!["A", "B", "C", "D", "E"]
            .into_iter()
            .map(String::from)
            .collect();
        let mut deps = HashMap::new();
        deps.insert("C".into(), vec!["A".into(), "B".into()]);
        deps.insert("D".into(), vec!["B".into()]);
        deps.insert("E".into(), vec!["C".into(), "D".into()]);

        let levels = TopoSort::compute_levels(&nodes, &deps).unwrap();
        assert_eq!(levels.len(), 3);
        // Level 0: A, B
        assert_eq!(levels[0].node_ids.len(), 2);
        // Level 1: C, D
        assert_eq!(levels[1].node_ids.len(), 2);
        // Level 2: E
        assert_eq!(levels[2].node_ids.len(), 1);
    }
}
