//! Drag-and-drop intake for the photo gallery (incoming OS drops).
//!
//! The gallery is a folder lighttable, not an importer: a dropped folder
//! opens like Open Folder, and dropped image files either open their folder
//! (nothing open yet) or are *copied* — never moved, never overwriting —
//! into the open library root, matching the File Manager drop policy.
//! Everything here is backend-free so the rules stay headlessly testable.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::library::is_supported_image;

/// Dropped paths sorted into what the gallery can use.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DropClassification {
    /// Directories, in drop order.
    pub folders: Vec<PathBuf>,
    /// Supported image files, in drop order.
    pub images: Vec<PathBuf>,
    /// Anything else (unsupported files, missing paths).
    pub unsupported: Vec<PathBuf>,
}

/// What a drop should do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropPlan {
    /// Open (scan) `folder`, then select `select` if any; `extra_folders`
    /// counts directories beyond the first that were ignored.
    Open {
        folder: PathBuf,
        select: Vec<PathBuf>,
        extra_folders: usize,
    },
    /// Copy `images` into `dest` (the open library root), then rescan.
    CopyInto { dest: PathBuf, images: Vec<PathBuf> },
    /// Nothing usable was dropped.
    Nothing,
}

/// Classifies dropped paths with `is_dir` as the directory probe (the real
/// shell passes `Path::is_dir`; tests pass a fake).
pub fn classify_drop(paths: &[PathBuf], is_dir: impl Fn(&Path) -> bool) -> DropClassification {
    let mut out = DropClassification::default();
    for path in paths {
        if is_dir(path) {
            out.folders.push(path.clone());
        } else if is_supported_image(path) {
            out.images.push(path.clone());
        } else {
            out.unsupported.push(path.clone());
        }
    }
    out
}

/// Converts dropped `file://` URLs to paths; other schemes are dropped.
pub fn file_urls_to_paths(urls: &[String]) -> Vec<PathBuf> {
    urls.iter()
        .filter_map(|url| {
            let rest = url.strip_prefix("file://")?;
            // `file:///x` (empty host) or `file://localhost/x`.
            let rest = rest.strip_prefix("localhost").unwrap_or(rest);
            Some(PathBuf::from(percent_decode(rest)))
        })
        .collect()
}

/// Accept both native paths and legacy URI-escaped FilesDropped entries.
/// Prefer an existing native filename, including literal percent escapes.
pub fn files_dropped_to_paths(entries: &[String]) -> Vec<PathBuf> {
    entries
        .iter()
        .filter_map(|entry| {
            let raw = PathBuf::from(entry);
            if raw.exists() {
                return Some(raw);
            }
            if entry.starts_with("file://") {
                return file_urls_to_paths(std::slice::from_ref(entry)).pop();
            }
            if entry.contains("://") {
                return None;
            }
            let decoded = PathBuf::from(percent_decode(entry));
            Some(if decoded.exists() { decoded } else { raw })
        })
        .collect()
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(value) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The deepest directory shared by every path's parent, if any.
pub fn common_parent(images: &[PathBuf]) -> Option<PathBuf> {
    let mut parents = images.iter().filter_map(|p| p.parent());
    let mut common = parents.next()?.to_path_buf();
    for parent in parents {
        while !parent.starts_with(&common) {
            if !common.pop() {
                return None;
            }
        }
    }
    if common.as_os_str().is_empty() {
        None
    } else {
        Some(common)
    }
}

/// Decides what a classified drop does. A folder always wins (Open Folder);
/// images open their folder when no library is open, else copy into
/// `target` (an album root under the drop point) or the open `root`.
pub fn plan_drop(
    drop: &DropClassification,
    root: Option<&Path>,
    target: Option<&Path>,
) -> DropPlan {
    if let Some(folder) = drop.folders.first() {
        return DropPlan::Open {
            folder: folder.clone(),
            select: Vec::new(),
            extra_folders: drop.folders.len() - 1,
        };
    }
    if drop.images.is_empty() {
        return DropPlan::Nothing;
    }
    if let Some(dest) = target.or(root) {
        // Images already inside the destination folder need no copy.
        let images: Vec<PathBuf> = drop
            .images
            .iter()
            .filter(|p| p.parent() != Some(dest))
            .cloned()
            .collect();
        if images.is_empty() {
            return DropPlan::Open {
                folder: dest.to_path_buf(),
                select: drop.images.clone(),
                extra_folders: 0,
            };
        }
        return DropPlan::CopyInto {
            dest: dest.to_path_buf(),
            images,
        };
    }
    let folder = common_parent(&drop.images)
        .or_else(|| drop.images[0].parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    DropPlan::Open {
        folder,
        select: drop.images.clone(),
        extra_folders: 0,
    }
}

/// Result of copying dropped images into a folder.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CopyReport {
    /// Destination paths actually written.
    pub copied: Vec<PathBuf>,
    /// How many of `copied` got a " (n)" suffix to avoid a collision.
    pub renamed: usize,
    /// Sources that failed, with the error text.
    pub failed: Vec<(PathBuf, String)>,
}

/// Copies each image into `dest`, never overwriting: a taken name becomes
/// `stem (2).ext`, `stem (3).ext`, ... The destination is created with
/// `create_new`, so a file appearing concurrently is not clobbered either.
pub fn copy_images_into(dest: &Path, images: &[PathBuf]) -> CopyReport {
    let mut report = CopyReport::default();
    for src in images {
        match copy_one(dest, src) {
            Ok((path, renamed)) => {
                report.renamed += usize::from(renamed);
                report.copied.push(path);
            }
            Err(err) => report.failed.push((src.clone(), err.to_string())),
        }
    }
    report
}

fn copy_one(dest: &Path, src: &Path) -> io::Result<(PathBuf, bool)> {
    let name = src
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    let stem = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = Path::new(name)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut input = fs::File::open(src)?;
    for attempt in 1..10_000u32 {
        let candidate = if attempt == 1 {
            dest.join(name)
        } else {
            dest.join(format!("{stem} ({attempt}){ext}"))
        };
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut output) => {
                if let Err(err) = io::copy(&mut input, &mut output) {
                    #[cfg(not(target_arch = "wasm32"))]
                    drop(output);
                    let _ = fs::remove_file(&candidate);
                    return Err(err);
                }
                return Ok((candidate, attempt > 1));
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no free file name",
    ))
}

