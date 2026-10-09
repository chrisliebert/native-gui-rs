# CAP-022 contract: typed image codec coverage (SVG decode and beyond)

- **Backlog row:** B-175 (CAP-022), lane L4 (cap-contracts-b) of the 2026-09-25 wave-5 dispatch.
- **Status:** **design contract landed 2026-09-25 - implementation NOT started.** This document
  is the acceptance contract an implementation row must satisfy. Names introduced in section 3
  do not exist in `src/` yet unless section 2 lists them as shipped.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`svg`/`drawing` rows; summary row at
  line 108, detail row at 187, program note at 57/74), `docs/design/canvas-api-rfc.md`
  (sections 8, 11, 12, 13, superseding PA-101a note), `docs/prds/prd-paint-app.md` (codec
  constraints: lines 55, 85, 104, 222-224, 425, 492, 501), `Cargo.toml` (dev-dependency
  `image` 0.25 with png/jpeg/gif/bmp/webp; "the library itself stays codec-free"), `crates/native-gui-core/src/widgets.rs`
  (`WidgetKind::Image`, `CanvasPrimitive::Image { source: String }`, `CanvasSurface`),
  `crates/native-gui-core/src/ui.rs` (`set_image_source`/`set_image_fit`, `set_canvas_scene`/`set_canvas_surface`),
  `crates/native-gui-core/src/artprov.rs` (`StockIcon` RGBA raster + `resample_rgba*`; "until typed image resources
  accept pixels directly"), `crates/native-gui-gtk/src/lib.rs` (`gdk::Texture::from_filename`;
  `UnsupportedWidget("canvas_image")`), `crates/native-gui-win32/src/lib.rs` (GDI+
  `GdipCreateBitmapFromFile` `decode_image`; `UnsupportedWidget("canvas_image")`),
  `crates/native-gui-cocoa/src/lib.rs` (`NSImage initWithContentsOfFile:`; `draw_canvas_surface`),
  `apps/native-gui-examples/examples/common/paint_core.rs` (`image::load_from_memory`, `PngEncoder`),
  `docs/decisions/cap-009-drag-mime-preview-contract.md` (`ImageResourceId`),
  `docs/decisions/cap-010-motion-timers-animated-images.md` (decode typed-gated to this row),
  `docs/backlog.md` (B-121, B-125, B-128, B-131, B-175, B-272).

## 1. Problem statement

The library has **no typed image codec surface at all**: `WidgetKind::Image` takes a path
string and every backend re-interprets it with its native loader; retained Canvas scenes
reference images as path strings (`CanvasPrimitive::Image { rect, source }`) and GTK/Win32
refuse them outright (`UnsupportedWidget("canvas_image")`). The only in-memory raster input
is `CanvasSurface` (PA-101a, B-272), and the only place formats are actually decoded today is
**example-level** code (`apps/native-gui-examples/examples/common/paint_core.rs` via the `image` dev-dependency).

Two contract siblings are already waiting on this row:

- **B-125 (DRAW-007)** defines typed Canvas resources with "in-memory RGBA and encoded
  PNG/JPEG sources" and defers extra formats/save/transform coverage here;
- **CAP-010/B-576** ships animated-image semantics with **decode typed-gated until a provider
  (B-175 coordination)**;
- **cap-009 section 3.4** mints `ImageResourceId` for drag previews and defers encoded decode
  to "B-125's codec work - B-175 for extra formats".

