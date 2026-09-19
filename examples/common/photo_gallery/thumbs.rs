//! Thumbnail pipeline: deterministic cache keys, 320x240 cover-crop JPEGs,
//! and a bounded worker pool (PG-111, B-239; PRD sections 7.3-7.4).
//!
//! The cache lives under an injected root (the shell passes
//! `Ui::app_data_dir()`); nothing here touches a `Ui` directly. Workers post
//! progress/finish through a `UiProxy` only as a wake signal — results travel
//! through [`ThumbnailPool::take_results`] so no custom payload is needed.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

use native_gui_rs::{TaskToken, UiProxy};

use super::library::{Photo, PhotoId};

/// Long edge geometry of every cached thumbnail (PRD section 7.4: 2x the
/// 160x120 display tile).
pub const THUMB_WIDTH: u32 = 320;
pub const THUMB_HEIGHT: u32 = 240;

/// JPEG quality of cached thumbnails.
pub const THUMB_QUALITY: u8 = 82;

/// Worker cap (the PRD allows at most two decode workers).
pub const MAX_WORKERS: usize = 2;

/// FNV-1a over `canonical_path | modified_ns | size | geometry`.
///
/// Dependency-free and stable across runs; the key is hex-encoded so it is a
/// safe file name on every platform.
pub fn cache_key(path: &Path, modified_ns: u128, size: u64) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |byte: u8| {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for byte in path.to_string_lossy().as_bytes() {
        feed(*byte);
    }
    for part in [format!(
        "|{modified_ns}|{size}|{THUMB_WIDTH}x{THUMB_HEIGHT}"
    )] {
        for byte in part.as_bytes() {
            feed(*byte);
        }
    }
    format!("{hash:016x}")
}

/// Key for a scanned photo (id path plus the metadata the scan captured).
pub fn photo_cache_key(photo: &Photo) -> String {
    cache_key(
        &photo.id.path(),
        u128::from(photo.modified.unwrap_or(0)) * 1_000_000_000,
        photo.size,
    )
}

/// Outcome of one thumbnail job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbOutcome {
    /// The cache file exists and is non-empty.
    Ready(PathBuf),
    /// The photo could not be decoded; the message is safe to show.
    Failed(String),
    /// A cancel token or a generation bump stopped the job.
    Cancelled,
}

/// One queued job.
#[derive(Debug, Clone)]
struct ThumbnailJob {
    photo: Photo,
    generation: u64,
}

/// Result handed back to the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbResult {
    pub id: PhotoId,
    pub generation: u64,
    pub outcome: ThumbOutcome,
}

/// JPEG cache directory for thumbnails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailCache {
    root: PathBuf,
}

impl ThumbnailCache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Cache path for a photo (whether or not it exists yet).
    pub fn path_for(&self, photo: &Photo) -> PathBuf {
        self.root.join(format!("{}.jpg", photo_cache_key(photo)))
    }

    /// Cache hit: the file exists and is non-empty.
    pub fn lookup(&self, photo: &Photo) -> Option<PathBuf> {
        let path = self.path_for(photo);
        match fs::metadata(&path) {
            Ok(metadata) if metadata.len() > 0 => Some(path),
            _ => None,
        }
    }

    /// Atomic write (temp file plus rename, parent dirs created).
    pub fn store_bytes(&self, photo: &Photo, bytes: &[u8]) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.root)?;
        let path = self.path_for(photo);
        let tmp = path.with_extension("jpg.tmp");
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &path)?;
        Ok(path)
    }
}