/// One-line status for a drop, or `None` when there is nothing to say.
pub fn drop_notice(
    drop: &DropClassification,
    plan: &DropPlan,
    report: Option<&CopyReport>,
) -> Option<String> {
    let mut parts = Vec::new();
    match plan {
        DropPlan::Open { extra_folders, .. } if *extra_folders > 0 => {
            parts.push(format!(
                "Opened the first dropped folder; ignored {extra_folders} more"
            ));
        }
        DropPlan::Open { .. } if !drop.folders.is_empty() && !drop.images.is_empty() => {
            parts.push(format!(
                "Opened the dropped folder; ignored {} file(s)",
                drop.images.len()
            ));
        }
        _ => {}
    }
    if let Some(report) = report {
        let mut text = format!("Copied {} photo(s)", report.copied.len());
        if report.renamed > 0 {
            text.push_str(&format!(
                " ({} renamed to avoid overwriting)",
                report.renamed
            ));
        }
        if !report.failed.is_empty() {
            text.push_str(&format!("; {} failed", report.failed.len()));
        }
        parts.push(text);
    }
    if !drop.unsupported.is_empty() {
        parts.push(format!(
            "Skipped {} unsupported item(s)",
            drop.unsupported.len()
        ));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(". "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls_decode() {
        let paths = file_urls_to_paths(&[
            "file:///tmp/a%20b.jpg".into(),
            "https://x/y.png".into(),
            "file://localhost/c.png".into(),
        ]);
        assert_eq!(
            paths,
            vec![PathBuf::from("/tmp/a b.jpg"), PathBuf::from("/c.png")]
        );
    }

    #[test]
    fn common_parent_walks_up() {
        let p = common_parent(&["/a/b/x.jpg".into(), "/a/c/y.jpg".into()]);
        assert_eq!(p, Some(PathBuf::from("/a")));
    }
}

#[cfg(test)]
mod path_regression {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            static NEXT_ID: AtomicU64 = AtomicU64::new(0);
            let module_tag = module_path!().replace("::", "-");
            let base = std::env::temp_dir();
            let _ = fs::create_dir_all(&base);
            loop {
                let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                let path = base.join(format!(
                    "native-gui-{tag}-{module_tag}-{}-{seq}",
                    std::process::id()
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(err) => panic!("create isolated temp dir {}: {err}", path.display()),
                }
            }
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn legacy_gtk_paths_and_literal_percent_names() {
        let root = TempDir::new("dnd-paths");
        let spaced = root.path().join("a b.jpg");
        fs::write(&spaced, b"test").unwrap();
        let encoded = root.path().join("a%20b.jpg");
        assert_eq!(
            files_dropped_to_paths(&[encoded.display().to_string()]),
            vec![spaced.clone()]
        );
        assert_eq!(
            files_dropped_to_paths(&[format!("file://{}", encoded.display())]),
            vec![spaced]
        );
        fs::write(&encoded, b"literal").unwrap();
        assert_eq!(
            files_dropped_to_paths(&[encoded.display().to_string()]),
            vec![encoded]
        );
    }
}
