use std::{
    collections::{BTreeSet, VecDeque},
    path::{Path, PathBuf},
};

/// A Markdown note. Node IDs are indices in the owning graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub path: PathBuf,
    pub title: String,
    pub tags: Vec<String>,
}

/// Undirected graph with sorted, unique edges and stable node order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    nodes: Vec<Node>,
    edges: Vec<(usize, usize)>,
    adjacency: Vec<Vec<usize>>,
    components: Vec<Vec<usize>>,
}

impl Graph {
    /// Invalid edges and self-links are ignored; repeated links collapse.
    pub(crate) fn new(nodes: Vec<Node>, edges: impl IntoIterator<Item = (usize, usize)>) -> Self {
        let n = nodes.len();
        let edges: Vec<_> = edges
            .into_iter()
            .filter(|&(a, b)| a < n && b < n && a != b)
            .map(|(a, b)| (a.min(b), a.max(b)))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut adjacency = vec![Vec::new(); n];
        for &(a, b) in &edges {
            adjacency[a].push(b);
            adjacency[b].push(a);
        }
        let mut visited = vec![false; n];
        let mut components = Vec::new();
        for start in 0..n {
            if visited[start] {
                continue;
            }
            let mut queue = VecDeque::from([start]);
            visited[start] = true;
            let mut component = Vec::new();
            while let Some(id) = queue.pop_front() {
                component.push(id);
                for &neighbor in &adjacency[id] {
                    if !visited[neighbor] {
                        visited[neighbor] = true;
                        queue.push_back(neighbor);
                    }
                }
            }
            component.sort_unstable();
            components.push(component);
        }
        Self {
            nodes,
            edges,
            adjacency,
            components,
        }
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn edges(&self) -> &[(usize, usize)] {
        &self.edges
    }

    /// Includes singleton components (isolates).
    pub fn components(&self) -> &[Vec<usize>] {
        &self.components
    }

    pub fn neighbors(&self, id: usize) -> &[usize] {
        self.adjacency.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn degree(&self, id: usize) -> usize {
        self.neighbors(id).len()
    }

    pub fn isolate_count(&self) -> usize {
        self.adjacency.iter().filter(|n| n.is_empty()).count()
    }

    pub fn node_id(&self, path: &Path) -> Option<usize> {
        self.nodes.iter().position(|node| node.path == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Graph {
        Graph::new(
            (0..7)
                .map(|i| Node {
                    path: PathBuf::from(format!("{i}.md")),
                    title: format!("Note {i}"),
                    tags: Vec::new(),
                })
                .collect(),
            [(0, 1), (1, 0), (1, 2), (2, 3), (4, 5), (3, 3), (1, 99)],
        )
    }

    #[test]
    fn deduplicates_edges_and_detects_components() {
        let g = fixture();
        assert_eq!(g.edges(), &[(0, 1), (1, 2), (2, 3), (4, 5)]);
        assert_eq!(g.components(), &[vec![0, 1, 2, 3], vec![4, 5], vec![6]]);
        assert_eq!(g.degree(1), 2);
        assert_eq!(g.isolate_count(), 1);
    }
}