/// Produces (or reuses) one thumbnail synchronously.
///
/// Decode failures are contained: the cache is left untouched and the error
/// string is returned so the tile can show a placeholder.
pub fn produce_thumbnail(
    photo: &Photo,
    cache: &ThumbnailCache,
    cancel: &TaskToken,
) -> ThumbOutcome {
    if cancel.is_cancelled() {
        return ThumbOutcome::Cancelled;
    }
    if let Some(path) = cache.lookup(photo) {
        return ThumbOutcome::Ready(path);
    }

    let source = photo.id.path();
    let decoded = match image::open(&source) {
        Ok(decoded) => decoded,
        Err(error) => return ThumbOutcome::Failed(format!("decode failed: {error}")),
    };
    if cancel.is_cancelled() {
        return ThumbOutcome::Cancelled;
    }

    let fitted = decoded.resize_to_fill(
        THUMB_WIDTH,
        THUMB_HEIGHT,
        image::imageops::FilterType::Lanczos3,
    );
    let rgb = flatten_to_rgb(fitted);
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, THUMB_QUALITY);
    if let Err(error) = encoder.encode(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        ExtendedColorType::Rgb8,
    ) {
        return ThumbOutcome::Failed(format!("encode failed: {error}"));
    }

    match cache.store_bytes(photo, &bytes) {
        Ok(path) => ThumbOutcome::Ready(path),
        Err(error) => ThumbOutcome::Failed(format!("cache write failed: {error}")),
    }
}

/// Composites alpha onto a neutral surface and returns straight RGB, so the
/// JPEG cache is uniform for alpha-bearing formats.
fn flatten_to_rgb(image: image::DynamicImage) -> image::RgbImage {
    let rgba = image.into_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        let blend = |channel: u8, background: u16| -> u8 {
            let alpha = u16::from(a);
            ((u16::from(channel) * alpha + background * (255 - alpha)) / 255) as u8
        };
        rgb.put_pixel(x, y, image::Rgb([blend(r, 32), blend(g, 32), blend(b, 32)]));
    }
    rgb
}

/// Writes a deterministic fixture PNG (used by tests and walkthroughs).
pub fn write_fixture_png(path: &Path, width: u32, height: u32) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|index| {
            let x = index % width;
            let y = index / width;
            [(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8, 255]
        })
        .collect();
    let file = fs::File::create(path)?;
    PngEncoder::new(file)
        .write_image(&pixels, width, height, ExtendedColorType::Rgba8)
        .map_err(io::Error::other)
}

/// Bounded worker pool producing thumbnails off the UI thread.
pub struct ThumbnailPool {
    sender: Option<Sender<ThumbnailJob>>,
    /// Kept alive so queue-only mode (zero workers) still accepts submits.
    receiver: Arc<Mutex<Receiver<ThumbnailJob>>>,
    handles: Vec<JoinHandle<()>>,
    results: Arc<Mutex<Vec<ThumbResult>>>,
    pending: Arc<Mutex<HashSet<String>>>,
    generation: Arc<AtomicU64>,
    completed: Arc<AtomicUsize>,
    signal: TaskToken,
    cancel: TaskToken,
}

impl ThumbnailPool {
    /// Starts up to [`MAX_WORKERS`] decode threads.
    ///
    /// Zero workers is valid (queue-only mode) and is how the queue semantics
    /// stay deterministic in tests. `signal` (from [`ThumbnailPool::signal`])
    /// is the task token the app watches through its proxy: every finished
    /// job posts progress on it, and the app then drains
    /// [`ThumbnailPool::take_results`].
    pub fn start(cache: ThumbnailCache, workers: usize, proxy: UiProxy, cancel: TaskToken) -> Self {
        let workers = workers.min(MAX_WORKERS);
        let signal = proxy.start_task();
        let (sender, receiver) = mpsc::channel::<ThumbnailJob>();
        let receiver = Arc::new(Mutex::new(receiver));
        let results = Arc::new(Mutex::new(Vec::new()));
        let pending = Arc::new(Mutex::new(HashSet::new()));
        let generation = Arc::new(AtomicU64::new(0));
        let completed = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let receiver = Arc::clone(&receiver);
            let results = Arc::clone(&results);
            let pending = Arc::clone(&pending);
            let generation = Arc::clone(&generation);
            let completed = Arc::clone(&completed);
            let signal = signal.clone();
            let cancel = cancel.clone();
            let proxy = proxy.clone();
            let cache = cache.clone();
            handles.push(thread::spawn(move || loop {
                let job = match receiver.lock().expect("thumbnail receiver").recv() {
                    Ok(job) => job,
                    Err(_) => break,
                };
                let outcome = if cancel.is_cancelled() {
                    ThumbOutcome::Cancelled
                } else if job.generation < generation.load(Ordering::SeqCst) {
                    // Stale generation: the folder changed while it was queued.
                    ThumbOutcome::Cancelled
                } else {
                    produce_thumbnail(&job.photo, &cache, &cancel)
                };
                pending
                    .lock()
                    .expect("thumbnail pending")
                    .remove(job.photo.id.as_str());
                results
                    .lock()
                    .expect("thumbnail results")
                    .push(ThumbResult {
                        id: job.photo.id.clone(),
                        generation: job.generation,
                        outcome,
                    });
                let done = completed.fetch_add(1, Ordering::SeqCst) + 1;
                let _ = proxy.progress(&signal, done as f64);
            }));
        }

