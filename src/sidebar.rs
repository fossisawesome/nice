use std::path::{Path, PathBuf};

pub struct ContextMenuState {
    pub target: PathBuf,
    pub renaming: Option<String>,
}

pub struct FileNode {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub expanded: bool,
    pub children: Option<Vec<FileNode>>,
}

pub type Entry = (PathBuf, String, bool);

pub fn sort_entries(mut entries: Vec<Entry>) -> Vec<Entry> {
    entries.sort_by(|a, b| match (a.2, b.2) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
    });
    entries
}

pub fn build_nodes(entries: Vec<Entry>) -> Vec<FileNode> {
    entries
        .into_iter()
        .map(|(path, name, is_dir)| FileNode {
            path,
            name,
            is_dir,
            expanded: false,
            children: None,
        })
        .collect()
}

pub fn find_node<'a>(node: &'a FileNode, target: &Path) -> Option<&'a FileNode> {
    if node.path == target {
        return Some(node);
    }
    node.children.as_ref()?.iter().find_map(|child| find_node(child, target))
}

pub fn find_node_mut<'a>(node: &'a mut FileNode, target: &std::path::Path) -> Option<&'a mut FileNode> {
    if node.path == target {
        return Some(node);
    }
    if let Some(children) = &mut node.children {
        for child in children {
            if let Some(found) = find_node_mut(child, target) {
                return Some(found);
            }
        }
    }
    None
}

pub struct FlatRow {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub expanded: bool,
    pub depth: usize,
}

pub fn flatten(nodes: &[FileNode], depth: usize, out: &mut Vec<FlatRow>) {
    for node in nodes {
        out.push(FlatRow {
            path: node.path.clone(),
            name: node.name.clone(),
            is_dir: node.is_dir,
            expanded: node.expanded,
            depth,
        });
        if node.is_dir && node.expanded {
            if let Some(children) = &node.children {
                flatten(children, depth + 1, out);
            }
        }
    }
}

fn read_dir_entries(path: &std::path::Path) -> Result<Vec<Entry>, String> {
    let read_dir = std::fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut entries = Vec::new();

    for entry in read_dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().map_err(|e| e.to_string())?.is_dir();
        entries.push((path, name, is_dir));
    }

    Ok(sort_entries(entries))
}

pub async fn open_folder() -> Result<(PathBuf, Vec<Entry>), String> {
    let handle = rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .ok_or_else(|| "No folder selected".to_string())?;

    let path = handle.path().to_path_buf();
    let entries = read_dir_entries(&path)?;

    Ok((path, entries))
}

pub async fn list_dir(path: PathBuf) -> Result<Vec<Entry>, String> {
    read_dir_entries(&path)
}

pub fn list_dir_sync(path: &std::path::Path) -> Result<Vec<Entry>, String> {
    read_dir_entries(path)
}

fn unique_path(parent: &Path, base: &str, ext: &str) -> PathBuf {
    let suffix = if ext.is_empty() { String::new() } else { format!(".{ext}") };
    let mut candidate = parent.join(format!("{base}{suffix}"));
    let mut n = 2;
    while candidate.exists() {
        candidate = parent.join(format!("{base}_{n}{suffix}"));
        n += 1;
    }
    candidate
}

pub async fn create_file(parent: PathBuf) -> Result<(), String> {
    let path = unique_path(&parent, "new_file", "txt");
    std::fs::write(&path, "").map_err(|e| e.to_string())
}

pub async fn create_folder(parent: PathBuf) -> Result<(), String> {
    let path = unique_path(&parent, "new_folder", "");
    std::fs::create_dir(&path).map_err(|e| e.to_string())
}

pub async fn rename_path(old: PathBuf, new_name: String) -> Result<(), String> {
    let parent = old.parent().ok_or_else(|| "Cannot rename root".to_string())?;
    std::fs::rename(&old, parent.join(new_name)).map_err(|e| e.to_string())
}

pub async fn delete_path(path: PathBuf, is_dir: bool) -> Result<(), String> {
    if is_dir {
        std::fs::remove_dir_all(&path)
    } else {
        std::fs::remove_file(&path)
    }
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, is_dir: bool, expanded: bool, children: Option<Vec<FileNode>>) -> FileNode {
        FileNode { path: PathBuf::from(format!("/root/{name}")), name: name.to_string(), is_dir, expanded, children }
    }

    #[test]
    fn collapsed_dir_hides_children() {
        let tree = vec![
            node("a.rs", false, false, None),
            node("sub", true, false, Some(vec![node("b.rs", false, false, None)])),
        ];
        let mut out = Vec::new();
        flatten(&tree, 0, &mut out);
        let names: Vec<_> = out.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["a.rs", "sub"]);
    }

    #[test]
    fn expanded_dir_shows_children_with_depth() {
        let tree = vec![
            node("a.rs", false, false, None),
            node("sub", true, true, Some(vec![node("b.rs", false, false, None)])),
        ];
        let mut out = Vec::new();
        flatten(&tree, 0, &mut out);
        let names: Vec<_> = out.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["a.rs", "sub", "b.rs"]);
        let b = out.iter().find(|n| n.name == "b.rs").unwrap();
        assert_eq!(b.depth, 1);
    }
}
