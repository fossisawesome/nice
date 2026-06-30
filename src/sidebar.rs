//! Real filesystem tree (lazily read on expand) + flatten-for-rows.

use std::fs;
use std::path::{Path, PathBuf};

pub struct FileNode {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub expanded: bool,
    pub loaded: bool,
    pub children: Vec<FileNode>,
}

impl FileNode {
    /// Builds the root of an opened folder, eagerly expanded one level.
    pub fn root(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let children = read_dir_sync(&path).unwrap_or_default();
        Self {
            path,
            name,
            is_dir: true,
            expanded: true,
            loaded: true,
            children,
        }
    }

    /// Toggles expand/collapse for the node at `target`, lazily reading
    /// its children from disk the first time it's expanded.
    pub fn toggle(&mut self, target: &Path) {
        if self.path == target {
            if self.is_dir {
                self.expanded = !self.expanded;
                if self.expanded && !self.loaded {
                    self.children = read_dir_sync(&self.path).unwrap_or_default();
                    self.loaded = true;
                }
            }
            return;
        }
        for child in &mut self.children {
            child.toggle(target);
        }
    }
}

pub fn read_dir_sync(path: &Path) -> std::io::Result<Vec<FileNode>> {
    let mut entries: Vec<_> = fs::read_dir(path)?.filter_map(|e| e.ok()).collect();
    entries.sort_by(|a, b| {
        let a_dir = a.path().is_dir();
        let b_dir = b.path().is_dir();
        b_dir.cmp(&a_dir).then_with(|| a.file_name().cmp(&b.file_name()))
    });

    Ok(entries
        .into_iter()
        .map(|entry| {
            let path = entry.path();
            let is_dir = path.is_dir();
            FileNode {
                name: entry.file_name().to_string_lossy().into_owned(),
                path,
                is_dir,
                expanded: false,
                loaded: false,
                children: Vec::new(),
            }
        })
        .collect())
}

/// A single visible sidebar row, ready to be styled/dispatched by the view.
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    /// Tree-guide characters + expand chevron, e.g. `"│   ├── ▸ "`.
    pub prefix: String,
}

/// Flattens the tree into visible rows (children of collapsed folders are
/// omitted), with ASCII tree-guide prefixes matching the source design.
pub fn flatten(root: &FileNode) -> Vec<Row> {
    let mut out = Vec::new();
    flatten_node(root, 0, "", true, true, &mut out);
    out
}

fn flatten_node(
    node: &FileNode,
    depth: usize,
    prefix_so_far: &str,
    is_last: bool,
    is_root: bool,
    out: &mut Vec<Row>,
) {
    let prefix = if is_root {
        String::new()
    } else {
        let mut s = prefix_so_far.to_string();
        s.push_str(if is_last { "\u{2514}\u{2500}\u{2500} " } else { "\u{251c}\u{2500}\u{2500} " });
        s.push_str(if node.is_dir {
            if node.expanded { "\u{25be} " } else { "\u{25b8} " }
        } else {
            "   "
        });
        s
    };

    out.push(Row {
        path: node.path.clone(),
        name: node.name.clone(),
        is_dir: node.is_dir,
        prefix,
    });

    if node.is_dir && node.expanded {
        let child_prefix = if is_root {
            String::new()
        } else {
            let mut s = prefix_so_far.to_string();
            s.push_str(if is_last { "    " } else { "\u{2502}   " });
            s
        };
        let n = node.children.len();
        for (i, child) in node.children.iter().enumerate() {
            flatten_node(child, depth + 1, &child_prefix, i + 1 == n, false, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nice-sidebar-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        File::create(dir.join("src").join("main.rs")).unwrap();
        File::create(dir.join("Cargo.toml")).unwrap();
        dir
    }

    #[test]
    fn root_loads_children_eagerly() {
        let dir = temp_dir("root");
        let root = FileNode::root(dir.clone());
        assert!(root.expanded);
        assert_eq!(root.children.len(), 2);
        // dirs first
        assert!(root.children[0].is_dir);
        assert_eq!(root.children[0].name, "src");
        assert_eq!(root.children[1].name, "Cargo.toml");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn toggle_expands_and_loads_lazily() {
        let dir = temp_dir("toggle");
        let mut root = FileNode::root(dir.clone());
        let src_path = root.children[0].path.clone();
        assert!(!root.children[0].loaded);

        root.toggle(&src_path);
        assert!(root.children[0].expanded);
        assert!(root.children[0].loaded);
        assert_eq!(root.children[0].children.len(), 1);
        assert_eq!(root.children[0].children[0].name, "main.rs");

        root.toggle(&src_path);
        assert!(!root.children[0].expanded);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn flatten_hides_collapsed_children() {
        let dir = temp_dir("flatten");
        let mut root = FileNode::root(dir.clone());
        let rows = flatten(&root);
        // root + src + Cargo.toml (src collapsed, main.rs hidden)
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].prefix, "");

        let src_path = root.children[0].path.clone();
        root.toggle(&src_path);
        let rows = flatten(&root);
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().any(|r| r.name == "main.rs"));
        fs::remove_dir_all(&dir).ok();
    }
}
