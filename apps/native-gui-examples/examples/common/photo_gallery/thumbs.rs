//! Thumbnail pipeline: deterministic cache keys, 320x240 cover-crop JPEGs,
//! and a bounded worker pool (PG-111, B-239; PRD sections 7.3-7.4).
//! Also implements EXIF orientation-aware processing, affine matrix
//! calculations, decode-size limits, and orientation cache keys (PG-116, B-606).
//!
//! The cache lives under an injected root (the shell passes
//! `Ui::app_data_dir()`); nothing here touches a `Ui` directly. Workers post
//! progress/finish through a `UiProxy` only as a wake signal — results travel
//! through [`ThumbnailPool::take_results`] so no custom payload is needed.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

#[cfg(not(test_standalone))]
use native_gui::{TaskToken, UiProxy};

#[cfg(not(test_standalone))]
use super::library::{Photo, PhotoId};

#[cfg(test_standalone)]
pub use standalone_stubs::*;

#[cfg(test_standalone)]
mod standalone_stubs {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    #[derive(Debug, Clone, Default)]
    pub struct TaskToken {
        cancelled: Arc<AtomicBool>,
    }

    impl TaskToken {
        pub fn new() -> Self {
            Self {
                cancelled: Arc::new(AtomicBool::new(false)),
            }
        }

        pub fn cancel(&self) {
            self.cancelled.store(true, Ordering::SeqCst);
        }

        pub fn is_cancelled(&self) -> bool {
            self.cancelled.load(Ordering::SeqCst)
        }
    }

    #[derive(Debug, Clone, Default)]
    pub struct UiProxy {}

    impl UiProxy {
        pub fn new() -> Self {
            Self {}
        }

        pub fn start_task(&self) -> TaskToken {
            TaskToken::new()
        }

        pub fn progress(&self, _token: &TaskToken, _progress: f64) -> Result<(), ()> {
            Ok(())
        }

        pub fn finish_lossless(&self, _token: &TaskToken, _timeout: Duration) -> Result<(), ()> {
            Ok(())
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct PhotoId(pub String);

    impl PhotoId {
        pub fn from_path(path: &Path) -> Self {
            Self(path.to_string_lossy().into_owned())
        }

        pub fn path(&self) -> PathBuf {
            PathBuf::from(&self.0)
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Photo {
        pub id: PhotoId,
        pub size: u64,
        pub modified: Option<u64>,
    }

    impl Photo {
        pub fn from_parts(path: &Path, size: u64, modified: Option<u64>) -> Self {
            Self {
                id: PhotoId::from_path(path),
                size,
                modified,
            }
        }
    }
}

/// Deadline for worker lifecycle completions (B-506/B-530 lossless contract).
pub const THUMB_WORKER_TIMEOUT: Duration = Duration::from_secs(5);

/// Long edge geometry of every cached thumbnail (PRD section 7.4: 2x the
/// 160x120 display tile).
pub const THUMB_WIDTH: u32 = 320;
pub const THUMB_HEIGHT: u32 = 240;

/// JPEG quality of cached thumbnails.
pub const THUMB_QUALITY: u8 = 82;

/// Worker cap (the PRD allows at most two decode workers).
pub const MAX_WORKERS: usize = 2;

/// Hard decode dimension ceiling per PG-116 Section 3.2.
pub const HARD_DIMENSION_CEILING: u32 = 8192;

/// Maximum buffer allocated for any single thumbnail generation step (PG-116 Section 8.2: 32 MB).
pub const MAX_BUFFER_ALLOCATION_BYTES: usize = 32 * 1024 * 1024;

/// Maximum allowable memory buffer for downscaled decode (PG-116 Section 4.1 & PG116-010: 16 MB).
pub const MAX_DOWNSCALED_DECODE_BUFFER_BYTES: usize = 16 * 1024 * 1024;

/// Maximum allowable pixel count for small files to contain decompression bombs (PG-116 Section 8.1).
pub const DECOMPRESSION_BOMB_MAX_PIXELS: u64 = 100_000_000;

/// File size threshold under which decompression bomb checks are enforced (100 KB).
pub const DECOMPRESSION_BOMB_MIN_FILE_SIZE: u64 = 100 * 1024;

/// The 8 standard EXIF orientation tags per TIFF/EXIF tag `0x0112` (PG-116 Section 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u16)]
pub enum ExifOrientation {
    /// Tag 1: 0th row top, 0th column left (Normal / Identity).
    #[default]
    Normal = 1,
    /// Tag 2: 0th row top, 0th column right (Flip Horizontal / Mirror X).
    FlipHorizontal = 2,
    /// Tag 3: 0th row bottom, 0th column right (Rotate 180°).
    Rotate180 = 3,
    /// Tag 4: 0th row bottom, 0th column left (Flip Vertical / Mirror Y).
    FlipVertical = 4,
    /// Tag 5: 0th row left, 0th column top (Transpose: Flip Horiz + Rotate 270° CW).
    Transpose = 5,
    /// Tag 6: 0th row right, 0th column top (Rotate 90° CW).
    Rotate90Cw = 6,
    /// Tag 7: 0th row right, 0th column bottom (Transverse: Flip Horiz + Rotate 90° CW).
    Transverse = 7,
    /// Tag 8: 0th row left, 0th column bottom (Rotate 270° CW / 90° CCW).
    Rotate270Cw = 8,
}

impl ExifOrientation {
    /// Maps a raw 16-bit integer orientation tag (0x0112) to `ExifOrientation`.
    ///
    /// Malformed or unmapped values (e.g. 0, 9, 65535) safely default to `Normal` (Tag 1)
    /// per PG-116 Section 6 fault tolerance rules.
    pub const fn from_tag(tag: u16) -> Self {
        match tag {
            1 => Self::Normal,
            2 => Self::FlipHorizontal,
            3 => Self::Rotate180,
            4 => Self::FlipVertical,
            5 => Self::Transpose,
            6 => Self::Rotate90Cw,
            7 => Self::Transverse,
            8 => Self::Rotate270Cw,
            _ => Self::Normal,
        }
    }

    /// The 1-based EXIF tag integer (1..=8).
    pub const fn tag(&self) -> u16 {
        *self as u16
    }

    /// Alias for `tag()` as `u16`.
    pub const fn as_u16(&self) -> u16 {
        *self as u16
    }

    /// Human-readable description of the visual orientation and transformation.
    pub const fn description(&self) -> &'static str {
        match self {
            Self::Normal => "Normal (Identity)",
            Self::FlipHorizontal => "Flip Horizontal (Mirror X)",
            Self::Rotate180 => "Rotate 180°",
            Self::FlipVertical => "Flip Vertical (Mirror Y)",
            Self::Transpose => "Transpose (Flip Horiz + Rotate 270° CW)",
            Self::Rotate90Cw => "Rotate 90° CW",
            Self::Transverse => "Transverse (Flip Horiz + Rotate 90° CW)",
            Self::Rotate270Cw => "Rotate 270° CW (90° CCW)",
        }
    }

    /// Whether this orientation transposes the width and height axes.
    ///
    /// Tags 5, 6, 7, and 8 transpose axes (swapping landscape and portrait aspect ratios).
    pub const fn transposes_axes(&self) -> bool {
        matches!(
            self,
            Self::Transpose | Self::Rotate90Cw | Self::Transverse | Self::Rotate270Cw
        )
    }

    /// Alias for `transposes_axes`.
    pub const fn swaps_dimensions(&self) -> bool {
        self.transposes_axes()
    }

    /// Computes the destination dimensions `(width, height)` after orientation transform.
    pub const fn transform_dimensions(&self, width: u32, height: u32) -> (u32, u32) {
        if self.transposes_axes() {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// Returns the 2x2 linear matrix operator $T$ specified in PG-116 Section 2.
    pub const fn matrix_operator(&self) -> Matrix2x2 {
        match self {
            Self::Normal => Matrix2x2 {
                m11: 1,
                m12: 0,
                m21: 0,
                m22: 1,
            },
            Self::FlipHorizontal => Matrix2x2 {
                m11: -1,
                m12: 0,
                m21: 0,
                m22: 1,
            },
            Self::Rotate180 => Matrix2x2 {
                m11: -1,
                m12: 0,
                m21: 0,
                m22: -1,
            },
            Self::FlipVertical => Matrix2x2 {
                m11: 1,
                m12: 0,
                m21: 0,
                m22: -1,
            },
            Self::Transpose => Matrix2x2 {
                m11: 0,
                m12: 1,
                m21: 1,
                m22: 0,
            },
            Self::Rotate90Cw => Matrix2x2 {
                m11: 0,
                m12: -1,
                m21: 1,
                m22: 0,
            },
            Self::Transverse => Matrix2x2 {
                m11: 0,
                m12: -1,
                m21: -1,
                m22: 0,
            },
            Self::Rotate270Cw => Matrix2x2 {
                m11: 0,
                m12: 1,
                m21: -1,
                m22: 0,
            },
        }
    }

    /// Calculates the full 2D affine transformation matrix including translation
    /// for an image of dimensions `(width, height)`.
    pub fn affine_transform(&self, width: u32, height: u32) -> AffineTransform2D {
        let w = width as i32;
        let h = height as i32;
        let mat = self.matrix_operator();
        let (tx, ty) = match self {
            Self::Normal => (0, 0),
            Self::FlipHorizontal => (w.saturating_sub(1), 0),
            Self::Rotate180 => (w.saturating_sub(1), h.saturating_sub(1)),
            Self::FlipVertical => (0, h.saturating_sub(1)),
            Self::Transpose => (0, 0),
            Self::Rotate90Cw => (h.saturating_sub(1), 0),
            Self::Transverse => (h.saturating_sub(1), w.saturating_sub(1)),
            Self::Rotate270Cw => (0, w.saturating_sub(1)),
        };
        AffineTransform2D {
            m11: mat.m11,
            m12: mat.m12,
            m21: mat.m21,
            m22: mat.m22,
            tx,
            ty,
        }
    }

    /// Transforms coordinate `(x, y)` in the source image of size `(width, height)`
    /// to the destination coordinate `(x', y')`.
    pub fn transform_coordinate(&self, x: u32, y: u32, width: u32, height: u32) -> (u32, u32) {
        self.affine_transform(width, height).apply(x, y)
    }

    /// Maps visual coordinate `(vx, vy)` in the transformed image back to
    /// raw source image coordinate `(x, y)` of dimensions `(src_width, src_height)`.
    pub fn inverse_transform_coordinate(
        &self,
        vx: u32,
        vy: u32,
        src_width: u32,
        src_height: u32,
    ) -> (u32, u32) {
        let w = src_width;
        let h = src_height;
        match self {
            Self::Normal => (vx, vy),
            Self::FlipHorizontal => (w.saturating_sub(1).saturating_sub(vx), vy),
            Self::Rotate180 => (
                w.saturating_sub(1).saturating_sub(vx),
                h.saturating_sub(1).saturating_sub(vy),
            ),
            Self::FlipVertical => (vx, h.saturating_sub(1).saturating_sub(vy)),
            Self::Transpose => (vy, vx),
            Self::Rotate90Cw => (vy, h.saturating_sub(1).saturating_sub(vx)),
            Self::Transverse => (
                w.saturating_sub(1).saturating_sub(vy),
                h.saturating_sub(1).saturating_sub(vx),
            ),
            Self::Rotate270Cw => (w.saturating_sub(1).saturating_sub(vy), vx),
        }
    }
}

/// 2x2 linear matrix operator $T$ representing rotation and reflection (PG-116 Section 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matrix2x2 {
    pub m11: i32,
    pub m12: i32,
    pub m21: i32,
    pub m22: i32,
}

impl Matrix2x2 {
    /// Applies the 2x2 linear transformation: $\begin{pmatrix} x' \\ y' \end{pmatrix} = \begin{pmatrix} m11 & m12 \\ m21 & m22 \end{pmatrix} \begin{pmatrix} x \\ y \end{pmatrix}$.
    pub const fn apply(&self, x: i32, y: i32) -> (i32, i32) {
        (self.m11 * x + self.m12 * y, self.m21 * x + self.m22 * y)
    }
}

/// 2D affine transformation matrix: $\begin{pmatrix} x' \\ y' \end{pmatrix} = \begin{pmatrix} m11 & m12 \\ m21 & m22 \end{pmatrix} \begin{pmatrix} x \\ y \end{pmatrix} + \begin{pmatrix} tx \\ ty \end{pmatrix}$.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AffineTransform2D {
    pub m11: i32,
    pub m12: i32,
    pub m21: i32,
    pub m22: i32,
    pub tx: i32,
    pub ty: i32,
}

impl AffineTransform2D {
    /// Applies the affine transformation to non-negative pixel coordinates $(x, y)$.
    pub fn apply(&self, x: u32, y: u32) -> (u32, u32) {
        let x_i = x as i32;
        let y_i = y as i32;
        let nx = self.m11 * x_i + self.m12 * y_i + self.tx;
        let ny = self.m21 * x_i + self.m22 * y_i + self.ty;
        (nx.max(0) as u32, ny.max(0) as u32)
    }
}

/// Configuration options for thumbnail generation (PG-116 Section 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailOptions {
    pub target_size: u32,
    pub preserve_exif_orientation: bool,
    pub max_decode_dimension: u32,
    pub quality_fast: bool,
}

impl Default for ThumbnailOptions {
    fn default() -> Self {
        Self {
            target_size: 256,
            preserve_exif_orientation: true,
            max_decode_dimension: HARD_DIMENSION_CEILING,
            quality_fast: false,
        }
    }
}

/// Errors occurring during thumbnail header probe, validation, or transformation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbnailError {
    InvalidHeader,
    ImageExceedsSafeDimensionLimit,
    DecompressionBombDetected,
    MemoryCeilingExceeded(String),
    IoError(String),
    DecodeError(String),
    EncodeError(String),
}

impl std::fmt::Display for ThumbnailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidHeader => write!(f, "invalid or unparseable image header"),
            Self::ImageExceedsSafeDimensionLimit => {
                write!(f, "image dimensions exceed safe decode limit")
            }
            Self::DecompressionBombDetected => write!(f, "potential decompression bomb detected"),
            Self::MemoryCeilingExceeded(msg) => write!(f, "memory ceiling exceeded: {msg}"),
            Self::IoError(msg) => write!(f, "I/O error: {msg}"),
            Self::DecodeError(msg) => write!(f, "decode error: {msg}"),
            Self::EncodeError(msg) => write!(f, "encode error: {msg}"),
        }
    }
}