The row's acceptance criteria are explicit: **SVG decode** plus additional raster
format/save/transform coverage for typed image resources, extending B-125 (currently
PNG/JPEG decode), with **raster fallback rules for SVG-dependent scenes**, **coordinated with
vector export (B-128)**, delivered as a **bounded provider with capability reporting and
deterministic fixtures** - and the audit's summary line adds: *"Closes the svg decode gap
without a bespoke renderer."*

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Widget image loading | `WidgetKind::Image` + `Ui::set_image_source(path)` + `set_image_fit(ImageFit)`; per-backend native decode: GTK `gdk::Texture::from_filename`, Win32 GDI+ `GdipCreateBitmapFromFile` (`decode_image`), Cocoa `NSImage initWithContentsOfFile:` | `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` |
| In-memory raster | `CanvasSurface` (immutable RGBA8, `Arc<Vec<u8>>`, validated, cheap to clone) composited beneath a canvas scene on **all four backends** (GTK/Win32/Cocoa/Mock) | `crates/native-gui-core/src/widgets.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*`, B-272 |
| Scene images | `CanvasPrimitive::Image { rect, source: String }` - **path-based**; GTK and Win32 refuse scenes containing images (`UnsupportedWidget("canvas_image")`), Cocoa replays them from the path | `crates/native-gui-core/src/widgets.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` |
| Typed resources | Not shipped. `ImageResourceId` is designed in cap-009 (`Ui::load_image_resource`), B-125 owns the Canvas identity (`CanvasImageId`), CAP-010 wraps frames; all three defer codecs here | `docs/decisions/cap-009-*.md`, `docs/decisions/cap-010-*.md`, `docs/backlog.md` |
| Art provider | `StockIcon` RGBA8 rasters + box-filter resampling (`resample_rgba`, `resample_rgba_centered`); its module doc records the wait for "typed image resources accept[ing] pixels directly" | `crates/native-gui-core/src/artprov.rs` |
| Example-level codecs | Dev-dependency `image` 0.25 (png/jpeg/gif/bmp/webp, default features off); paint engine decodes via `image::load_from_memory` and encodes PNG via `PngEncoder`; photo-gallery thumbnail cache encodes PNG the same way. PRD constraint: *"Example-level only; never library code"* / *"No new runtime dependencies"* | `Cargo.toml`, `apps/native-gui-examples/examples/common/paint_core.rs`, `apps/native-gui-examples/examples/common/photo_gallery/thumbs.rs`, `docs/prds/prd-paint-app.md` |
| Export/vector | B-128 owns offscreen RGBA targets, deterministic PNG export, capability-gated SVG/PDF vector export, print adapters, and raster fallback for unsupported vector commands - **not shipped** | `docs/backlog.md` B-128 |
| Reference rasterizer | B-121 compares `tiny-skia` vs `raqote` behind a two-week prototype gate (canvas RFC section 12); not landed | `docs/backlog.md` B-121, `docs/design/canvas-api-rfc.md` |
| Capability precedents | `ThemeCapabilities`/`ArtCapabilities`/`DisplayCapabilities` (defaults `none()`), `GuiError::UnsupportedCapability(String)` | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/error.rs` |
| Build-graph constraints | Default features empty; no C-compiling dependencies in the default/cross-target graphs (B-452 moved Criterion behind `bench`; `ureq` runs TLS-free); Cocoa lanes cross-compile from Windows/Linux | `Cargo.toml`, `AGENTS.md` |

**Gap summary:** no encoded-decode API for typed resources, no SVG decode anywhere (GTK's
`gdk-pixbuf` may rasterize SVG only when librsvg happens to be installed - never a portable
guarantee), no encode/save surface for resources, no EXIF/transform coverage, no capability
report for formats, no deterministic fixture set, and no documented raster-fallback rule for
SVG-dependent scenes or exports. The paint app proves the demand: it already ships its own
decode/encode stack because the library offers none.

## 3. Contract vocabulary (proposed - validated at implementation)

### 3.1 Shared identity and data model

One resource identity, reconciled with B-125/cap-009 (the cap-009 section 3.4 rule: never two
image identities). This contract extends `ImageData` with the encoded variant and adds the
codec/transform surface **around** the identity:

```rust
pub enum ImageFormat { Png, Jpeg, Gif, Bmp, WebP, Svg, Tiff }   // Tiff probe-gated

pub enum ImageData {
    Rgba { width: u32, height: u32, pixels: Vec<u8> },          // always available, no codec
    Encoded { bytes: Vec<u8>, format: Option<ImageFormat> },    // decoded via the provider
}

pub struct DecodeOptions {
    pub apply_exif_orientation: bool,        // default true (JPEG/TIFF)
    pub raster_size: Option<(u32, u32)>,     // SVG: explicit rasterization target; ignored for raster formats
}

pub struct EncodeOptions {
    pub format: EncodeFormat,                // Png | Jpeg | Bmp
    pub jpeg_quality: Option<u8>,            // 1..=100, JPEG only
    pub background: Option<Rgba>,            // JPEG with alpha: required explicit composite colour
}