        Self {
            sender: Some(sender),
            receiver,
            handles,
            results,
            pending,
            generation,
            completed,
            signal,
            cancel,
        }
    }

    /// The task token whose proxy progress/finish events mean "drain results".
    pub fn signal(&self) -> &TaskToken {
        &self.signal
    }

    /// Marks a new library generation; queued jobs from older generations are
    /// cancelled instead of decoded.
    pub fn set_generation(&self, generation: u64) {
        self.generation.store(generation, Ordering::SeqCst);
    }

    /// Queues one photo unless it is already queued (coalescing) or belongs
    /// to a stale generation (rejected at enqueue time).
    ///
    /// Returns `false` when the job was coalesced into an existing request or
    /// rejected as stale.
    pub fn submit(&self, photo: &Photo, generation: u64) -> bool {
        if generation < self.generation.load(Ordering::SeqCst) {
            return false;
        }
        let mut pending = self.pending.lock().expect("thumbnail pending");
        if !pending.insert(photo.id.0.clone()) {
            return false;
        }
        let Some(sender) = &self.sender else {
            return false;
        };
        if sender
            .send(ThumbnailJob {
                photo: photo.clone(),
                generation,
            })
            .is_err()
        {
            pending.remove(photo.id.as_str());
            return false;
        }
        true
    }

    /// Results finished since the last drain, oldest first.
    pub fn take_results(&self) -> Vec<ThumbResult> {
        std::mem::take(&mut *self.results.lock().expect("thumbnail results"))
    }

    /// Results for the current generation only (stale-result rejection).
    pub fn fresh_results(&self) -> Vec<ThumbResult> {
        let current = self.generation.load(Ordering::SeqCst);
        let mut all = self.take_results();
        all.retain(|result| result.generation == current);
        all
    }

    /// Number of jobs finished so far (the proxy progress signal value).
    pub fn completed(&self) -> usize {
        self.completed.load(Ordering::SeqCst)
    }

    /// Whether a photo currently has a queued or in-flight job.
    pub fn is_pending(&self, id: &PhotoId) -> bool {
        self.pending
            .lock()
            .expect("thumbnail pending")
            .contains(id.as_str())
    }

    /// Requests cancellation of every in-flight and queued job.
    pub fn cancel_all(&self) {
        self.cancel.cancel();
    }

    /// Stops the workers, waiting for in-flight jobs to finish.
    pub fn shutdown(mut self) {
        self.sender.take();
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_rs::backend::mock::MockBackend;
    use native_gui_rs::Ui;
    use std::time::{Duration, Instant};

    fn temp_root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ngrs-thumbs-{tag}-{}", std::process::id()))
    }

    fn photo_at(path: &Path, size: u64, modified: Option<u64>) -> Photo {
        Photo::from_parts(path, size, modified)
    }

    fn token_and_proxy() -> (UiProxy, TaskToken) {
        let mut ui = Ui::new(MockBackend::default());
        let proxy = ui.task_proxy();
        let token = proxy.start_task();
        (proxy, token)
    }

    #[test]
    fn cache_keys_are_deterministic_and_sensitive() {
        let path = Path::new("/photos/a.jpg");
        let key = cache_key(path, 1_000, 64);
        assert_eq!(key, cache_key(path, 1_000, 64));
        assert_eq!(key.len(), 16);
        assert!(key.chars().all(|ch| ch.is_ascii_hexdigit()));
        assert_ne!(key, cache_key(path, 1_001, 64), "mtime changes the key");
        assert_ne!(key, cache_key(path, 1_000, 65), "size changes the key");
        assert_ne!(
            key,
            cache_key(Path::new("/photos/b.jpg"), 1_000, 64),
            "path changes the key"
        );
    }

    #[test]
    fn cache_miss_then_hit_and_atomic_write() {
        let root = temp_root("cache");
        let _ = fs::remove_dir_all(&root);
        let cache = ThumbnailCache::new(&root);
        let photo = photo_at(Path::new("/photos/a.jpg"), 64, Some(1));

        assert!(cache.lookup(&photo).is_none(), "cold cache misses");
        let stored = cache.store_bytes(&photo, b"jpeg").expect("store");
        assert_eq!(cache.lookup(&photo), Some(stored.clone()));
        assert_eq!(fs::read(&stored).expect("read"), b"jpeg");
        assert!(
            !stored.with_extension("jpg.tmp").exists(),
            "temp file was renamed"
        );

        let other = photo_at(Path::new("/photos/a.jpg"), 65, Some(1));
        assert!(
            cache.lookup(&other).is_none(),
            "metadata changes invalidate the cache"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pipeline_produces_a_cover_cropped_jpeg() {
        let root = temp_root("produce");
        let _ = fs::remove_dir_all(&root);
        let source = root.join("wide.png");
        write_fixture_png(&source, 640, 100).expect("fixture");
        let photo = photo_at(&source, fs::metadata(&source).expect("meta").len(), Some(7));
        let cache = ThumbnailCache::new(root.join("cache"));
        let (_proxy, cancel) = token_and_proxy();

        let outcome = produce_thumbnail(&photo, &cache, &cancel);
        let ThumbOutcome::Ready(path) = outcome else {
            panic!("expected a thumbnail, got {outcome:?}");
        };
        let decoded = image::open(&path).expect("decode thumbnail");
        assert_eq!((decoded.width(), decoded.height()), (320, 240));
        assert_eq!(
            produce_thumbnail(&photo, &cache, &cancel),
            ThumbOutcome::Ready(path),
            "second request is a cache hit"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cancellation_stops_before_decoding() {
        let root = temp_root("cancel");
        let cache = ThumbnailCache::new(&root);
        let photo = photo_at(Path::new("/photos/a.jpg"), 64, Some(1));
        let (_proxy, cancel) = token_and_proxy();
        cancel.cancel();
        assert_eq!(
            produce_thumbnail(&photo, &cache, &cancel),
            ThumbOutcome::Cancelled
        );
    }

    #[test]
    fn decode_failures_are_contained() {
        let root = temp_root("failure");
        let _ = fs::remove_dir_all(&root);
        let cache = ThumbnailCache::new(root.join("cache"));
        let missing = photo_at(&root.join("missing.jpg"), 1, Some(1));
        let (_proxy, cancel) = token_and_proxy();
        match produce_thumbnail(&missing, &cache, &cancel) {
            ThumbOutcome::Failed(message) => {
                assert!(message.starts_with("decode failed:"), "{message}");
            }
            other => panic!("expected a contained failure, got {other:?}"),
        }

        // A corrupt file fails without poisoning the cache.
        let corrupt = root.join("corrupt.jpg");
        fs::create_dir_all(&root).expect("dirs");
        fs::write(&corrupt, b"not an image").expect("write");
        let photo = photo_at(&corrupt, 12, Some(1));
        assert!(matches!(
            produce_thumbnail(&photo, &cache, &cancel),
            ThumbOutcome::Failed(_)
        ));
        assert!(cache.lookup(&photo).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pool_coalesces_duplicate_requests() {
        let root = temp_root("coalesce");
        let cache = ThumbnailCache::new(root);
        let (proxy, cancel) = token_and_proxy();
        // Queue-only mode (no workers) keeps the coalescing check deterministic.
        let pool = ThumbnailPool::start(cache, 0, proxy, cancel);
        let photo = photo_at(Path::new("/photos/a.jpg"), 64, Some(1));

        assert!(pool.submit(&photo, 1));
        assert!(!pool.submit(&photo, 1), "duplicate request coalesces");
        assert!(pool.is_pending(&photo.id));
        pool.shutdown();
    }

    #[test]
    fn stale_generations_are_rejected() {
        let root = temp_root("stale");
        let cache = ThumbnailCache::new(root);
        let (proxy, cancel) = token_and_proxy();
        let pool = ThumbnailPool::start(cache, 0, proxy, cancel);
        let photo = photo_at(Path::new("/photos/a.jpg"), 64, Some(1));

        pool.set_generation(2);
        assert!(
            !pool.submit(&photo, 1),
            "stale jobs are rejected at enqueue time"
        );

        // A result that slipped through before the bump is a stale result.
        pool.results.lock().expect("results").push(ThumbResult {
            id: photo.id.clone(),
            generation: 1,
            outcome: ThumbOutcome::Ready(PathBuf::from("old.jpg")),
        });
        assert_eq!(pool.take_results().len(), 1);
        pool.results.lock().expect("results").push(ThumbResult {
            id: photo.id.clone(),
            generation: 1,
            outcome: ThumbOutcome::Ready(PathBuf::from("old.jpg")),
        });
        assert!(
            pool.fresh_results().is_empty(),
            "results from an older generation are dropped"
        );
        assert!(pool.submit(&photo, 2), "the current generation enqueues");
        pool.shutdown();
    }

    #[test]
    fn pool_produces_results_with_bounded_workers() {
        let root = temp_root("workers");
        let _ = fs::remove_dir_all(&root);
        let source = root.join("a.png");
        write_fixture_png(&source, 200, 200).expect("fixture");
        let cache = ThumbnailCache::new(root.join("cache"));
        let (proxy, cancel) = token_and_proxy();
        let pool = ThumbnailPool::start(cache, 99, proxy, cancel);
        let photo = photo_at(&source, fs::metadata(&source).expect("meta").len(), Some(3));

        assert!(pool.submit(&photo, 0));
        let deadline = Instant::now() + Duration::from_secs(5);
        while pool.completed() == 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let results = pool.take_results();
        assert_eq!(results.len(), 1, "one result per submitted job");
        match &results[0].outcome {
            ThumbOutcome::Ready(path) => assert!(path.exists()),
            other => panic!("expected a ready thumbnail, got {other:?}"),
        }
        assert!(!pool.is_pending(&photo.id), "pending entry cleared");
        pool.shutdown();

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn fresh_results_survive_when_the_pool_tracks_the_library_generation() {
        let root = temp_root("generation");
        let _ = fs::remove_dir_all(&root);
        let source = root.join("a.png");
        write_fixture_png(&source, 200, 200).expect("fixture");
        let cache = ThumbnailCache::new(root.join("cache"));
        let (proxy, cancel) = token_and_proxy();
        let pool = ThumbnailPool::start(cache, 1, proxy, cancel);
        let photo = photo_at(&source, fs::metadata(&source).expect("meta").len(), Some(3));

        // The trap gui_photo_gallery hit: the pool starts at generation 0
        // while the library renders generation 1, and `fresh_results` keeps
        // `generation == current` only. Until the app syncs the pool, every
        // finished thumbnail of the first page is consumed and dropped, so
        // the grid stays hidden (blank captures on every lane, B-473
        // follow-up).
        assert!(pool.submit(&photo, 1));
        let deadline = Instant::now() + Duration::from_secs(5);
        while pool.completed() == 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            pool.fresh_results().is_empty(),
            "results from generation 1 are dropped while the pool sits at 0"
        );

        // With the pool synced the same job surfaces normally.
        pool.set_generation(1);
        assert!(pool.submit(&photo, 1));
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut ready = false;
        while Instant::now() < deadline {
            if let Some(result) = pool.fresh_results().first() {
                ready = matches!(result.outcome, ThumbOutcome::Ready(_));
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(ready, "a finished result must survive fresh_results");
        pool.shutdown();

        let _ = fs::remove_dir_all(&root);
    }
}
