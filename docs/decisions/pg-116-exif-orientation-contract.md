# Decision Contract: PG-116 EXIF Orientation-Aware Thumbnails and Decode-Size Limits

- **ID:** B-244 / PG-116
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L3 photo-gallery-exif
- **Scope:** `apps/native-gui-examples/examples/common/photo_gallery/pipeline.rs`, `apps/native-gui-examples/examples/common/photo_gallery/cache.rs`, `apps/native-gui-examples/examples/gui_photo_gallery.rs`, `apps/native-gui-examples/examples/mock_photo_gallery.rs`

---

## 1. Context and Problem Statement

Digital cameras and smartphones record images according to the physical orientation of the camera sensor array. Rather than rotating the raw pixel matrix during capture (which requires significant processing power and latency), cameras record a 16-bit integer orientation flag in the TIFF/EXIF metadata header (Tag `0x0112` / `Exif.Image.Orientation`).

In the v1.0 photo gallery (`docs/prds/prd-photo-gallery.md` GH-036…GH-049), thumbnail extraction Decodes raw raster buffers without interpreting EXIF orientation. This causes prominent visual defects:
1. Portrait photos captured on smartphones display sideways or upside-down.
2. Generating thumbnails from 50MP–100MP+ raw files decompresses gigabytes of pixel buffers into RAM, risking out-of-memory panics.
3. Thumbnail cache entries omit orientation metadata in their cache keys, preventing cache invalidation when orientation tags are amended.

This contract specifies the normative behavior for EXIF orientation parsing, the 8 standard transformation operations, decode-size memory bounding, cache key generation, and fault tolerance against malformed files.

---

## 2. The 8 EXIF Orientation Tags and Transformation Matrices

EXIF Tag `0x0112` defines 8 possible values describing the 0th row and 0th column of visual data:

| Tag | Visual Orientation | Geometric Transformation | Transpose Axes ($W \leftrightarrow H$)? | Matrix Operator $T$ |
|---|---|---|---|---|
| **1** | Top-Left | Normal (Identity) | No | $\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}$ |
| **2** | Top-Right | Flip Horizontal (Mirror X) | No | $\begin{pmatrix} -1 & 0 \\ 0 & 1 \end{pmatrix}$ |
| **3** | Bottom-Right | Rotate 180° | No | $\begin{pmatrix} -1 & 0 \\ 0 & -1 \end{pmatrix}$ |
| **4** | Bottom-Left | Flip Vertical (Mirror Y) | No | $\begin{pmatrix} 1 & 0 \\ 0 & -1 \end{pmatrix}$ |
| **5** | Left-Top | Transpose (Flip Horiz + Rotate 270° CW) | **Yes** | $\begin{pmatrix} 0 & 1 \\ 1 & 0 \end{pmatrix}$ |
| **6** | Right-Top | Rotate 90° CW | **Yes** | $\begin{pmatrix} 0 & -1 \\ 1 & 0 \end{pmatrix}$ |
| **7** | Right-Bottom | Transverse (Flip Horiz + Rotate 90° CW) | **Yes** | $\begin{pmatrix} 0 & -1 \\ -1 & 0 \end{pmatrix}$ |
| **8** | Left-Bottom | Rotate 270° CW (90° CCW) | **Yes** | $\begin{pmatrix} 0 & 1 \\ -1 & 0 \end{pmatrix}$ |

```
Tag 1: Normal       Tag 2: Flip Horiz   Tag 3: Rotate 180   Tag 4: Flip Vert
┌──────┐            ┌──────┐            ┌──────┐            ┌──────┐
│ F    │            │    F │            │      │            │      │
│      │            │      │            │      │            │      │
│      │            │      │            │    Ⅎ │            │ Ⅎ    │
└──────┘            └──────┘            └──────┘            └──────┘

Tag 5: Transpose    Tag 6: Rotate 90 CW Tag 7: Transverse   Tag 8: Rotate 270 CW
┌─────────┐         ┌─────────┐         ┌─────────┐         ┌─────────┐
│ ┌────── │         │         │         │         │         │ ──────┐ │
│ │       │         │ ┌────── │         │ ──────┐ │         │       │ │
│         │         │ │       │         │       │ │         │         │
└─────────┘         └─────────┘         └─────────┘         └─────────┘
```

---

## 3. Decode-Size Bounds and Downscale-on-Load Architecture