pub enum ImageTransform { Rotate90, Rotate180, Rotate270, FlipHorizontal, FlipVertical }
```

Ui additions (design level; `ImageResourceId` is the cap-009/B-125 name pending the single
identity reconciliation):

```rust
// Ui::load_image_resource(&ImageData, &DecodeOptions) -> GuiResult<ImageResourceId>
// Ui::encode_image_resource(id, &EncodeOptions) -> GuiResult<Vec<u8>>
// Ui::transform_image_resource(id, ImageTransform) -> GuiResult<ImageResourceId>   // new immutable resource
// Ui::release_image_resource(id) -> GuiResult<()>
// Ui::image_codec_capabilities() -> ImageCodecCapabilities
```

Normative semantics:

1. **The RGBA path never needs a codec.** `ImageData::Rgba` loads on every lane (the
   PA-101a surface already proves the display path); the provider is required only for
   `Encoded`.
2. **Decode happens once, at load.** Encoded bytes are decoded (and EXIF orientation
   applied, when enabled) when the resource is minted; the stored resource is RGBA. No
   re-decode per paint, no lazy decode (B-125's decode-once rule). A load that cannot decode
   fails with the typed error shape of section 4.4 - never a placeholder resource.
3. **Transforms are immutable**: `transform_image_resource` returns a **new** resource; the
   source is unchanged (the scene/resource discipline of every other Canvas type).
4. **Encode is transport-free**: `encode_image_resource` returns bytes; writing files stays
   app-side (the paint app writes paths itself).
5. **All calls are UI-thread calls.** Decoding a large image synchronously can be slow; apps
   decode off-thread by calling the same provider themselves, or accept the cost - the
   contract deliberately adds **no worker-facing codec channel** (B-149's rule: workers hold
   no `Ui`). A bounded off-thread decode helper is a possible follow-up, not v0.

### 3.2 Provider model (bounded, feature-gated, pure Rust)

```text
substrate (always):  in-memory RGBA  ->  resources, surfaces, artprov rasters
provider  (feature): raster decode: `image` 0.25 (same crate/version as the dev graph)
                     SVG decode:    `resvg` (rasterizes to RGBA; no runtime vector path)
