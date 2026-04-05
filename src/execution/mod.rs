//! Execution module — Double Diamond, AC decomposition, and topological sort.

pub mod ac_tree;
pub mod decomposition;
pub mod double_diamond;
pub mod topo_sort;

pub use ac_tree::{AcNode, AcTree};
pub use decomposition::AcDecomposer;
pub use double_diamond::{DiamondPhase, DoubleDiamond, PhaseResult};
pub use topo_sort::{TopoSort, ExecutionLevel};