impl std::error::Error for ThumbnailError {}

/// Probed image header metadata (PG-116 Section 3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageHeaderInfo {
    pub width: u32,
    pub height: u32,
    pub orientation: ExifOrientation,
}

/// 64-bit thumbnail cache key incorporating orientation identity (PG-116 Section 5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThumbnailCacheKey {
    pub hash: u64,
}

impl ThumbnailCacheKey {
    /// Generates a 64-bit cache key from path, file size, modification timestamp, and EXIF orientation tag.
    pub fn generate(path: &Path, size_bytes: u64, mtime: u64, orientation: u16) -> Self {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        path.to_string_lossy().hash(&mut hasher);
        size_bytes.hash(&mut hasher);
        mtime.hash(&mut hasher);
        orientation.hash(&mut hasher);
        Self {
            hash: hasher.finish(),
        }
    }

    /// Formats the 64-bit hash as a 16-character hexadecimal string.
    pub fn to_hex(self) -> String {
        format!("{:016x}", self.hash)
    }
}

impl std::fmt::Display for ThumbnailCacheKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.hash)
    }
}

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

/// FNV-1a over `canonical_path | modified_ns | size | geometry | orientation` (PG-116 Section 5).
pub fn cache_key_with_orientation(
    path: &Path,
    modified_ns: u128,
    size: u64,
    orientation: ExifOrientation,
) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |byte: u8| {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for byte in path.to_string_lossy().as_bytes() {
        feed(*byte);
    }
    for part in [format!(
        "|{modified_ns}|{size}|{THUMB_WIDTH}x{THUMB_HEIGHT}|{}",
        orientation.tag()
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

/// Key for a scanned photo including EXIF orientation identity.
pub fn photo_cache_key_with_orientation(photo: &Photo, orientation: ExifOrientation) -> String {
    cache_key_with_orientation(
        &photo.id.path(),
        u128::from(photo.modified.unwrap_or(0)) * 1_000_000_000,
        photo.size,
        orientation,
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

    /// Cache path for a photo with a specific EXIF orientation.
    pub fn path_for_orientation(&self, photo: &Photo, orientation: ExifOrientation) -> PathBuf {
        self.root.join(format!(
            "{}.jpg",
            photo_cache_key_with_orientation(photo, orientation)
        ))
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

/// Discrete Cosine Transform (DCT) downscale sub-sampling factor $S \in \{1, 2, 4, 8\}$ (PG-116 Section 3.2).
///
/// In frequency-domain JPEG decoding, the Discrete Cosine Transform can decompress directly
/// at 1/1 (full), 1/2, 1/4, or 1/8 scale, cutting pixel decode count and allocation by up to $64\times$.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(u32)]
pub enum SubsamplingFactor {
    /// Full resolution ($S = 1$, 1:1 scale).
    #[default]
    One = 1,
    /// Half scale ($S = 2$, 1:2 scale, $4\times$ memory reduction).
    Two = 2,
    /// Quarter scale ($S = 4$, 1:4 scale, $16\times$ memory reduction).
    Four = 4,
    /// Eighth scale ($S = 8$, 1:8 scale, $64\times$ memory reduction).
    Eight = 8,
}

impl SubsamplingFactor {
    /// The integer subsampling factor $S \in \{1, 2, 4, 8\}$.
    pub const fn factor(&self) -> u32 {
        *self as u32
    }

    /// Alias for `factor()`.
    pub const fn as_u32(&self) -> u32 {
        *self as u32
    }

    /// Alias for `factor()`.
    pub const fn divisor(&self) -> u32 {
        *self as u32
    }

    /// The scale multiplier $\frac{1}{S}$ as a floating-point ratio.
    pub const fn ratio(&self) -> f32 {
        match self {
            Self::One => 1.0,
            Self::Two => 0.5,
            Self::Four => 0.25,
            Self::Eight => 0.125,
        }
    }

    /// The memory reduction factor $S^2 \in \{1, 4, 16, 64\}$ achieved by this downscale factor.
    pub const fn memory_reduction_factor(&self) -> u32 {
        let f = self.factor();
        f * f
    }

    /// Returns `true` if subsampling is active ($S > 1$).
    pub const fn is_subsampled(&self) -> bool {
        !matches!(self, Self::One)
    }

    /// Returns `true` if full resolution is decoded ($S = 1$).
    pub const fn is_identity(&self) -> bool {
        matches!(self, Self::One)
    }

    /// Clamps an arbitrary positive integer factor to the nearest valid power-of-two in $\{1, 2, 4, 8\}$.
    pub const fn from_factor(factor: u32) -> Self {
        if factor >= 8 {
            Self::Eight
        } else if factor >= 4 {
            Self::Four
        } else if factor >= 2 {
            Self::Two
        } else {
            Self::One
        }
    }

    /// Computes the integer power-of-two downscale subsampling factor $S \in \{1, 2, 4, 8\}$ (PG-116 Section 3.2):
    /// $$S = \max\left(1, 2^{\lfloor \log_2(\min(W_{\text{src}}, H_{\text{src}}) / D_{\text{thumb}}) \rfloor}\right)$$
    pub fn from_dimensions(src_width: u32, src_height: u32, target_thumb_size: u32) -> Self {
        let raw = compute_subsampling_factor(src_width, src_height, target_thumb_size);
        Self::from_factor(raw)
    }

    /// Scales a single dimension down by this subsampling factor: `(dim / S).max(1)`.
    pub const fn scale_dimension(&self, dim: u32) -> u32 {
        let scaled = dim / self.factor();
        if scaled == 0 {
            1
        } else {
            scaled
        }
    }

    /// Scales `(width, height)` down by this subsampling factor: `((width / S).max(1), (height / S).max(1))`.
    pub const fn scale_dimensions(&self, width: u32, height: u32) -> (u32, u32) {
        (self.scale_dimension(width), self.scale_dimension(height))
    }

    /// Computes the uncompressed memory buffer size in bytes for downscaled dimensions
    /// using checked arithmetic (PG-116 Section 8.3).
    pub fn required_buffer_size(
        &self,
        width: u32,
        height: u32,
        bytes_per_pixel: usize,
    ) -> Option<usize> {
        let (sw, sh) = self.scale_dimensions(width, height);
        checked_buffer_size(sw, sh, bytes_per_pixel)
    }

    /// Checks if decoding with this subsampling factor stays within the specified memory ceiling.
    pub fn is_within_ceiling(
        &self,
        width: u32,
        height: u32,
        bytes_per_pixel: usize,
        max_bytes: usize,
    ) -> bool {
        self.required_buffer_size(width, height, bytes_per_pixel)
            .is_some_and(|sz| sz <= max_bytes)
    }
}

/// Computes integer power-of-two downscale sub-sampling factor $S$ (PG-116 Section 3.2):
/// $$S = \max\left(1, 2^{\lfloor \log_2(\min(W_{\text{src}}, H_{\text{src}}) / D_{\text{thumb}}) \rfloor}\right)$$
pub fn compute_subsampling_factor(src_width: u32, src_height: u32, target_thumb_size: u32) -> u32 {
    let min_dim = src_width.min(src_height);
    if target_thumb_size == 0 || min_dim < target_thumb_size {
        return 1;
    }
    let ratio = min_dim / target_thumb_size;
    if ratio < 1 {
        1
    } else {
        1 << (31 - ratio.leading_zeros())
    }
}

/// Computes the DCT downscale subsampling factor $S \in \{1, 2, 4, 8\}$ for source and target dimensions.
pub fn compute_dct_subsampling_factor(
    src_width: u32,
    src_height: u32,
    target_thumb_size: u32,
) -> SubsamplingFactor {
    SubsamplingFactor::from_dimensions(src_width, src_height, target_thumb_size)
}

/// Computes the required uncompressed pixel buffer size in bytes with checked arithmetic (PG-116 Section 8.3).
pub fn checked_buffer_size(width: u32, height: u32, bytes_per_pixel: usize) -> Option<usize> {
    let pixels = (width as usize).checked_mul(height as usize)?;
    pixels.checked_mul(bytes_per_pixel)
}

/// Validates that decoding with subsampling does not exceed safe memory ceilings (PG-116 Sections 3.2, 4.1 & 8.2).
pub fn validate_decode_memory_ceiling(
    width: u32,
    height: u32,
    subsampling: SubsamplingFactor,
    bytes_per_pixel: usize,
    max_bytes: usize,
) -> Result<usize, ThumbnailError> {
    let (sw, sh) = subsampling.scale_dimensions(width, height);
    let bytes = checked_buffer_size(sw, sh, bytes_per_pixel)
        .ok_or(ThumbnailError::ImageExceedsSafeDimensionLimit)?;
    if bytes > max_bytes {
        return Err(ThumbnailError::MemoryCeilingExceeded(format!(
            "buffer size {bytes} bytes exceeds safe ceiling {max_bytes} bytes"
        )));
    }
    Ok(bytes)
}

/// Axis-aligned integer bounding rectangle in image coordinate space (PG-116).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl CropRect {
    /// Constructs a new `CropRect`.
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Right edge coordinate: `x + width`.
    pub const fn right(&self) -> u32 {
        self.x.saturating_add(self.width)
    }

    /// Bottom edge coordinate: `y + height`.
    pub const fn bottom(&self) -> u32 {
        self.y.saturating_add(self.height)
    }

    /// Total pixel area: `width * height` (checked multiplication).
    pub const fn area(&self) -> u64 {
        (self.width as u64).saturating_mul(self.height as u64)
    }

    /// Whether coordinate `(px, py)` falls inside this rectangle.
    pub const fn contains(&self, px: u32, py: u32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    /// Scales down coordinates and dimensions by subsampling factor $S \in \{1, 2, 4, 8\}$.
    pub const fn downscale(&self, factor: SubsamplingFactor) -> Self {
        let s = factor.factor();
        let w = self.width / s;
        let h = self.height / s;
        Self {
            x: self.x / s,
            y: self.y / s,
            width: if w == 0 { 1 } else { w },
            height: if h == 0 { 1 } else { h },
        }
    }
}

/// Orientation-aware cover-crop bounds computed for a source image and target thumbnail (PG-116).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoverCropBounds {
    /// Natural dimensions of the source image buffer (W_src, H_src).
    pub source_dimensions: (u32, u32),
    /// Visual dimensions after EXIF orientation transformation.
    pub visual_dimensions: (u32, u32),
    /// Target thumbnail dimensions (e.g. 320x240).
    pub target_dimensions: (u32, u32),
    /// EXIF orientation tag applied.
    pub orientation: ExifOrientation,
    /// Centered cover-crop rectangle in visual coordinate space.
    pub visual_crop: CropRect,
    /// Corresponding bounding box mapped back into raw source buffer coordinates.
    pub source_crop: CropRect,
    /// Subsampling factor S in {1, 2, 4, 8} selected for this source and target.
    pub subsampling: SubsamplingFactor,
}

impl CoverCropBounds {
    /// Computes the orientation-aware cover-crop rectangles and subsampling factor for a source image.
    pub fn compute(
        src_width: u32,
        src_height: u32,
        orientation: ExifOrientation,
        target_width: u32,
        target_height: u32,
    ) -> Self {
        let (vis_w, vis_h) = orientation.transform_dimensions(src_width, src_height);
        let tw = target_width.max(1);
        let th = target_height.max(1);

        // Compute visual cover-crop rectangle: largest rect inside (vis_w, vis_h) matching aspect tw:th
        let (crop_w, crop_h, crop_x, crop_y) = {
            let num_w = (vis_h as u64).saturating_mul(tw as u64);
            let num_h = (vis_w as u64).saturating_mul(th as u64);

            if num_w <= num_h {
                // Visual is wider than or equal to target aspect ratio: preserve height, crop width
                let cw = (num_w / th as u64).min(vis_w as u64) as u32;
                let ch = vis_h;
                let cx = (vis_w.saturating_sub(cw)) / 2;
                let cy = 0;
                (cw.max(1), ch.max(1), cx, cy)
            } else {
                // Visual is taller than target aspect ratio: preserve width, crop height
                let cw = vis_w;
                let ch = (num_h / tw as u64).min(vis_h as u64) as u32;
                let cx = 0;
                let cy = (vis_h.saturating_sub(ch)) / 2;
                (cw.max(1), ch.max(1), cx, cy)
            }
        };

        let visual_crop = CropRect::new(crop_x, crop_y, crop_w, crop_h);

        // Map 4 corners of visual crop back to source coordinate space
        let c1 = orientation.inverse_transform_coordinate(
            visual_crop.x,
            visual_crop.y,
            src_width,
            src_height,
        );
        let c2 = orientation.inverse_transform_coordinate(
            visual_crop.x + visual_crop.width.saturating_sub(1),
            visual_crop.y,
            src_width,
            src_height,
        );
        let c3 = orientation.inverse_transform_coordinate(
            visual_crop.x,
            visual_crop.y + visual_crop.height.saturating_sub(1),
            src_width,
            src_height,
        );
        let c4 = orientation.inverse_transform_coordinate(
            visual_crop.x + visual_crop.width.saturating_sub(1),
            visual_crop.y + visual_crop.height.saturating_sub(1),
            src_width,
            src_height,
        );

        let min_x = c1.0.min(c2.0).min(c3.0).min(c4.0);
        let max_x = c1.0.max(c2.0).max(c3.0).max(c4.0);
        let min_y = c1.1.min(c2.1).min(c3.1).min(c4.1);
        let max_y = c1.1.max(c2.1).max(c3.1).max(c4.1);

        let source_crop = CropRect::new(
            min_x,
            min_y,
            max_x.saturating_sub(min_x).saturating_add(1),
            max_y.saturating_sub(min_y).saturating_add(1),
        );

        let subsampling = SubsamplingFactor::from_dimensions(src_width, src_height, tw.max(th));

        Self {
            source_dimensions: (src_width, src_height),
            visual_dimensions: (vis_w, vis_h),
            target_dimensions: (tw, th),
            orientation,
            visual_crop,
            source_crop,
            subsampling,
        }
    }

    /// Returns the subsampled source cover-crop rectangle.
    pub fn subsampled_source_crop(&self) -> CropRect {
        self.source_crop.downscale(self.subsampling)
    }

    /// Returns the subsampled visual cover-crop rectangle.
    pub fn subsampled_visual_crop(&self) -> CropRect {
        self.visual_crop.downscale(self.subsampling)
    }

    /// Returns the estimated uncompressed buffer size in bytes for the downscaled source crop raster.
    pub fn estimated_source_crop_buffer_bytes(&self, bytes_per_pixel: usize) -> usize {
        let sub = self.subsampled_source_crop();
        (sub.width as usize)
            .saturating_mul(sub.height as usize)
            .saturating_mul(bytes_per_pixel)
    }
}

/// Validates image dimensions against safe decode ceilings and decompression bomb heuristics (PG-116 Sections 3.2 & 8.1).
pub fn validate_dimensions(
    width: u32,
    height: u32,
    file_size: u64,
    max_dimension: u32,
) -> Result<(), ThumbnailError> {
    if width == 0 || height == 0 {
        return Err(ThumbnailError::InvalidHeader);
    }
    if width > max_dimension || height > max_dimension {
        return Err(ThumbnailError::ImageExceedsSafeDimensionLimit);
    }
    let total_pixels = (width as u64).saturating_mul(height as u64);
    if total_pixels > DECOMPRESSION_BOMB_MAX_PIXELS && file_size < DECOMPRESSION_BOMB_MIN_FILE_SIZE
    {
        return Err(ThumbnailError::ImageExceedsSafeDimensionLimit);
    }
    Ok(())
}

/// Parses natural dimensions from an image header without decompressing pixel scanlines (PG-116 Section 3.2).
pub fn probe_image_dimensions_from_bytes(bytes: &[u8]) -> Result<(u32, u32), ThumbnailError> {
    // 1. PNG check: signature 8 bytes + IHDR chunk
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 {
            return Ok((w, h));
        }
    }

    // 2. JPEG check: SOI 0xFFD8, search for SOF markers (0xC0..=0xC3, 0xC5..=0xC7, etc.)
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut offset = 2;
        while offset + 4 <= bytes.len() {
            if bytes[offset] != 0xFF {
                offset += 1;
                continue;
            }
            let marker = bytes[offset + 1];
            if marker == 0xDA || marker == 0xD9 {
                break;
            }
            if marker == 0x00 || marker == 0xFF {
                offset += 1;
                continue;
            }
            let len = u16::from_be_bytes([bytes[offset + 2], bytes[offset + 3]]) as usize;
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
                && offset + 2 + len <= bytes.len()
                && len >= 7
            {
                let h = u16::from_be_bytes([bytes[offset + 5], bytes[offset + 6]]) as u32;
                let w = u16::from_be_bytes([bytes[offset + 7], bytes[offset + 8]]) as u32;
                if w > 0 && h > 0 {
                    return Ok((w, h));
                }
            }

            offset += 2 + len;
        }
    }

    // 3. BMP check: starts with 'BM'
    if bytes.len() >= 26 && &bytes[..2] == b"BM" {
        let w = u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let h_signed = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
        let h = h_signed.unsigned_abs();
        if w > 0 && h > 0 {
            return Ok((w, h));
        }
    }

    Err(ThumbnailError::InvalidHeader)
}

/// Parses EXIF orientation tag `0x0112` from image bytes (PG-116 Section 6).
///
/// Guaranteed zero-panic: returns `ExifOrientation::Normal` on missing, malformed,
/// or truncated headers.
pub fn extract_exif_orientation_from_bytes(bytes: &[u8]) -> ExifOrientation {
    if bytes.len() < 4 {
        return ExifOrientation::Normal;
    }

    // JPEG APP1 Exif check
    if bytes[0] == 0xFF && bytes[1] == 0xD8 {
        return parse_jpeg_exif(bytes);
    }

    // Direct TIFF header check
    if bytes.starts_with(b"II\x2A\x00") || bytes.starts_with(b"MM\x00\x2A") {
        return parse_tiff_exif(bytes);
    }

    ExifOrientation::Normal
}

fn parse_jpeg_exif(bytes: &[u8]) -> ExifOrientation {
    let mut offset = 2;
    while offset + 4 <= bytes.len() {
        if bytes[offset] != 0xFF {
            offset += 1;
            continue;
        }
        let marker = bytes[offset + 1];
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if marker == 0x00 || marker == 0xFF {
            offset += 1;
            continue;
        }
        let length = u16::from_be_bytes([bytes[offset + 2], bytes[offset + 3]]) as usize;
        if length < 2 {
            break;
        }
        if marker == 0xE1 {
            let end = (offset + 2 + length).min(bytes.len());
            if offset + 4 <= end {
                let app1_payload = &bytes[offset + 4..end];
                if app1_payload.len() >= 6 && &app1_payload[..6] == b"Exif\0\0" {
                    return parse_tiff_exif(&app1_payload[6..]);
                }
            }
        }
        offset += 2 + length;
    }
    ExifOrientation::Normal
}

fn parse_tiff_exif(bytes: &[u8]) -> ExifOrientation {
    if bytes.len() < 8 {
        return ExifOrientation::Normal;
    }
    let is_le = if &bytes[..4] == b"II\x2A\x00" {
        true
    } else if &bytes[..4] == b"MM\x00\x2A" {
        false
    } else {
        return ExifOrientation::Normal;
    };

    let ifd_offset = if is_le {
        u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize
    } else {
        u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize
    };

    if ifd_offset + 2 > bytes.len() {
        return ExifOrientation::Normal;
    }

    let num_entries = if is_le {
        u16::from_le_bytes([bytes[ifd_offset], bytes[ifd_offset + 1]]) as usize
    } else {
        u16::from_be_bytes([bytes[ifd_offset], bytes[ifd_offset + 1]]) as usize
    };

    let mut entry_offset = ifd_offset + 2;
    for _ in 0..num_entries {
        if entry_offset + 12 > bytes.len() {
            break;
        }
        let tag = if is_le {
            u16::from_le_bytes([bytes[entry_offset], bytes[entry_offset + 1]])
        } else {
            u16::from_be_bytes([bytes[entry_offset], bytes[entry_offset + 1]])
        };

        if tag == 0x0112 {
            let raw_val = if is_le {
                u16::from_le_bytes([bytes[entry_offset + 8], bytes[entry_offset + 9]])
            } else {
                u16::from_be_bytes([bytes[entry_offset + 8], bytes[entry_offset + 9]])
            };
            return ExifOrientation::from_tag(raw_val);
        }
        entry_offset += 12;
    }
    ExifOrientation::Normal
}

/// Probes the image file header for dimensions and EXIF orientation without decompressing scanlines.
pub fn probe_image_header(path: &Path) -> Result<ImageHeaderInfo, ThumbnailError> {
    let mut file = fs::File::open(path).map_err(|e| ThumbnailError::IoError(e.to_string()))?;
    let mut buffer = [0u8; 65536];
    let bytes_read = file
        .read(&mut buffer)
        .map_err(|e| ThumbnailError::IoError(e.to_string()))?;
    if bytes_read == 0 {
        return Err(ThumbnailError::InvalidHeader);
    }
    let slice = &buffer[..bytes_read];
    let (width, height) = probe_image_dimensions_from_bytes(slice)?;
    let orientation = extract_exif_orientation_from_bytes(slice);
    Ok(ImageHeaderInfo {
        width,
        height,
        orientation,
    })
}

/// Reads the EXIF orientation of an image file from its header, defaulting to `Normal`.
pub fn probe_image_orientation(path: &Path) -> ExifOrientation {
    let Ok(mut file) = fs::File::open(path) else {
        return ExifOrientation::Normal;
    };
    let mut buffer = [0u8; 65536];
    let Ok(bytes_read) = file.read(&mut buffer) else {
        return ExifOrientation::Normal;
    };
    extract_exif_orientation_from_bytes(&buffer[..bytes_read])
}

/// Applies geometric orientation transformation (rotate/flip) to an RGB raster (PG-116 Section 4.1).
pub fn transform_image_rgb(img: &image::RgbImage, orientation: ExifOrientation) -> image::RgbImage {
    if orientation == ExifOrientation::Normal {
        return img.clone();
    }
    let (w, h) = (img.width(), img.height());
    let (tw, th) = orientation.transform_dimensions(w, h);
    let mut out = image::RgbImage::new(tw, th);
    let transform = orientation.affine_transform(w, h);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = transform.apply(x, y);
            if dx < tw && dy < th {
                out.put_pixel(dx, dy, *img.get_pixel(x, y));
            }
        }
    }
    out
}

/// Applies geometric orientation transformation (rotate/flip) to an RGBA raster (PG-116 Section 4.1).
pub fn transform_image_rgba(
    img: &image::RgbaImage,
    orientation: ExifOrientation,
) -> image::RgbaImage {
    if orientation == ExifOrientation::Normal {
        return img.clone();
    }
    let (w, h) = (img.width(), img.height());
    let (tw, th) = orientation.transform_dimensions(w, h);
    let mut out = image::RgbaImage::new(tw, th);
    let transform = orientation.affine_transform(w, h);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = transform.apply(x, y);
            if dx < tw && dy < th {
                out.put_pixel(dx, dy, *img.get_pixel(x, y));
            }
        }
    }
    out
}

