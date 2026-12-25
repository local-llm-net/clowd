//! Bounded metadata-only preview. Never follow directory junctions or hydrate placeholders.
use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MAX_FILES: usize = 500;
const MAX_ENTRIES: usize = 10_000;
const MAX_BYTES: u64 = 25 * 1024 * 1024;

#[derive(Clone)]
pub struct Candidate {
    pub path: PathBuf,
    pub bytes: u64,
    modified: SystemTime,
}

#[derive(Default)]
pub struct Scan {
    pub directories: Vec<PathBuf>,
    pub files: Vec<Candidate>,
    pub existing: usize,
    pub skipped: usize,
    pub limited: bool,
}

fn available(meta: &fs::Metadata) -> bool {
    // Hidden, system, reparse point, offline, recall on open or data access.
    meta.file_attributes() & (0x2 | 0x4 | 0x400 | 0x1000 | 0x40000 | 0x400000) == 0
}

fn supported(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "txt" | "text" | "md" | "markdown" | "pdf" | "docx" | "rtf" | "html" | "htm" | "xhtml"
    )
}

pub fn key(path: &Path) -> String {
    let s = path.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .unwrap_or(&s)
        .replace('/', "\\")
        .to_lowercase()
}

pub fn scan(root: &Path, recursive: bool, known: &HashSet<String>) -> Result<Scan, &'static str> {
    if !root.is_absolute() || root.parent().is_none() || root.to_str().is_none() {
        return Err("Choose a specific folder instead of a whole drive.");
    }
    let mut result = Scan::default();
    let mut pending = vec![(root.to_path_buf(), 0)];
    let mut visited = 0;
    while let Some((dir, depth)) = pending.pop() {
        let entries = fs::symlink_metadata(&dir)
            .ok()
            .filter(|m| m.is_dir() && available(m))
            .and_then(|_| fs::read_dir(&dir).ok());
        let Some(entries) = entries else {
            if dir == root {
                return Err("Choose a readable, locally available folder that isn't a link.");
            }
            result.skipped += 1;
            continue;
        };
        result.directories.push(dir.clone());
        for entry in entries {
            visited += 1;
            if visited > MAX_ENTRIES || result.files.len() >= MAX_FILES {
                result.limited = true;
                pending.clear();
                break;
            }
            let Ok(entry) = entry else {
                result.skipped += 1;
                continue;
            };
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') || name.starts_with("~$") || path.to_str().is_none() {
                result.skipped += 1;
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                result.skipped += 1;
                continue;
            };
            if !available(&meta) {
                result.skipped += 1;
            } else if meta.is_dir() {
                if !recursive {
                    continue;
                }
                if matches!(name.as_str(), "node_modules" | "target" | "$recycle.bin") {
                    result.skipped += 1;
                } else if depth >= 10 {
                    result.limited = true;
                } else {
                    pending.push((path, depth + 1));
                }
            } else if !meta.is_file() || !supported(&path) || !(1..=MAX_BYTES).contains(&meta.len())
            {
                result.skipped += 1;
            } else if known.contains(&key(&path)) {
                result.existing += 1;
            } else if let Ok(modified) = meta.modified() {
                result.files.push(Candidate {
                    path,
                    bytes: meta.len(),
                    modified,
                });
            } else {
                result.skipped += 1;
            }
        }
    }
    result.files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}

impl Candidate {
    pub fn destination(
        &self,
        root: &Path,
        dir: &Path,
        stem: &str,
    ) -> Result<PathBuf, &'static str> {
        let reserved = stem
            .split('.')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        if stem.trim() != stem
            || stem.is_empty()
            || stem.starts_with('.')
            || stem.ends_with('.')
            || stem
                .chars()
                .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
            || matches!(
                reserved.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            || ((reserved.starts_with("COM") || reserved.starts_with("LPT"))
                && reserved.chars().count() == 4)
        {
            return Err("Choose a valid Windows file name without a path.");
        }
        let mut parent = root.to_path_buf();
        for part in dir
            .strip_prefix(root)
            .map_err(|_| "Select a folder inside the chosen folder.")?
            .components()
        {
            if !matches!(part, std::path::Component::Normal(_)) {
                return Err("Invalid subfolder.");
            }
            parent.push(part);
            if !fs::symlink_metadata(&parent).is_ok_and(|m| m.is_dir() && available(&m)) {
                return Err("The destination folder changed. Review it again.");
            }
        }
        if !self.unchanged(root) {
            return Err("The file changed. Review it again.");
        }
        let ext = self
            .path
            .extension()
            .and_then(|e| e.to_str())
            .ok_or("Missing extension.")?;
        let target = dir.join(format!("{stem}.{ext}"));
        if target.try_exists().unwrap_or(true) {
            return Err("Choose a different name or folder. Existing files cannot be replaced.");
        }
        Ok(target)
    }

    pub fn unchanged(&self, root: &Path) -> bool {
        let Ok(relative) = self.path.strip_prefix(root) else {
            return false;
        };
        let mut path = root.to_path_buf();
        for part in relative.components() {
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() && available(&m)) {
                return false;
            }
            path.push(part);
        }
        fs::symlink_metadata(&path).is_ok_and(|m| {
            m.is_file()
                && available(&m)
                && m.len() == self.bytes
                && m.modified().ok() == Some(self.modified)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_respects_selection_and_rechecks_files() {
        let root = std::env::temp_dir().join(format!("clowd-folder-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for dir in ["Family", ".git", "node_modules"] {
            fs::create_dir(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("notes.MD"), "hello").unwrap();
        }
        for name in [
            "~$temp.docx",
            "photo.jpg",
            "known.txt",
            "résumé.txt",
            ".private.txt",
        ] {
            fs::write(root.join(name), "hello").unwrap();
        }
        fs::File::create(root.join("big.pdf"))
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        let known = HashSet::from([key(&root.join("KNOWN.TXT"))]);
        let flat = scan(&root, false, &known).unwrap();
        assert_eq!((flat.files.len(), flat.existing), (1, 1));
        let nested = scan(&root, true, &known).unwrap();
        assert_eq!(nested.files.len(), 2);
        assert!(flat.files[0].unchanged(&root));
        let file = &flat.files[0];
        assert_eq!(
            file.destination(&root, &root.join("Family"), "New")
                .unwrap(),
            root.join("Family/New.txt")
        );
        for stem in ["..", "a/b", "a\\b", "NUL", "LPT1", "x:y", "known", ""] {
            assert!(file.destination(&root, &root, stem).is_err());
        }
        assert!(file.destination(&root, &root.join(".."), "New").is_err());
        fs::write(root.join("résumé.txt"), "changed").unwrap();
        assert!(!flat.files[0].unchanged(&root));
        assert!(!flat.files[0].unchanged(&root.join("Family")));
        fs::remove_dir_all(root).unwrap();
    }
}
