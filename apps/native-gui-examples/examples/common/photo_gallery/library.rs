//! Photo sources, identity, and the cancellable scan (PG-110, B-238).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use native_gui::TaskToken;

/// Entry bound for a single scan (PRD section 7.3); reaching it marks the
/// outcome as truncated instead of walking an unbounded tree.
pub const SCAN_ENTRY_LIMIT: usize = 100_000;

/// Image extensions the gallery scans (lowercase, no leading dot).
pub const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff"];

/// Stable identity of a photo: its path as a string. Sorting by identity is
/// deterministic, and selection never depends on a rendered row index.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhotoId(pub String);

impl PhotoId {
    /// Builds an id from a path (lossy: the string is identity and display).
    pub fn from_path(path: &Path) -> Self {
        Self(path.to_string_lossy().into_owned())
    }

    /// The path behind the id.
    pub fn path(&self) -> PathBuf {
        PathBuf::from(&self.0)
    }

    /// The identity string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One photo in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub id: PhotoId,
    pub size: u64,
    /// Seconds since the Unix epoch, when the platform reports it.
    pub modified: Option<u64>,
}

impl Photo {
    /// Builds a photo from a path plus metadata.
    pub fn from_parts(path: &Path, size: u64, modified: Option<u64>) -> Self {
        Self {
            id: PhotoId::from_path(path),
            size,
            modified,
        }
    }

    /// File name for display and name sorting (lossy).
    pub fn file_name(&self) -> String {
        self.id
            .path()
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.id.0.clone())
    }
}

/// One album in the collections sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    pub name: String,
    pub root: PathBuf,
}

impl Album {
    pub fn new(name: impl Into<String>, root: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            root: root.into(),
        }
    }
}

/// Metadata a `PhotoSource` reports for one path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceMetadata {
    pub size: u64,
    pub modified: Option<u64>,
}

/// Result of one scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanOutcome {
    /// The walk finished; `truncated` means the entry bound was reached.
    Completed { photos: usize, truncated: bool },
    /// The cancel token was observed between entries.
    Cancelled { photos: usize },
}

/// True when the path carries a supported image extension.
pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            let lower = extension.to_ascii_lowercase();
            IMAGE_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.starts_with('.'))
        .unwrap_or(false)
}

fn metadata_of(path: &Path) -> Option<SourceMetadata> {
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs());
    Some(SourceMetadata {
        size: metadata.len(),
        modified,
    })
}

/// Where photos come from. `RealPhotoSource` walks the filesystem;
/// `MockPhotoSource` serves a deterministic in-memory tree for tests.
pub trait PhotoSource {
    /// Walks `root` and reports supported photos. Cancellation is cooperative:
    /// the token is checked between entries, and progress fires once per photo
    /// found (callers throttle their UI updates).
    fn scan(
        &self,
        root: &Path,
        cancel: &TaskToken,
        on_progress: &mut dyn FnMut(usize),
    ) -> ScanOutcome;

    /// Like [`PhotoSource::scan`], but also returns the `Photo`s so a shell
    /// can populate its model; `scan` is the counting-only convenience.
    fn collect(
        &self,
        root: &Path,
        cancel: &TaskToken,
        on_progress: &mut dyn FnMut(usize),
    ) -> (Vec<Photo>, ScanOutcome);

    /// Metadata for one path, when the source knows the path.
    fn metadata(&self, path: &Path) -> Option<SourceMetadata>;
}

/// Filesystem-backed source.
#[derive(Debug, Default, Clone, Copy)]
pub struct RealPhotoSource;

impl PhotoSource for RealPhotoSource {
    fn scan(
        &self,
        root: &Path,
        cancel: &TaskToken,
        on_progress: &mut dyn FnMut(usize),
    ) -> ScanOutcome {
        let (_, outcome) = self.collect(root, cancel, on_progress);
        outcome
    }