/// Applies EXIF orientation transformation to a `DynamicImage`.
pub fn apply_orientation(
    image: image::DynamicImage,
    orientation: ExifOrientation,
) -> image::DynamicImage {
    if orientation == ExifOrientation::Normal {
        return image;
    }
    let rgba = image.to_rgba8();
    let transformed = transform_image_rgba(&rgba, orientation);
    image::DynamicImage::ImageRgba8(transformed)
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
    produce_thumbnail_with_options(photo, cache, cancel, &ThumbnailOptions::default())
}

/// Produces (or reuses) one thumbnail synchronously with explicit `ThumbnailOptions` (PG-116 Section 4.1).
pub fn produce_thumbnail_with_options(
    photo: &Photo,
    cache: &ThumbnailCache,
    cancel: &TaskToken,
    options: &ThumbnailOptions,
) -> ThumbOutcome {
    if cancel.is_cancelled() {
        return ThumbOutcome::Cancelled;
    }
    if let Some(path) = cache.lookup(photo) {
        return ThumbOutcome::Ready(path);
    }

    let source = photo.id.path();

    // Check safe decode bounds and decompression bomb heuristics
    if let Ok(metadata) = fs::metadata(&source) {
        let file_size = metadata.len();
        if let Ok(header) = probe_image_header(&source) {
            let subsampling = SubsamplingFactor::from_dimensions(
                header.width,
                header.height,
                options.target_size,
            );
            if let Err(err) = validate_dimensions(
                header.width,
                header.height,
                file_size,
                options.max_decode_dimension,
            ) {
                return ThumbOutcome::Failed(format!("decode failed: {err}"));
            }
            if let Err(err) = validate_decode_memory_ceiling(
                header.width,
                header.height,
                subsampling,
                4,
                MAX_DOWNSCALED_DECODE_BUFFER_BYTES,
            ) {
                return ThumbOutcome::Failed(format!("decode failed: {err}"));
            }
        }
    }

    let decoded = match image::open(&source) {
        Ok(decoded) => decoded,
        Err(error) => return ThumbOutcome::Failed(format!("decode failed: {error}")),
    };
    if cancel.is_cancelled() {
        return ThumbOutcome::Cancelled;
    }

    let transformed = if options.preserve_exif_orientation {
        let orientation = probe_image_orientation(&source);
        apply_orientation(decoded, orientation)
    } else {
        decoded
    };

    let fitted = transformed.resize_to_fill(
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

/// Builds a synthetic JPEG bytestream simulating an image with specified dimensions and EXIF orientation tag (PG-116).
///
/// Generates a lightweight, valid JPEG header containing SOI, APP1 EXIF segment (Tag 0x0112),
/// and SOF0 frame header with (width, height), without decompressing scanlines or inflating RAM.
pub fn create_simulated_large_jpeg(
    width: u32,
    height: u32,
    orientation: ExifOrientation,
) -> Vec<u8> {
    let mut tiff = Vec::new();
    // TIFF Little Endian header
    tiff.extend_from_slice(b"II\x2A\x00");
    // Offset to IFD0 = 8
    tiff.extend_from_slice(&8u32.to_le_bytes());
    // Number of directory entries = 1
    tiff.extend_from_slice(&1u16.to_le_bytes());
    // Entry: tag 0x0112 (Orientation), type 3 (SHORT), count 1, value orientation
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&orientation.tag().to_le_bytes());
    tiff.extend_from_slice(&[0u8, 0u8]); // padding for 4-byte value field
                                         // Next IFD offset = 0
    tiff.extend_from_slice(&0u32.to_le_bytes());

    let mut jpeg = Vec::new();
    jpeg.extend_from_slice(&[0xFF, 0xD8]); // SOI

    // APP1 EXIF segment
    jpeg.extend_from_slice(&[0xFF, 0xE1]);
    let app1_len = (2 + 6 + tiff.len()) as u16;
    jpeg.extend_from_slice(&app1_len.to_be_bytes());
    jpeg.extend_from_slice(b"Exif\0\0");
    jpeg.extend_from_slice(&tiff);

    // SOF0 segment
    jpeg.extend_from_slice(&[0xFF, 0xC0]);
    let sof_len = (2 + 1 + 2 + 2 + 1) as u16; // 8 bytes
    jpeg.extend_from_slice(&sof_len.to_be_bytes());
    jpeg.push(8); // 8-bit precision
    let clamped_h = height.min(65535) as u16;
    let clamped_w = width.min(65535) as u16;
    jpeg.extend_from_slice(&clamped_h.to_be_bytes());
    jpeg.extend_from_slice(&clamped_w.to_be_bytes());
    jpeg.push(3); // 3 components (YCbCr)

    jpeg.extend_from_slice(&[0xFF, 0xD9]); // EOI
    jpeg
}

/// Writes a synthetic JPEG fixture representing a large simulated image to disk (PG-116).
pub fn write_simulated_large_jpeg(
    path: &Path,
    width: u32,
    height: u32,
    orientation: ExifOrientation,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = create_simulated_large_jpeg(width, height, orientation);
    fs::write(path, bytes)
}

/// Builds a synthetic PNG bytestream header simulating specified dimensions (PG-116).
pub fn create_simulated_large_png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    bytes.extend_from_slice(&[0, 0, 0, 0]); // CRC placeholder
    bytes
}