```

- **Decision: the canonical provider is a compile-time feature (probe name
  `image-codecs`), OFF by default.** The default library graph stays codec-free (the PRD's
  "never library code" rule holds for the default build), the cross-target lanes stay free
  of C-compiling dependencies (B-452 constraint), and adopters who do not need codecs pay
  nothing. With the feature on, the library owns decode/encode deterministically on every
  backend instead of leaning on OS loaders.
- **Pure-Rust requirement** is a hard gate: the provider crates must build on the
  `aarch64-apple-darwin` cross lanes from Windows/Linux hosts (no `cc`, no system libraries).
  The implementation row verifies with the existing cross-check lanes before the feature can
  be considered shippable.
- **License review is a gate.** The implementation row must record the exact license set of
  every provider crate and confirm distribution compatibility with the project's MIT
  license; any copyleft-class dependency (e.g. MPL-family) must be explicitly accepted or
  the provider swapped before landing. No assumption is made here.
- **`gdk-pixbuf`/WIC/Image-I/O stay out of the loop** as provider candidates: platform
  decoders give different format sets per OS (no determinism, no capability honesty) and the
  SVG case is exactly where they fail (GDI+ and `NSImage` have no SVG decode; GTK only if
  librsvg is installed). They keep serving the `WidgetKind::Image` path, which is unchanged.
- **No bespoke renderer**: SVG is rasterized by the provider at load; the library never
  grows an SVG engine or a runtime vector path for images.

### 3.3 Format coverage (v0 targets)

| Format | Decode | Encode | Notes |
|---|---|---|---|
| PNG | required | required | alpha preserved; the export baseline (B-128's deterministic PNG) |
| JPEG | required | gated (`encode_jpeg`) | EXIF orientation applied by default; lossy encode needs `jpeg_quality` |
| GIF | probe target | - | **first frame only** in v0; animation belongs to CAP-010/B-576 |
| BMP | probe target | gated (`encode_bmp`) | common in icon/art workflows |
| WebP | probe target | - | first frame only (animated WebP); lossy+lossless decode |
| SVG | probe target | - | rasterized at load (section 3.4) |
| TIFF | gated (`decode_tiff`) | - | probe; kept honest either way |

A `probe target` becomes a required capability flag only when its provider path builds and
its fixture tests pass; until then the flag is false and the load refuses with its identifier.

### 3.4 SVG semantics and raster fallback rules (row acceptance-critical)

1. **Rasterization target**: an explicit `DecodeOptions::raster_size` wins; otherwise the
   document's intrinsic size in px (`width`/`height`), falling back to the `viewBox` size
   interpreted at 96 logical DPI (the project-wide unit rule). The chosen pixel size is
   recorded on the resource (B-125's DPI-variant vocabulary) and used by every consumer,
   including export.
2. **No runtime re-render**: a loaded SVG resource is a raster; upscaling beyond its
   rasterization size uses the normal sampling rules (B-125) and is visibly soft. Apps that
   need another size re-load the SVG with a larger `raster_size` (a re-rasterize-in-place API
   is a bounded follow-up, section 8). SVG rasterization is capped by the decode pixel cap
   (4.4) - an enormous target is refused, not allocated.
3. **Text in SVG** is rendered through the provider's font database (system fonts); the
   result is therefore **not deterministically fixtureable**. Deterministic fixtures are
   text-free documents; the capability note must state that text-in-SVG output varies with
   installed fonts (apps needing determinism convert text to paths).
4. **On-screen fallback (SVG-dependent scenes):** the decoded raster displays through the
   existing RGBA paths. Where B-125's scene-level image display has landed, the resource is
   used inside the scene; until then - and wherever a lane still refuses scene images with
   `UnsupportedWidget("canvas_image")` (GTK and Win32 today) - the supported fallback is the
   PA-101a `CanvasSurface` overlay, which works on all four backends. A scene that references
   an SVG whose resource could not be created must be **refused at set time** (never drawn
   with a missing image).
5. **Export fallback (B-128 coordination):** a scene exported to PNG (or any raster target)
   embeds the SVG resource **as its rasterized form** at the recorded pixel size; the export
   metadata carries the DPI the raster was produced at. If the exporter cannot obtain a
   raster (no provider on the exporting build), it must **refuse the export with
   `image_svg`** rather than omit the image silently. Embedding the original SVG bytes in
   vector exports is **out of v0** and stays an open coordination item with B-128 (section 8).
6. **Unsupported vector commands** inside an SVG are the provider's rasterization business
   (its documented support level), not the scene's vector-command fallback - B-128's own
   raster-fallback rule for unsupported *scene* commands is unchanged.

## 4. Capability reporting, limits, and errors

### 4.1 Capability report

```rust
pub struct ImageCodecCapabilities {       // defaults all-false (::none())
    pub provider: bool,                   // a decode provider is compiled in
    pub decode_png: bool, decode_jpeg: bool, decode_gif: bool,
    pub decode_bmp: bool, decode_webp: bool, decode_svg: bool, decode_tiff: bool,
    pub encode_png: bool, encode_jpeg: bool, encode_bmp: bool,
    pub exif_orientation: bool,
    pub transform_rotate: bool, transform_flip: bool,
    pub first_frame_only: bool,           // true for animated formats in v0 (honesty flag)
}
```

`Ui::image_codec_capabilities()` mirrors the backend method (`ImageCodecCapabilities::none()`
default), following the theme/display/art precedent. Because the provider is compiled into
the library, the flags are **identical across backends of one build**; per-backend rows in
section 5 are about *display* of decoded resources, not decoding.

### 4.2 Typed gates and identifiers

| Identifier | Refused operation |
|---|---|
| `image_decode` | `ImageData::Encoded` on a build without the provider feature |
| `image_decode_png` / `_jpeg` / `_gif` / `_bmp` / `_webp` / `_tiff` | a format whose provider path is absent or unproven |
| `image_svg` | SVG decode without `decode_svg`; export that cannot obtain an SVG raster (rule 3.4.5) |
| `image_encode_png` / `_jpeg` / `_bmp` | encode without the corresponding flag |
| `image_encode_alpha` | JPEG encode of pixels with transparency and no explicit `background` |
| `image_too_large` | decoded/rasterized pixel count above the documented cap |
| `image_transform_rotate` / `image_transform_flip` | transform without the corresponding flag |

### 4.3 Deterministic fixtures (row acceptance-critical)

- Fixtures are **generated at test time** wherever possible: the existing dev-dependency
  `image` (png/jpeg/gif/bmp/webp) generates encoded bytes, then the provider decodes them -
  lossless formats assert **byte-exact RGBA round-trips** (encode -> decode -> compare);
  lossy JPEG asserts dimension/metadata plus a tolerance comparison, never a byte hash.
- SVG fixtures are inline strings (text-free: shapes, gradients, transforms) with a golden
  RGBA checksum per rasterization size; malformed documents cover the error path.
- Malformed/truncated bytes for every supported format produce the typed decode error, leave
  no resource behind, and never panic; a dimension-bomb fixture (declared huge canvas)
  exercises `image_too_large` before allocation.
- Mock tests run **both ways**: default features (gates refuse with identifiers) and the
  provider feature enabled (real decode of the same fixtures), so CI proves the honest
  fallback without requiring the feature everywhere.

### 4.4 Limits and error shape

- **`MAX_DECODE_PIXELS`** (probe: 100 MP; the paint app's 12 MP requirement sits far below)
  is a documented constant; decode/rasterization above it refuses with `image_too_large`
  before allocating. The cap is part of the capability note.
- Malformed or unsupported input produces a stable typed error (probe:
  `GuiError::Backend("image decode failed: {format}: {detail}")`; a dedicated variant may be
  added at implementation if the family justifies it). **Never a blank resource, never a
  silent fallback to a placeholder.**

## 5. Per-backend support matrix (targets, not evidence)

Decoding/encoding is provider-level (backend-independent); this matrix is about **what each
lane must evidence** for decoded resources to be considered supported.

| Surface | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| RGBA resource load (no codec) | T (recorded fixture) | T | T | T (compile lane; runtime Mac-gated) |
| encoded decode (feature on) | T (real fixtures) | T (shared code) | T (shared code) | T (shared code) |
| decoded resource displayed on a canvas | T | T (PA-101a surface path) | T (Cairo surface path) | T (`draw_canvas_surface`; runtime Mac-gated) |
| resource inside a scene image (B-125 surface) | T | depends on B-125 landing (`canvas_image` refused today) | depends on B-125 (`canvas_image` refused today) | path-based replay today; resource form with B-125 |
| SVG raster via PA-101a overlay fallback | T | T | T | T (runtime Mac-gated) |
| encode PNG -> bytes | T | shared code | shared code | shared code |

Evidence rules: Mock tests cover the whole model on both feature settings; the shared provider
needs no per-lane runtime evidence for *decoding*, but each lane proves one decoded resource
**rendering** (Win32 runtime screenshot/read-back evidence; GTK under Xvfb; Cocoa compile
evidence here plus Mac runtime on the Mac lanes). A format flag is raised only when its
fixture tests pass in CI with the feature enabled.

## 6. Honesty rules and error contract

1. **No silent approximation.** No decode, no encode, no transform, no rasterization happens
   without its capability flag; every refusal is the typed identifier above at call time. A
   missing provider never produces a placeholder image.
2. **Default graph stays codec-free.** `cargo test`/`cargo check --examples` with default
   features must not compile any provider crate; the feature is additive and documented.
3. **No new OS loader dependencies.** Platform decoders keep serving only the existing
   `WidgetKind::Image` path; typed resources never silently fall back to an OS loader whose
   format set differs per machine.
4. **Determinism.** Lossless round-trips are byte-exact; SVG fixtures are text-free; JPEG
   fidelity is asserted as tolerance, never as a hash. Fixtures do not depend on the host's
   fonts, codecs, or locale.
5. **Docs parity.** `docs/reference/widget-reference.md` gains an image-codec section and the
   capability table once implemented; the Canvas/book chapter updates ride the book-update
   skill when implementation lands (not by this design row).

## 7. Implementation plan (Mock first)

- **Phase 1 - vocabulary + RGBA path (no codec):** `ImageFormat`, `ImageData::Encoded`
  shape, `DecodeOptions`/`EncodeOptions`/`ImageTransform`, `ImageCodecCapabilities`; `Ui`
  methods with validation; Mock fixture (scripted decode results, forced refusals per flag);
  tests for every identifier in the default (codec-free) build. Exit: `cargo test` green,
  `Ui::image_codec_capabilities() == none()` under default features.
- **Phase 2 - raster provider feature:** `image-codecs` feature with the `image` crate;
  PNG/JPEG decode + PNG encode first (B-125's stated baseline), then GIF/BMP/WebP probes;
  fixtures and round-trip tests; cross-target build verification (no `cc`); license record.
- **Phase 3 - SVG:** `resvg` rasterization with `raster_size`/intrinsic-size rules,
  `image_too_large` cap, text-free golden fixtures, `decode_svg` flag; document font
  behaviour in the capability note.
- **Phase 4 - save/transform coverage:** JPEG encode (background rule), BMP encode probe,
  EXIF orientation (oriented JPEG fixture), rotate/flip transforms returning new resources.
- **Phase 5 - fallback + docs + examples:** B-128 export coordination implemented or
  explicitly deferred with the `image_svg` refusal in place; a headless walkthrough example
  pair exercising decode -> transform -> encode and an SVG-dependent scene fallback;
   `docs/reference/widget-reference.md` section; capture needs recorded for the capture lane (captures
  belong to that lane).

The Mock/default-feature phase is the merge gate for everything after it. The implementation
row should be filed by the scheduling owner (the B-161/B-573 precedent) and must sequence
**after or together with** the B-125 identity decision (section 8, item 1).

## 8. Acceptance criteria (traceable to B-175)

1. **SVG decode:** an SVG fixture rasterizes to RGBA at its intrinsic size and at an explicit
   `raster_size`; golden checksums pass; a build without the provider refuses with
   `image_svg`; no bespoke renderer exists in `src/`.
2. **Additional raster coverage:** PNG/JPEG (baseline) plus the probe formats that prove out
   decode with per-format flags; a format whose probe fails stays gated with its identifier;
   malformed bytes produce typed errors for every supported format.
3. **Save/transform coverage:** PNG encode round-trips byte-exactly; JPEG encode enforces the
   explicit-background rule (`image_encode_alpha`); EXIF-oriented JPEG normalizes with the
   flag on; rotate/flip return new resources with the source unchanged, gated per identifier.
4. **Raster fallback rules for SVG-dependent scenes:** on-screen display documented via the
   scene path (B-125, where landed) and the PA-101a overlay fallback (everywhere today);
   B-128 export embeds rasterized SVG at the recorded size/DPI or refuses with `image_svg` -
   never omits; original-bytes embedding recorded as deferred.
5. **Bounded provider + capability reporting:** the `image-codecs` feature is off by default,
   pure Rust, license-reviewed, cross-target verified; `ImageCodecCapabilities` is queryable;
   every identifier has a Mock refusal test; fixtures are deterministic per section 4.3.
6. **Determinism and limits:** lossless round-trips byte-exact; JPEG tolerance-based;
   `MAX_DECODE_PIXELS`/`image_too_large` covered by a fixture; no host-font/codec dependence
   in fixtures.

## 9. Boundaries (explicitly out of scope)

- **Animation** (GIF/WebP/APNG playback): CAP-010/B-576 own it; animated sources decode to
  frame 1 here, with `first_frame_only` reporting the truth. Frame decoding beyond frame 1 is
  B-576's provider coordination, not this contract's.
- **Runtime vector rendering**: no SVG engine at draw time; SVG is rasterized once at load.
  Vector *export* (SVG/PDF) stays B-128; embedding original SVG bytes in exports is deferred.
- **The `WidgetKind::Image` path loader** and `set_image_source`/`set_image_fit`: unchanged.
  Unifying widget loading onto the provider is explicitly not v0 (documented as a question
  only if adopters demand consistent formats between widgets and resources).
- **`CanvasPrimitive::Image { source: String }` migration** and scene-image display parity:
  B-125/B-131 own those; this contract only makes the resource side ready.
- **Art-provider adoption** (artprov `to_bmp`/raster hand-off): artprov already produces RGBA;
  switching its consumers to typed resources is a follow-up outside this contract.
- Color management/ICC, CMYK, RAW/HEIC/AVIF, print lifecycle (B-170), Vulkan texture upload,
  and `ResourceHandle` are all untouched.

## 10. Open questions and risks

1. **Identity reconciliation with B-125/cap-009** (one `ImageResourceId` vs `CanvasImageId` vs
   frame resources) must happen before Phase 2; this document deliberately names the
   capability layer without minting a second identity.
2. **Provider licensing** (exact license set of the SVG rasterizer and its tree) is a landing
   gate; if review rejects it, the fallback is a different pure-Rust rasterizer - the
   contract's capability/fallback structure is unaffected.
3. **Provider build weight**: the SVG stack is a sizable dependency tree; keep it behind the
   feature and measure compile-time impact on the cross lanes; if it proves impractical, SVG
   can be a sub-feature (`image-codecs-svg`) while raster coverage ships (the flags already
   separate them).
4. **Re-rasterization API** for SVG (same bytes, new size) is a bounded follow-up
   (`reload_image_resource`/`resize_image_resource`); v0 requires re-loading and documents the
   soft-upscale consequence.
5. **B-128 original-bytes embedding** for vector exports stays open; the refusal rule
   (`image_svg`, never omission) holds until it is decided.
6. **Off-thread decode helper**: large-image decode on the UI thread is accepted in v0; if the
   paint app's timing budget (PRD: 12 MP JPEG <= 2 s) is threatened on slower hosts, a bounded
   decode helper (provider function + `UiProxy` hand-off) is the follow-up - still no
   worker-side `Ui` access.