    fn collect(
        &self,
        root: &Path,
        cancel: &TaskToken,
        on_progress: &mut dyn FnMut(usize),
    ) -> (Vec<Photo>, ScanOutcome) {
        let mut photos = Vec::new();
        let mut visited = 0usize;
        let mut truncated = false;
        let mut stack = vec![root.to_path_buf()];

        while let Some(directory) = stack.pop() {
            if cancel.is_cancelled() {
                let found = photos.len();
                return (photos, ScanOutcome::Cancelled { photos: found });
            }
            let Ok(entries) = fs::read_dir(&directory) else {
                continue;
            };
            let mut paths: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .collect();
            paths.sort();

            for path in paths {
                visited += 1;
                if visited > SCAN_ENTRY_LIMIT {
                    truncated = true;
                    break;
                }
                if cancel.is_cancelled() {
                    let found = photos.len();
                    return (photos, ScanOutcome::Cancelled { photos: found });
                }
                if path.is_dir() {
                    if !is_hidden(&path) {
                        stack.push(path);
                    }
                } else if is_supported_image(&path) && !is_hidden(&path) {
                    let metadata = metadata_of(&path);
                    photos.push(Photo::from_parts(
                        &path,
                        metadata.map(|meta| meta.size).unwrap_or(0),
                        metadata.and_then(|meta| meta.modified),
                    ));
                    on_progress(photos.len());
                }
            }
            if truncated {
                break;
            }
        }

        let outcome = ScanOutcome::Completed {
            photos: photos.len(),
            truncated,
        };
        (photos, outcome)
    }

    fn metadata(&self, path: &Path) -> Option<SourceMetadata> {
        metadata_of(path)
    }
}

/// Deterministic in-memory source for tests and CI walkthroughs.
#[derive(Debug, Default, Clone)]
pub struct MockPhotoSource {
    entries: BTreeMap<PathBuf, SourceMetadata>,
}