### 3.1 The Memory Blowup Hazard

A modern 64-megapixel raw capture $(9600 \times 6400)$ requires:
$$9600 \times 6400 \times 4 \text{ bytes (RGBA8)} \approx 245.76 \text{ MB uncompressed}$$
Decoding a single batch of 20 photos concurrently would consume $\approx 4.9 \text{ GB}$ of RAM, crashing 32-bit processes and exhausting host memory on resource-constrained systems.

### 3.2 Downscale-on-Load Pipeline

To prevent full-buffer decompression:
1. **Header-Only Probe:** The thumbnail decoder first parses only the image file header (e.g. JPEG `SOF0` / PNG `IHDR` / WebP `VP8X`) to extract natural dimensions $(W_{\text{src}}, H_{\text{src}})$ and EXIF orientation without decompressing scanlines.
2. **Sub-Sampling Ratio:** The thumbnail target dimension is typically $D_{\text{thumb}} = 256$ pixels. The decoder computes integer power-of-two sub-sampling factor $S$:
   $$S = \max\left(1, 2^{\lfloor \log_2(\min(W_{\text{src}}, H_{\text{src}}) / D_{\text{thumb}}) \rfloor}\right)$$
   For JPEG, the Discrete Cosine Transform (DCT) decoder decodes directly at $1/2$, $1/4$, or $1/8$ scale in the frequency domain, cutting memory consumption by up to $64\times$.
3. **Hard Dimension Ceiling:** An absolute decode ceiling of $8192 \times 8192$ is enforced. Any image exceeding this bound without sub-sampling support returns `Err(ThumbnailError::ImageExceedsSafeDimensionLimit)`.

---

## 4. Orientation-Aware Thumbnail Pipeline Integration

### 4.1 Processing Sequence

The thumbnail pipeline executes operations in strict sequence:

```
[ Image File on Disk ]
          │
          ▼
1. Fast Header Probe ──> Extract (W_src, H_src) & Orientation Tag (1..8)
          │
          ▼
2. Compute Downscale Factor S (e.g. 1/8 DCT decode)
          │
          ▼
3. Decode Sub-Sampled Raster (Memory bounded to < 16 MB)
          │
          ▼
4. Apply Geometric Transformation (Rotate / Flip per Tag 1..8)
          │
          ▼
5. Final High-Quality Box Resample to 256x256 Contain Box
          │
          ▼
6. Encode to Cache Buffer (RGBA8 or PNG)
```

Applying the transformation *after* downscale-on-load ensures that rotation/transpose operations occur on small rasters ($256 \times 256$ to $1024 \times 1024$), taking microseconds instead of tens of milliseconds.

---

## 5. Cache Key Generation with Orientation Identity

### 5.1 Cache Invalidation Hazard

If the user changes an image's orientation tag via photo metadata tools, or if two images have identical timestamps and paths, the cache key must differentiate the orientation.

### 5.2 Cache Key Hashing Function

The thumbnail cache key is generated using a 64-bit cryptographic or Murmur3/XXH3 hash over four distinct inputs:

$$\text{CacheKey} = \text{Hash64}\Big(\text{Path} \,\|\, \text{FileSizeBytes} \,\|\, \text{MTimeSeconds} \,\|\, \text{OrientationTag}\Big)$$

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThumbnailCacheKey {
    pub hash: u64,
}

