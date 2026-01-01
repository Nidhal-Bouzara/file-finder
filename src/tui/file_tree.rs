use std::fs;
use std::path::{Path, PathBuf};
use anyhow::Result;

#[derive(Debug, Clone)]
pub struct FileTreeNode {
    pub path: PathBuf,
    pub name: String,
    pub is_directory: bool,
    pub is_expanded: bool,
    pub depth: usize,
    pub children_indices: Vec<usize>,
    pub parent_index: Option<usize>,
}

pub struct FileTree {
    pub root: PathBuf,
    pub nodes: Vec<FileTreeNode>,
    pub current_selection: usize,
    pub scroll_offset: usize,
    max_depth: u32,
}

impl FileTree {
    pub fn load_from_path(path: &Path, max_depth: u32) -> Result<Self> {
        let mut nodes = Vec::new();
        let root = path.to_path_buf();

        // Create root node
        let root_name = root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        let root_node = FileTreeNode {
            path: root.clone(),
            name: if root_name.is_empty() {
                root.to_string_lossy().to_string()
            } else {
                root_name
            },
            is_directory: true,
            is_expanded: true,
            depth: 0,
            children_indices: Vec::new(),
            parent_index: None,
        };

        nodes.push(root_node);

        // Load children of root
        let mut tree = Self {
            root: root.clone(),
            nodes,
            current_selection: 0,
            scroll_offset: 0,
            max_depth,
        };

        tree.load_children(0)?;

        Ok(tree)
    }

    fn load_children(&mut self, parent_index: usize) -> Result<()> {
        let parent_path = self.nodes[parent_index].path.clone();
        let parent_depth = self.nodes[parent_index].depth;

        // Don't load if we've reached max depth
        if parent_depth >= self.max_depth as usize {
            return Ok(());
        }

        // Don't load if not a directory
        if !self.nodes[parent_index].is_directory {
            return Ok(());
        }

        // Read directory entries
        let entries = match fs::read_dir(&parent_path) {
            Ok(entries) => entries,
            Err(_) => return Ok(()), // Skip directories we can't read
        };

        let mut children: Vec<(String, PathBuf, bool)> = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let is_directory = path.is_dir();

            children.push((name, path, is_directory));
        }

        // Sort: directories first, then alphabetically
        children.sort_by(|a, b| {
            match (a.2, b.2) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
            }
        });

        // Add children to nodes
        let mut child_indices = Vec::new();
        for (name, path, is_directory) in children {
            let child_index = self.nodes.len();
            child_indices.push(child_index);

            let child_node = FileTreeNode {
                path,
                name,
                is_directory,
                is_expanded: false,
                depth: parent_depth + 1,
                children_indices: Vec::new(),
                parent_index: Some(parent_index),
            };

            self.nodes.push(child_node);
        }

        // Update parent's children indices
        self.nodes[parent_index].children_indices = child_indices;

        Ok(())
    }

    pub fn navigate_up(&mut self) {
        if self.current_selection > 0 {
            self.current_selection -= 1;
        }
    }

    pub fn navigate_down(&mut self) {
        let visible_count = self.visible_nodes().count();
        if self.current_selection < visible_count.saturating_sub(1) {
            self.current_selection += 1;
        }
    }

    pub fn navigate_left(&mut self) -> Result<()> {
        let visible: Vec<_> = self.visible_nodes().collect();
        if let Some(&node_index) = visible.get(self.current_selection) {
            let node = &self.nodes[node_index];

            if node.is_directory && node.is_expanded {
                // Collapse current directory
                self.nodes[node_index].is_expanded = false;
            } else if let Some(parent_index) = node.parent_index {
                // Go to parent
                if let Some(pos) = visible.iter().position(|&idx| idx == parent_index) {
                    self.current_selection = pos;
                }
            }
        }
        Ok(())
    }

    pub fn navigate_right(&mut self) -> Result<()> {
        let visible: Vec<_> = self.visible_nodes().collect();
        if let Some(&node_index) = visible.get(self.current_selection) {
            let node = &self.nodes[node_index];

            if node.is_directory {
                if !node.is_expanded {
                    // Load children if not already loaded
                    if self.nodes[node_index].children_indices.is_empty() {
                        self.load_children(node_index)?;
                    }
                    // Expand directory
                    self.nodes[node_index].is_expanded = true;
                } else if !node.children_indices.is_empty() {
                    // Move to first child
                    self.current_selection += 1;
                }
            }
        }
        Ok(())
    }

    pub fn toggle_expand(&mut self) -> Result<()> {
        let visible: Vec<_> = self.visible_nodes().collect();
        if let Some(&node_index) = visible.get(self.current_selection) {
            let node = &self.nodes[node_index];

            if node.is_directory {
                let is_expanded = node.is_expanded;

                if !is_expanded && self.nodes[node_index].children_indices.is_empty() {
                    // Load children if not already loaded
                    self.load_children(node_index)?;
                }

                // Toggle expansion
                self.nodes[node_index].is_expanded = !is_expanded;
            }
        }
        Ok(())
    }

    pub fn visible_nodes(&self) -> impl Iterator<Item = usize> + '_ {
        VisibleNodesIter {
            tree: self,
            stack: vec![0],
            visited: std::collections::HashSet::new(),
        }
    }

    pub fn get_current_node(&self) -> Option<&FileTreeNode> {
        let visible: Vec<_> = self.visible_nodes().collect();
        visible.get(self.current_selection).and_then(|&idx| self.nodes.get(idx))
    }

    pub fn get_current_path(&self) -> Option<PathBuf> {
        self.get_current_node().map(|node| node.path.clone())
    }
}

struct VisibleNodesIter<'a> {
    tree: &'a FileTree,
    stack: Vec<usize>,
    visited: std::collections::HashSet<usize>,
}

impl<'a> Iterator for VisibleNodesIter<'a> {
    type Item = usize;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(index) = self.stack.pop() {
            if self.visited.contains(&index) {
                continue;
            }

            self.visited.insert(index);
            let node = &self.tree.nodes[index];

            // Add children in reverse order so they're popped in correct order
            if node.is_expanded {
                for &child_index in node.children_indices.iter().rev() {
                    if !self.visited.contains(&child_index) {
                        self.stack.push(child_index);
                    }
                }
            }

            return Some(index);
        }

        None
    }
}