impl MockPhotoSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a path (directories and unsupported files are kept so the
    /// filter rules are exercised, but only supported files are returned).
    pub fn insert(&mut self, path: impl Into<PathBuf>, metadata: SourceMetadata) {
        self.entries.insert(path.into(), metadata);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl PhotoSource for MockPhotoSource {
    fn scan(
        &self,
        root: &Path,
        cancel: &TaskToken,
        on_progress: &mut dyn FnMut(usize),
    ) -> ScanOutcome {
        let (_, outcome) = self.collect(root, cancel, on_progress);
        outcome
    }

    fn collect(
        &self,
        root: &Path,
        cancel: &TaskToken,
        on_progress: &mut dyn FnMut(usize),
    ) -> (Vec<Photo>, ScanOutcome) {
        let mut photos = Vec::new();
        for (visited, (path, metadata)) in self.entries.iter().enumerate() {
            if visited >= SCAN_ENTRY_LIMIT {
                let found = photos.len();
                return (
                    photos,
                    ScanOutcome::Completed {
                        photos: found,
                        truncated: true,
                    },
                );
            }
            if cancel.is_cancelled() {
                let found = photos.len();
                return (photos, ScanOutcome::Cancelled { photos: found });
            }
            if path.starts_with(root) && is_supported_image(path) && !is_hidden(path) {
                photos.push(Photo::from_parts(path, metadata.size, metadata.modified));
                on_progress(photos.len());
            }
        }
        let outcome = ScanOutcome::Completed {
            photos: photos.len(),
            truncated: false,
        };
        (photos, outcome)
    }

    fn metadata(&self, path: &Path) -> Option<SourceMetadata> {
        self.entries.get(path).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::{TaskToken, Ui, UiProxy};

    fn token() -> (UiProxy, TaskToken) {
        let mut ui = Ui::new(MockBackend::default());
        let proxy = ui.task_proxy();
        let task = proxy.start_task();
        (proxy, task)
    }

    fn fixture_source() -> MockPhotoSource {
        let mut source = MockPhotoSource::new();
        source.insert(
            "/photos/a.jpg",
            SourceMetadata {
                size: 10,
                modified: Some(1),
            },
        );
        source.insert(
            "/photos/b.PNG",
            SourceMetadata {
                size: 20,
                modified: Some(2),
            },
        );
        source.insert(
            "/photos/notes.txt",
            SourceMetadata {
                size: 1,
                modified: None,
            },
        );
        source.insert(
            "/photos/.hidden.png",
            SourceMetadata {
                size: 5,
                modified: None,
            },
        );
        source.insert(
            "/elsewhere/c.gif",
            SourceMetadata {
                size: 30,
                modified: Some(3),
            },
        );
        source
    }

    #[test]
    fn photo_id_round_trips_paths() {
        let path = Path::new("/tmp/gallery/photo one.jpg");
        let id = PhotoId::from_path(path);
        assert_eq!(id.path(), path);
        assert_eq!(id.as_str(), "/tmp/gallery/photo one.jpg");
    }

    #[test]
    fn supported_extensions_are_case_insensitive() {
        assert!(is_supported_image(Path::new("a.jpg")));
        assert!(is_supported_image(Path::new("a.JPEG")));
        assert!(is_supported_image(Path::new("a.TIFF")));
        assert!(!is_supported_image(Path::new("a.txt")));
        assert!(!is_supported_image(Path::new("no-extension")));
    }

    #[test]
    fn mock_scan_filters_supported_hidden_and_unrelated_paths() {
        let (_proxy, cancel) = token();
        let mut progress = Vec::new();
        let outcome = fixture_source().scan(Path::new("/photos"), &cancel, &mut |count| {
            progress.push(count)
        });
        assert_eq!(
            outcome,
            ScanOutcome::Completed {
                photos: 2,
                truncated: false
            }
        );
        assert_eq!(progress, vec![1, 2], "progress fires once per photo");
    }

    #[test]
    fn scan_observes_a_pending_cancel_token() {
        let (_proxy, cancel) = token();
        cancel.cancel();
        let outcome = fixture_source().scan(Path::new("/photos"), &cancel, &mut |_| {});
        assert_eq!(outcome, ScanOutcome::Cancelled { photos: 0 });
    }

    #[test]
    fn scan_can_cancel_between_entries_from_the_progress_callback() {
        let (_proxy, cancel) = token();
        let handle = cancel.clone();
        let mut seen = 0usize;
        let outcome = fixture_source().scan(Path::new("/photos"), &cancel, &mut |count| {
            seen = count;
            if count == 1 {
                handle.cancel();
            }
        });
        assert_eq!(seen, 1, "the first photo was reported");
        assert_eq!(
            outcome,
            ScanOutcome::Cancelled { photos: 1 },
            "the token stops the walk before the second photo"
        );
    }

    #[test]
    fn mock_collect_returns_the_matching_photos_with_metadata() {
        let (_proxy, cancel) = token();
        let (photos, outcome) =
            fixture_source().collect(Path::new("/photos"), &cancel, &mut |_| {});
        assert_eq!(
            outcome,
            ScanOutcome::Completed {
                photos: 2,
                truncated: false
            }
        );
        let names: Vec<String> = photos.iter().map(Photo::file_name).collect();
        assert_eq!(names, vec!["a.jpg", "b.PNG"]);
        assert_eq!(photos[1].size, 20, "metadata rides along with the photo");
    }

    #[test]
    fn collect_returns_the_photos_found_before_cancellation() {
        let (_proxy, cancel) = token();
        let handle = cancel.clone();
        let (photos, outcome) =
            fixture_source().collect(Path::new("/photos"), &cancel, &mut |count| {
                if count == 1 {
                    handle.cancel();
                }
            });
        assert_eq!(outcome, ScanOutcome::Cancelled { photos: 1 });
        assert_eq!(photos.len(), 1, "the partial result is returned too");
        assert_eq!(photos[0].file_name(), "a.jpg");
    }

    #[test]
    fn mock_metadata_reads_registered_entries() {
        let source = fixture_source();
        let metadata = source.metadata(Path::new("/photos/a.jpg")).expect("known");
        assert_eq!(metadata.size, 10);
        assert_eq!(metadata.modified, Some(1));
        assert!(source.metadata(Path::new("/photos/missing.jpg")).is_none());
    }

    #[test]
    fn real_scan_walks_a_temp_tree_deterministically() {
        use std::io;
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

        let root = TempDir::new("gallery-scan");
        let nested = root.path().join("nested");
        fs::create_dir_all(&nested).expect("fixture dirs");
        fs::write(root.path().join("b.png"), b"bb").expect("fixture");
        fs::write(root.path().join("a.jpg"), b"a").expect("fixture");
        fs::write(nested.join("c.JPG"), b"ccc").expect("fixture");
        fs::write(nested.join("readme.txt"), b"x").expect("fixture");

        let (_proxy, cancel) = token();
        let (photos, outcome) = RealPhotoSource.collect(root.path(), &cancel, &mut |_| {});
        assert_eq!(
            outcome,
            ScanOutcome::Completed {
                photos: 3,
                truncated: false
            }
        );
        let names: Vec<String> = photos.iter().map(Photo::file_name).collect();
        assert_eq!(names, vec!["a.jpg", "b.png", "c.JPG"], "sorted walk order");

        let metadata = RealPhotoSource
            .metadata(&root.path().join("a.jpg"))
            .expect("metadata");
        assert_eq!(metadata.size, 1);
        assert!(metadata.modified.is_some());
    }
}