/// Writes a synthetic PNG fixture representing a large simulated image header to disk (PG-116).
pub fn write_simulated_large_png(path: &Path, width: u32, height: u32) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = create_simulated_large_png(width, height);
    fs::write(path, bytes)
}

/// Creates a simulated JPEG file padded to a specific byte length (useful for decompression bomb testing).
pub fn create_simulated_large_jpeg_with_size(
    width: u32,
    height: u32,
    orientation: ExifOrientation,
    target_file_size: usize,
) -> Vec<u8> {
    let mut bytes = create_simulated_large_jpeg(width, height, orientation);
    while bytes.len() < target_file_size {
        let eoi_pos = bytes.len() - 2;
        let needed = target_file_size - bytes.len();
        let chunk_data = (needed.saturating_sub(4)).clamp(1, 65530);
        let segment_len = (chunk_data + 2) as u16;
        let mut com = Vec::with_capacity(segment_len as usize + 2);
        com.extend_from_slice(&[0xFF, 0xFE]); // COM marker
        com.extend_from_slice(&segment_len.to_be_bytes());
        com.resize(segment_len as usize + 2, 0xAA);
        bytes.splice(eoi_pos..eoi_pos, com);
    }
    bytes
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
    proxy: UiProxy,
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
            proxy,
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
        if let Err(err) = self
            .proxy
            .finish_lossless(&self.signal, THUMB_WORKER_TIMEOUT)
        {
            eprintln!("thumbnail pool failed to post finish: {err:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(test_standalone))]
    use native_gui::backend::mock::MockBackend;
    #[cfg(not(test_standalone))]
    use native_gui::Ui;
    use std::time::{Duration, Instant};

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
                    "native-gui-thumbs-{tag}-{module_tag}-{}-{seq}",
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

    fn temp_root(tag: &str) -> TempDir {
        TempDir::new(tag)
    }

    #[test]
    fn temp_root_isolates_concurrent_and_twin_module_dirs() {
        // B-1686 regression: concurrent callers (and twin module mounts such as
        // `photo_gallery` vs `showcase_utils::photo_gallery` inside
        // `gui_photo_gallery`) must never collide on PID-only temp paths, and
        // each guard must clean up its directory on drop.
        let module_tag = module_path!().replace("::", "-");
        let paths: Vec<PathBuf> = {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    thread::spawn(|| {
                        (0..4)
                            .map(|_| {
                                let dir = temp_root("b1686");
                                assert!(dir.path().is_dir(), "temp dir created on disk");
                                let name = dir
                                    .path()
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .expect("utf-8 temp dir name")
                                    .to_owned();
                                (dir, name)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();

            let mut guards = Vec::new();
            let mut seen = HashSet::new();
            for handle in handles {
                for (dir, name) in handle.join().expect("thread join") {
                    assert!(
                        name.contains(&module_tag),
                        "temp dir name {name} must carry module path tag {module_tag}"
                    );
                    assert!(
                        seen.insert(dir.path().to_path_buf()),
                        "duplicate temp dir allocated: {}",
                        dir.path().display()
                    );
                    guards.push(dir);
                }
            }
            seen.into_iter().collect()
        };

        for path in paths {
            assert!(
                !path.exists(),
                "RAII drop should remove isolated temp dir {}",
                path.display()
            );
        }
    }

    fn photo_at(path: &Path, size: u64, modified: Option<u64>) -> Photo {
        Photo::from_parts(path, size, modified)
    }

    fn token_and_proxy() -> (UiProxy, TaskToken) {
        #[cfg(not(test_standalone))]
        {
            let mut ui = Ui::new(MockBackend::default());
            let proxy = ui.task_proxy();
            let token = proxy.start_task();
            (proxy, token)
        }
        #[cfg(test_standalone)]
        {
            let proxy = UiProxy::new();
            let token = proxy.start_task();
            (proxy, token)
        }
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
        let cache = ThumbnailCache::new(root.path());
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
    }

    #[test]
    fn pipeline_produces_a_cover_cropped_jpeg() {
        let root = temp_root("produce");
        let source = root.path().join("wide.png");
        write_fixture_png(&source, 640, 100).expect("fixture");
        let photo = photo_at(&source, fs::metadata(&source).expect("meta").len(), Some(7));
        let cache = ThumbnailCache::new(root.path().join("cache"));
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
    }

    #[test]
    fn cancellation_stops_before_decoding() {
        let root = temp_root("cancel");
        let cache = ThumbnailCache::new(root.path());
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
        let cache = ThumbnailCache::new(root.path().join("cache"));
        let missing = photo_at(&root.path().join("missing.jpg"), 1, Some(1));
        let (_proxy, cancel) = token_and_proxy();
        match produce_thumbnail(&missing, &cache, &cancel) {
            ThumbOutcome::Failed(message) => {
                assert!(message.starts_with("decode failed:"), "{message}");
            }
            other => panic!("expected a contained failure, got {other:?}"),
        }

        // A corrupt file fails without poisoning the cache.
        let corrupt = root.path().join("corrupt.jpg");
        fs::write(&corrupt, b"not an image").expect("write");
        let photo = photo_at(&corrupt, 12, Some(1));
        assert!(matches!(
            produce_thumbnail(&photo, &cache, &cancel),
            ThumbOutcome::Failed(_)
        ));
        assert!(cache.lookup(&photo).is_none());
    }

    #[test]
    fn pool_coalesces_duplicate_requests() {
        let root = temp_root("coalesce");
        let cache = ThumbnailCache::new(root.path());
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
        let cache = ThumbnailCache::new(root.path());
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
    fn first_generation_drains_as_fresh_after_the_adoption_call() {
        // B-473 regression: the shell adopts generation 1 before its first
        // render; if the pool is not told, every startup result is discarded
        // as stale and the grid stays hidden while the status line counts the
        // photos (the pool starts at generation 0).
        let root = temp_root("first-generation");
        let source = root.path().join("a.png");
        write_fixture_png(&source, 64, 64).expect("fixture");
        let cache = ThumbnailCache::new(root.path().join("cache"));
        let (proxy, cancel) = token_and_proxy();
        let pool = ThumbnailPool::start(cache, 2, proxy, cancel);
        pool.set_generation(1);
        let photo = photo_at(&source, fs::metadata(&source).expect("meta").len(), Some(3));

        assert!(pool.submit(&photo, 1));
        let deadline = Instant::now() + Duration::from_secs(5);
        while pool.completed() == 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let fresh = pool.fresh_results();
        assert_eq!(fresh.len(), 1, "the first-generation result is fresh");
        assert_eq!(fresh[0].id, photo.id);
        assert!(matches!(fresh[0].outcome, ThumbOutcome::Ready(_)));
        pool.shutdown();
    }

    #[test]
    fn pool_produces_results_with_bounded_workers() {
        let root = temp_root("workers");
        let source = root.path().join("a.png");
        write_fixture_png(&source, 200, 200).expect("fixture");
        let cache = ThumbnailCache::new(root.path().join("cache"));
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
    }

    fn create_test_image(width: u32, height: u32) -> image::RgbImage {
        let mut img = image::RgbImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                img.put_pixel(x, y, image::Rgb([x as u8, y as u8, 42]));
            }
        }
        img
    }

    fn create_jpeg_with_exif(orientation: u16) -> Vec<u8> {
        let mut tiff = Vec::new();
        // TIFF Little Endian header
        tiff.extend_from_slice(b"II\x2A\x00");
        // Offset to IFD0 = 8
        tiff.extend_from_slice(&8u32.to_le_bytes());
        // Number of directory entries = 1
        tiff.extend_from_slice(&1u16.to_le_bytes());
        // Entry: tag 0x0112 (Orientation), type 3 (SHORT), count 1, value orientation
        tiff.extend_from_slice(&0x0112u16.to_le_bytes());
        tiff.extend_from_slice(&3u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&orientation.to_le_bytes());
        tiff.extend_from_slice(&[0u8, 0u8]); // padding for 4-byte value field
                                             // Next IFD offset = 0
        tiff.extend_from_slice(&0u32.to_le_bytes());

        let mut jpeg = Vec::new();
        jpeg.extend_from_slice(&[0xFF, 0xD8]); // SOI
        jpeg.extend_from_slice(&[0xFF, 0xE1]); // APP1
        let app1_len = (2 + 6 + tiff.len()) as u16;
        jpeg.extend_from_slice(&app1_len.to_be_bytes());
        jpeg.extend_from_slice(b"Exif\0\0");
        jpeg.extend_from_slice(&tiff);
        jpeg.extend_from_slice(&[0xFF, 0xD9]); // EOI
        jpeg
    }

    fn create_png_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        bytes
    }

    fn create_jpeg_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0xFF, 0xD8]); // SOI
        bytes.extend_from_slice(&[0xFF, 0xC0]); // SOF0
        let len = (2 + 1 + 2 + 2 + 1) as u16; // 8 bytes
        bytes.extend_from_slice(&len.to_be_bytes());
        bytes.push(8); // precision
        bytes.extend_from_slice(&(height as u16).to_be_bytes());
        bytes.extend_from_slice(&(width as u16).to_be_bytes());
        bytes.push(3); // components
        bytes.extend_from_slice(&[0xFF, 0xD9]); // EOI
        bytes
    }

    #[test]
    fn pg116_001_tag1_normal_orientation() {
        let orient = ExifOrientation::Normal;
        assert_eq!(orient.tag(), 1);
        assert!(!orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (4, 3));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: 1,
                m12: 0,
                m21: 0,
                m22: 1
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (4, 3));
        for y in 0..3 {
            for x in 0..4 {
                assert_eq!(
                    transformed.get_pixel(x, y),
                    src.get_pixel(x, y),
                    "pixel at ({x}, {y}) matches source"
                );
            }
        }
    }

    #[test]
    fn pg116_002_tag2_flip_horizontal() {
        let orient = ExifOrientation::FlipHorizontal;
        assert_eq!(orient.tag(), 2);
        assert!(!orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (4, 3));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: -1,
                m12: 0,
                m21: 0,
                m22: 1
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (4, 3));
        for y in 0..3 {
            for x in 0..4 {
                let target_x = 4 - 1 - x;
                assert_eq!(
                    transformed.get_pixel(target_x, y),
                    src.get_pixel(x, y),
                    "pixel ({x}, {y}) maps to (W - 1 - x, y)"
                );
            }
        }
    }

    #[test]
    fn pg116_003_tag3_rotate180() {
        let orient = ExifOrientation::Rotate180;
        assert_eq!(orient.tag(), 3);
        assert!(!orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (4, 3));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: -1,
                m12: 0,
                m21: 0,
                m22: -1
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (4, 3));
        for y in 0..3 {
            for x in 0..4 {
                let target_x = 4 - 1 - x;
                let target_y = 3 - 1 - y;
                assert_eq!(
                    transformed.get_pixel(target_x, target_y),
                    src.get_pixel(x, y),
                    "pixel ({x}, {y}) maps to (W - 1 - x, H - 1 - y)"
                );
            }
        }
    }

    #[test]
    fn pg116_004_tag4_flip_vertical() {
        let orient = ExifOrientation::FlipVertical;
        assert_eq!(orient.tag(), 4);
        assert!(!orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (4, 3));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: 1,
                m12: 0,
                m21: 0,
                m22: -1
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (4, 3));
        for y in 0..3 {
            for x in 0..4 {
                let target_y = 3 - 1 - y;
                assert_eq!(
                    transformed.get_pixel(x, target_y),
                    src.get_pixel(x, y),
                    "pixel ({x}, {y}) maps to (x, H - 1 - y)"
                );
            }
        }
    }

    #[test]
    fn pg116_005_tag5_transpose() {
        let orient = ExifOrientation::Transpose;
        assert_eq!(orient.tag(), 5);
        assert!(orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (3, 4));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: 0,
                m12: 1,
                m21: 1,
                m22: 0
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (3, 4));
        for y in 0..3 {
            for x in 0..4 {
                assert_eq!(
                    transformed.get_pixel(y, x),
                    src.get_pixel(x, y),
                    "pixel ({x}, {y}) maps to (y, x)"
                );
            }
        }
    }

    #[test]
    fn pg116_006_tag6_rotate90_cw() {
        let orient = ExifOrientation::Rotate90Cw;
        assert_eq!(orient.tag(), 6);
        assert!(orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (3, 4));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: 0,
                m12: -1,
                m21: 1,
                m22: 0
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (3, 4));
        for y in 0..3 {
            for x in 0..4 {
                let target_x = 3 - 1 - y;
                let target_y = x;
                assert_eq!(
                    transformed.get_pixel(target_x, target_y),
                    src.get_pixel(x, y),
                    "pixel ({x}, {y}) maps to (H - 1 - y, x)"
                );
            }
        }
    }

    #[test]
    fn pg116_007_tag7_transverse() {
        let orient = ExifOrientation::Transverse;
        assert_eq!(orient.tag(), 7);
        assert!(orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (3, 4));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: 0,
                m12: -1,
                m21: -1,
                m22: 0
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (3, 4));
        for y in 0..3 {
            for x in 0..4 {
                let target_x = 3 - 1 - y;
                let target_y = 4 - 1 - x;
                assert_eq!(
                    transformed.get_pixel(target_x, target_y),
                    src.get_pixel(x, y),
                    "pixel ({x}, {y}) maps to (H - 1 - y, W - 1 - x)"
                );
            }
        }
    }

    #[test]
    fn pg116_008_tag8_rotate270_cw() {
        let orient = ExifOrientation::Rotate270Cw;
        assert_eq!(orient.tag(), 8);
        assert!(orient.transposes_axes());
        assert_eq!(orient.transform_dimensions(4, 3), (3, 4));
        assert_eq!(
            orient.matrix_operator(),
            Matrix2x2 {
                m11: 0,
                m12: 1,
                m21: -1,
                m22: 0
            }
        );

        let src = create_test_image(4, 3);
        let transformed = transform_image_rgb(&src, orient);
        assert_eq!((transformed.width(), transformed.height()), (3, 4));
        for y in 0..3 {
            for x in 0..4 {
                let target_x = y;
                let target_y = 4 - 1 - x;
                assert_eq!(
                    transformed.get_pixel(target_x, target_y),
                    src.get_pixel(x, y),
                    "pixel ({x}, {y}) maps to (y, W - 1 - x)"
                );
            }
        }
    }

    #[test]
    fn pg116_009_header_only_dimension_extraction() {
        let png_bytes = create_png_header(1920, 1080);
        let dims_png = probe_image_dimensions_from_bytes(&png_bytes).expect("probe PNG dimensions");
        assert_eq!(dims_png, (1920, 1080));

        let jpeg_bytes = create_jpeg_header(1280, 720);
        let dims_jpeg =
            probe_image_dimensions_from_bytes(&jpeg_bytes).expect("probe JPEG dimensions");
        assert_eq!(dims_jpeg, (1280, 720));
    }

    #[test]
    fn pg116_010_downscale_on_load_memory_cap() {
        let factor = compute_subsampling_factor(6000, 4000, 256);
        assert_eq!(
            factor, 8,
            "sub-sampling factor for 6000x4000 to target 256 is 8"
        );

        let downscaled_w = 6000 / factor;
        let downscaled_h = 4000 / factor;
        assert_eq!((downscaled_w, downscaled_h), (750, 500));

        let uncompressed_bytes = (downscaled_w as u64) * (downscaled_h as u64) * 4;
        assert!(
            uncompressed_bytes <= 16 * 1024 * 1024,
            "allocated buffer {} bytes is bounded within 16 MB",
            uncompressed_bytes
        );
    }

    #[test]
    fn pg116_011_decompression_bomb_rejection() {
        let result = validate_dimensions(100000, 100000, 50 * 1024, HARD_DIMENSION_CEILING);
        assert_eq!(result, Err(ThumbnailError::ImageExceedsSafeDimensionLimit));
    }

    #[test]
    fn pg116_012_orientation_aware_cache_key_separation() {
        let path = Path::new("/photos/sunset.jpg");
        let key1 = ThumbnailCacheKey::generate(path, 4096, 12345, 1);
        let key6 = ThumbnailCacheKey::generate(path, 4096, 12345, 6);
        assert_ne!(
            key1, key6,
            "orientation 1 vs 6 must yield distinct ThumbnailCacheKeys"
        );

        let fnv1 = cache_key_with_orientation(path, 12345, 4096, ExifOrientation::Normal);
        let fnv6 = cache_key_with_orientation(path, 12345, 4096, ExifOrientation::Rotate90Cw);
        assert_ne!(
            fnv1, fnv6,
            "orientation Normal vs Rotate90Cw must yield distinct FNV-1a keys"
        );
    }

    #[test]
    fn pg116_013_missing_exif_header_fallback() {
        let png = create_png_header(100, 100);
        let orient = extract_exif_orientation_from_bytes(&png);
        assert_eq!(
            orient,
            ExifOrientation::Normal,
            "format without EXIF defaults to Tag 1"
        );
    }

    #[test]
    fn pg116_014_malformed_exif_tag_tolerance() {
        assert_eq!(ExifOrientation::from_tag(0), ExifOrientation::Normal);
        assert_eq!(ExifOrientation::from_tag(9), ExifOrientation::Normal);
        assert_eq!(ExifOrientation::from_tag(99), ExifOrientation::Normal);
        assert_eq!(ExifOrientation::from_tag(65535), ExifOrientation::Normal);

        let jpeg_tag99 = create_jpeg_with_exif(99);
        let orient = extract_exif_orientation_from_bytes(&jpeg_tag99);
        assert_eq!(
            orient,
            ExifOrientation::Normal,
            "unmapped tag falls back to Tag 1"
        );
    }

    #[test]
    fn pg116_015_truncated_file_safety() {
        let jpeg = create_jpeg_with_exif(6);
        // Truncate in the middle of the EXIF block
        let truncated = &jpeg[..jpeg.len().saturating_sub(15)];
        let orient = extract_exif_orientation_from_bytes(truncated);
        assert_eq!(
            orient,
            ExifOrientation::Normal,
            "truncated EXIF defaults to Normal"
        );

        let corrupt_header = b"\xFF\xD8\xC0\x00\x02";
        let dim_result = probe_image_dimensions_from_bytes(corrupt_header);
        assert!(matches!(dim_result, Err(ThumbnailError::InvalidHeader)));
    }

    #[test]
    fn b618_subsampling_factor_enum_s_in_1_2_4_8() {
        // Factors 1, 2, 4, 8
        assert_eq!(SubsamplingFactor::One.factor(), 1);
        assert_eq!(SubsamplingFactor::Two.factor(), 2);
        assert_eq!(SubsamplingFactor::Four.factor(), 4);
        assert_eq!(SubsamplingFactor::Eight.factor(), 8);

        // Memory reduction multipliers
        assert_eq!(SubsamplingFactor::One.memory_reduction_factor(), 1);
        assert_eq!(SubsamplingFactor::Two.memory_reduction_factor(), 4);
        assert_eq!(SubsamplingFactor::Four.memory_reduction_factor(), 16);
        assert_eq!(SubsamplingFactor::Eight.memory_reduction_factor(), 64);

        // Ratios
        assert_eq!(SubsamplingFactor::One.ratio(), 1.0);
        assert_eq!(SubsamplingFactor::Two.ratio(), 0.5);
        assert_eq!(SubsamplingFactor::Four.ratio(), 0.25);
        assert_eq!(SubsamplingFactor::Eight.ratio(), 0.125);

        // from_factor clamping
        assert_eq!(SubsamplingFactor::from_factor(1), SubsamplingFactor::One);
        assert_eq!(SubsamplingFactor::from_factor(2), SubsamplingFactor::Two);
        assert_eq!(SubsamplingFactor::from_factor(3), SubsamplingFactor::Two);
        assert_eq!(SubsamplingFactor::from_factor(4), SubsamplingFactor::Four);
        assert_eq!(SubsamplingFactor::from_factor(7), SubsamplingFactor::Four);
        assert_eq!(SubsamplingFactor::from_factor(8), SubsamplingFactor::Eight);
        assert_eq!(SubsamplingFactor::from_factor(16), SubsamplingFactor::Eight);
        assert_eq!(SubsamplingFactor::from_factor(64), SubsamplingFactor::Eight);

        // Dimension scaling
        assert_eq!(
            SubsamplingFactor::Eight.scale_dimensions(6000, 4000),
            (750, 500)
        );
        assert_eq!(
            SubsamplingFactor::Four.scale_dimensions(6000, 4000),
            (1500, 1000)
        );
        assert_eq!(
            SubsamplingFactor::Two.scale_dimensions(6000, 4000),
            (3000, 2000)
        );
        assert_eq!(
            SubsamplingFactor::One.scale_dimensions(6000, 4000),
            (6000, 4000)
        );

        // Subsampling predicate
        assert!(!SubsamplingFactor::One.is_subsampled());
        assert!(SubsamplingFactor::Two.is_subsampled());
        assert!(SubsamplingFactor::Four.is_subsampled());
        assert!(SubsamplingFactor::Eight.is_subsampled());
    }

    #[test]
    fn b618_memory_ceiling_limits_and_buffer_bounds() {
        // Constants verification per PG-116
        assert_eq!(MAX_BUFFER_ALLOCATION_BYTES, 32 * 1024 * 1024);
        assert_eq!(MAX_DOWNSCALED_DECODE_BUFFER_BYTES, 16 * 1024 * 1024);
        assert_eq!(HARD_DIMENSION_CEILING, 8192);

        // 6000x4000 full resolution RGBA8 is ~96 MB (exceeds 32 MB and 16 MB limits)
        let uncompressed_6k = checked_buffer_size(6000, 4000, 4).expect("size");
        assert_eq!(uncompressed_6k, 96_000_000);
        assert!(uncompressed_6k > MAX_BUFFER_ALLOCATION_BYTES);

        // With SubsamplingFactor::Eight (1/8 DCT downscale):
        // Downscaled is 750x500 RGBA8 = 1.5 MB (safely bounded under 16 MB)
        let s8 = SubsamplingFactor::Eight;
        let buf_s8 = s8.required_buffer_size(6000, 4000, 4).expect("size");
        assert_eq!(buf_s8, 750 * 500 * 4);
        assert_eq!(buf_s8, 1_500_000);
        assert!(buf_s8 < MAX_DOWNSCALED_DECODE_BUFFER_BYTES);
        assert!(s8.is_within_ceiling(6000, 4000, 4, MAX_DOWNSCALED_DECODE_BUFFER_BYTES));

        // Validation helper returns Ok with downscaled buffer size
        let val_ok = validate_decode_memory_ceiling(
            6000,
            4000,
            SubsamplingFactor::Eight,
            4,
            MAX_DOWNSCALED_DECODE_BUFFER_BYTES,
        );
        assert_eq!(val_ok, Ok(1_500_000));

        // Full resolution without subsampling fails memory ceiling
        let val_err = validate_decode_memory_ceiling(
            6000,
            4000,
            SubsamplingFactor::One,
            4,
            MAX_DOWNSCALED_DECODE_BUFFER_BYTES,
        );
        assert!(matches!(
            val_err,
            Err(ThumbnailError::MemoryCeilingExceeded(_))
        ));

        // Checked arithmetic overflow protection
        let overflow = checked_buffer_size(u32::MAX, u32::MAX, 4);
        assert_eq!(overflow, None);
    }

    #[test]
    fn b618_orientation_cover_crop_bounds_all_8_tags() {
        // Source 6000x4000, target thumbnail 320x240 (aspect ratio 4:3)
        // Tag 1 (Normal): visual is 6000x4000 (aspect 3:2 = 1.5).
        // Since 1.5 > 1.333, width is cropped: 4000 * 320 / 240 = 5333.
        // x offset is (6000 - 5333) / 2 = 333, y = 0.
        let bounds_t1 = CoverCropBounds::compute(6000, 4000, ExifOrientation::Normal, 320, 240);
        assert_eq!(bounds_t1.visual_dimensions, (6000, 4000));
        assert_eq!(bounds_t1.visual_crop, CropRect::new(333, 0, 5333, 4000));
        assert_eq!(bounds_t1.source_crop, CropRect::new(333, 0, 5333, 4000));
        assert_eq!(bounds_t1.subsampling, SubsamplingFactor::Eight);

        // Tag 6 (Rotate 90 CW): visual dimensions are swapped to 4000x6000 (portrait, aspect 0.667).
        // Since 0.667 < 1.333, height is cropped: 4000 * 240 / 320 = 3000.
        // y offset is (6000 - 3000) / 2 = 1500, x = 0.
        let bounds_t6 = CoverCropBounds::compute(6000, 4000, ExifOrientation::Rotate90Cw, 320, 240);
        assert_eq!(bounds_t6.visual_dimensions, (4000, 6000));
        assert_eq!(bounds_t6.visual_crop, CropRect::new(0, 1500, 4000, 3000));
        // Source crop is mapped back into raw 6000x4000 buffer:
        // Visual (0..4000, 1500..4500) -> Source x in [1500, 4499], y in [0, 3999]
        assert_eq!(bounds_t6.source_crop.x, 1500);
        assert_eq!(bounds_t6.source_crop.y, 0);
        assert_eq!(bounds_t6.source_crop.width, 3000);
        assert_eq!(bounds_t6.source_crop.height, 4000);

        // Tag 8 (Rotate 270 CW): visual is also 4000x6000, cropped to height 3000.
        let bounds_t8 =
            CoverCropBounds::compute(6000, 4000, ExifOrientation::Rotate270Cw, 320, 240);
        assert_eq!(bounds_t8.visual_crop, CropRect::new(0, 1500, 4000, 3000));
        assert_eq!(bounds_t8.source_crop.width, 3000);
        assert_eq!(bounds_t8.source_crop.height, 4000);

        // Tag 3 (Rotate 180): visual is 6000x4000, width cropped to 5333.
        let bounds_t3 = CoverCropBounds::compute(6000, 4000, ExifOrientation::Rotate180, 320, 240);
        assert_eq!(bounds_t3.visual_crop, CropRect::new(333, 0, 5333, 4000));
        assert_eq!(bounds_t3.source_crop.width, 5333);
        assert_eq!(bounds_t3.source_crop.height, 4000);

        // Verify all 8 tags compute valid within-bounds crop rectangles
        let all_tags = [
            ExifOrientation::Normal,
            ExifOrientation::FlipHorizontal,
            ExifOrientation::Rotate180,
            ExifOrientation::FlipVertical,
            ExifOrientation::Transpose,
            ExifOrientation::Rotate90Cw,
            ExifOrientation::Transverse,
            ExifOrientation::Rotate270Cw,
        ];

        for orient in all_tags {
            let b = CoverCropBounds::compute(6000, 4000, orient, 320, 240);
            assert!(b.visual_crop.right() <= b.visual_dimensions.0);
            assert!(b.visual_crop.bottom() <= b.visual_dimensions.1);
            assert!(b.source_crop.right() <= 6000);
            assert!(b.source_crop.bottom() <= 4000);
            assert!(b.source_crop.area() > 0);
        }
    }

    #[test]
    fn b618_inverse_transform_roundtrip_all_orientations() {
        let (w, h) = (600, 400);
        let all_tags = [
            ExifOrientation::Normal,
            ExifOrientation::FlipHorizontal,
            ExifOrientation::Rotate180,
            ExifOrientation::FlipVertical,
            ExifOrientation::Transpose,
            ExifOrientation::Rotate90Cw,
            ExifOrientation::Transverse,
            ExifOrientation::Rotate270Cw,
        ];

        let sample_points = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1), (123, 234)];

        for orient in all_tags {
            for (sx, sy) in sample_points {
                let (vx, vy) = orient.transform_coordinate(sx, sy, w, h);
                let (rx, ry) = orient.inverse_transform_coordinate(vx, vy, w, h);
                assert_eq!(
                    (rx, ry),
                    (sx, sy),
                    "Orientation {:?} failed roundtrip for ({sx}, {sy}) -> ({vx}, {vy}) -> ({rx}, {ry})",
                    orient
                );
            }
        }
    }

    #[test]
    fn b618_fixture_test_generator_simulated_large_images() {
        let root = temp_root("fixture-gen");

        // 1. Generate simulated 8192x8192 JPEG with Orientation Tag 6
        let jpeg_path = root.path().join("simulated_8k_tag6.jpg");
        write_simulated_large_jpeg(&jpeg_path, 8192, 8192, ExifOrientation::Rotate90Cw)
            .expect("write simulated jpeg");

        assert!(jpeg_path.exists());
        let meta = fs::metadata(&jpeg_path).expect("metadata");
        assert!(
            meta.len() < 1024,
            "simulated JPEG file is lightweight (< 1 KB)"
        );

        // Probe header
        let header = probe_image_header(&jpeg_path).expect("probe simulated jpeg");
        assert_eq!(header.width, 8192);
        assert_eq!(header.height, 8192);
        assert_eq!(header.orientation, ExifOrientation::Rotate90Cw);

        // 2. Generate simulated PNG
        let png_path = root.path().join("simulated_6k.png");
        write_simulated_large_png(&png_path, 6000, 4000).expect("write simulated png");
        let png_dims = probe_image_dimensions_from_bytes(&fs::read(&png_path).expect("read"))
            .expect("probe png dims");
        assert_eq!(png_dims, (6000, 4000));

        // 3. Decompression bomb threshold testing:
        // Huge dimensions (60,000 x 60,000) with small file (< 100 KB) is rejected
        let small_bomb_bytes = create_simulated_large_jpeg(60000, 60000, ExifOrientation::Normal);
        assert!(small_bomb_bytes.len() < (DECOMPRESSION_BOMB_MIN_FILE_SIZE as usize));
        let bomb_val = validate_dimensions(60000, 60000, small_bomb_bytes.len() as u64, 100000);
        assert_eq!(
            bomb_val,
            Err(ThumbnailError::ImageExceedsSafeDimensionLimit)
        );

        // Padded file >= 100 KB with safe dimensions passes
        let padded_safe =
            create_simulated_large_jpeg_with_size(4000, 3000, ExifOrientation::Normal, 120 * 1024);
        assert!(padded_safe.len() >= 100 * 1024);
        let safe_val = validate_dimensions(4000, 3000, padded_safe.len() as u64, 8192);
        assert_eq!(safe_val, Ok(()));
    }

    #[test]
    fn b618_subsampled_cover_crop_execution() {
        let bounds = CoverCropBounds::compute(6000, 4000, ExifOrientation::Normal, 320, 240);
        assert_eq!(bounds.subsampling, SubsamplingFactor::Eight);

        let sub_source = bounds.subsampled_source_crop();
        assert_eq!(sub_source.x, 333 / 8);
        assert_eq!(sub_source.y, 0);
        assert_eq!(sub_source.width, 5333 / 8);
        assert_eq!(sub_source.height, 4000 / 8);

        let est_bytes = bounds.estimated_source_crop_buffer_bytes(4);
        assert!(est_bytes <= MAX_DOWNSCALED_DECODE_BUFFER_BYTES);
    }
}