impl ThumbnailCacheKey {
    pub fn generate(path: &Path, size_bytes: u64, mtime: u64, orientation: u16) -> Self {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        path.to_string_lossy().hash(&mut hasher);
        size_bytes.hash(&mut hasher);
        mtime.hash(&mut hasher);
        orientation.hash(&mut hasher);
        Self { hash: hasher.finish() }
    }
}
```

If orientation is altered from `1` to `6`, the cache key changes, automatically triggering regeneration.

---

## 6. Corrupt and Missing Metadata Fault Tolerance

Real-world photo libraries contain corrupt, incomplete, and non-compliant EXIF blocks. The pipeline enforces zero-panic resilience:

1. **Missing EXIF Block:** If an image format does not contain EXIF (e.g. standard PNG or basic BMP), orientation defaults to `1` (Identity).
2. **Truncated EXIF Header:** If the file cuts off inside the EXIF IFD table, parsing terminates gracefully without panic, defaulting to `1`.
3. **Invalid Tag Value:** If Tag `0x0112` contains an unmapped value (e.g. `0`, `9`, or `65535`), the decoder logs a warning and treats the value as `1`.
4. **Zero-Byte / Non-Image File:** Returns `Err(ThumbnailError::InvalidHeader)` without crashing the background worker pool.

---

## 7. Cross-Platform Parity and Performance Budgets

| Platform | EXIF Parser Engine | Transform Implementation | Performance Target (Per 24MP JPEG) |
|---|---|---|---|
| **Win32** | Windows Imaging Component (WIC) / `kamadak-exif` | WIC `IWICBitmapFlipRotator` / pure Rust | $< 18\text{ ms}$ |
| **Linux (GTK4)** | `gdk-pixbuf` orientation / `kamadak-exif` | In-memory pixel transpose | $< 22\text{ ms}$ |
| **macOS (Cocoa)** | ImageIO `kCGImageSourceCreateThumbnailAtIndex` | CoreGraphics automatic orientation | $< 12\text{ ms}$ |
| **Mock Backend** | Synthetic test headers with tags 1..8 | Deterministic pattern permutation | $< 1\text{ ms}$ |

---

## 8. Security and Resource Containment

1. **Decompression Bomb Containment:** Image dimensions claiming $> 100,000,000$ pixels with a file size under $100\text{ KB}$ are flagged as potential decompression bombs and rejected before allocation.
2. **Buffer Allocation Bounds:** The maximum buffer allocated for any single thumbnail generation step is capped at $32\text{ MB}$.
3. **Arithmetic Overflow Prevention:** All coordinate transpose computations $(x, y) \to (y, x)$ and stride calculations use checked integer arithmetic (`checked_mul`, `checked_add`).

---

## 9. Public API Additions and Settings Schema

```rust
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
            max_decode_dimension: 8192,
            quality_fast: false,
        }
    }
}
```

---

## 10. Conformance Test Suite

The following 15 normative test scenarios define compliance with PG-116:

- **`PG116-001` (Tag 1 Normal Orientation):** An image with EXIF Tag 1 produces an unrotated, unflipped thumbnail matching the source pixel grid.
- **`PG116-002` (Tag 2 Flip Horizontal):** Pixel at $(x, y)$ in source maps to $(W - 1 - x, y)$ in the resulting thumbnail.
- **`PG116-003` (Tag 3 Rotate 180):** Pixel at $(x, y)$ maps to $(W - 1 - x, H - 1 - y)$.
- **`PG116-004` (Tag 4 Flip Vertical):** Pixel at $(x, y)$ maps to $(x, H - 1 - y)$.
- **`PG116-005` (Tag 5 Transpose):** Pixel at $(x, y)$ maps to $(y, x)$; thumbnail width equals source height and thumbnail height equals source width.
- **`PG116-006` (Tag 6 Rotate 90 CW):** Pixel at $(x, y)$ maps to $(H - 1 - y, x)$; aspect ratio swaps from landscape to portrait.
- **`PG116-007` (Tag 7 Transverse):** Pixel at $(x, y)$ maps to $(H - 1 - y, W - 1 - x)$; aspect ratio swaps.
- **`PG116-008` (Tag 8 Rotate 270 CW):** Pixel at $(x, y)$ maps to $(y, W - 1 - x)$; aspect ratio swaps.
- **`PG116-009` (Header-Only Dimension Extraction):** Querying image dimensions extracts $(W, H)$ without allocating the full uncompressed frame.
- **`PG116-010` (Downscale-on-Load Memory Cap):** Decoding a $6000 \times 4000$ image with target thumbnail size 256 allocates no buffer larger than 16 MB.
- **`PG116-011` (Decompression Bomb Rejection):** An image header declaring $100000 \times 100000$ pixels fails with `ImageExceedsSafeDimensionLimit`.
- **`PG116-012` (Orientation-Aware Cache Key Separation):** Two requests for the same path and timestamp but with orientation 1 vs orientation 6 produce distinct cache keys.
- **`PG116-013` (Missing EXIF Header Fallback):** An image with no EXIF metadata successfully decodes with default orientation 1.
- **`PG116-014` (Malformed EXIF Tag Tolerance):** An image with orientation tag `99` logs a warning and falls back to orientation 1 without panic.
- **`PG116-015` (Truncated File Safety):** Supplying a file truncated mid-EXIF block returns `Err` cleanly without panic.
