# High-DPI displays

Many screens pack far more pixels into each inch than older monitors did.
Laptops, 4K monitors, phones and Retina Macs all do this. If an app drew
everything with the same number of pixels it uses on an old screen, the text
and buttons would come out tiny. So the operating system asks every app to
draw bigger, using more pixels for the same thing. That is display scaling,
and this guide covers how Native GUI handles it on each platform and what
you need to do in your own app.

## The idea in one minute

Think of a pixel as a single tile in a mosaic. A 100% screen uses big tiles.
A 200% screen uses tiles half as wide, so it needs four tiles to cover the
area one big tile covered before. The picture is the same size on the wall,
just with finer detail.

Native GUI lets you describe your app in **logical pixels**: the size things
would be on a 100% screen. The library turns those into **device pixels**,
the real dots on the panel:

| Display scale | Also called | Device pixels per logical pixel |
|---|---|---|
| 100% | 96 DPI | 1 |
| 125% | 120 DPI | 1.25 |
| 150% | 144 DPI | 1.5 |
| 200% | 192 DPI, "Retina", "2x" | 2 |

A button you size as 120 x 32 is 120 x 32 device pixels at 100% and
240 x 64 at 200%. It covers about the same part of the screen either way; it
just looks sharper on the denser screen.

The crops below come from the Controls Lab example on Windows. Each one shows
the same part of the window at 100%, 150% and 200%. On the real screens they
take up the same physical space; here they are shown pixel for pixel, so the
denser ones look bigger.

![Controls Lab at 100%, 150% and 200%: the same area uses more pixels as the scale goes up](../images/dpi/windows-same-area-100-150-200.png)

## What your app needs to do

Mostly nothing, as long as you stick to logical pixels.

- **Sizes, positions, gaps and padding.** Pass logical values to `set_size`,
  `set_position`, `set_min_size`, gaps and padding. Do not multiply by the
  scale yourself; the backend already does it, so you would scale twice.
- **Events.** `WindowResized`, `SplitPaneMoved` and pointer events
  (`PointerDown`, `PointerMove`, `PointerUp`) all arrive in logical pixels,
  so you can compare them directly with the sizes you set.
- **Icons.** Stock icons (`IconRole` on buttons and toolbars) are drawn for
  the scale of the window they sit in, including in-between scales such as
  150%. If you rasterize stock icons yourself, use
  `render_stock_icon_for_scale` and `stock_icon_edge_for_scale`.
- **Canvas scenes.** Draw `CanvasScene` primitives in logical coordinates.
  Each backend scales them, so lines and text stay crisp.
- **Canvas surfaces and other bitmaps.** A `CanvasSurface` is a grid of
  pixels. It has no extra detail to give, so on a 150% or 200% screen it is
  stretched to its logical size and looks a little soft, just like a small
  photo blown up. If you need it sharp, render it with more pixels and listen
  for display changes (next point).
- **Display changes.** When a window moves to a monitor with a different
  scale, or the user changes the scale while your app is running, you get
  `UiEvent::DisplayChanged` with the new `DisplayInfo`, whose `scale_factor`
  tells you the new scale. Re-render anything you cached at a fixed pixel
  size. `Ui::displays()` lists the scale of every connected screen.

## How each platform handles it

### Windows

Native GUI apps are Per-Monitor DPI aware (version 2), so Windows does not
stretch them as a blurry bitmap. Instead the backend does the work:

- Every size, position, gap and padding you give in logical pixels is
  multiplied by the window's scale before it reaches Windows, and sizes
  reported back are divided by it.
- Fonts are created for the DPI of the window they are in, not the DPI the
  machine had when you signed in, so they stay right after a scale change.
- Stock icons are rasterized at the window's scale: 16 logical pixels become
  24 device pixels at 150% and 32 at 200%.
- Canvas scenes and surfaces paint through a scale transform, so the drawing
  fills the canvas and lines up with pointer positions.
- When the scale changes, either in Settings or by dragging the window to
  another monitor, the window takes the new size Windows suggests, rebuilds
  its fonts, icons and toolbars, lays itself out again and repaints. Your app
  also gets `DisplayChanged`.

Here is the same window at 150% before and after the backend learned to scale
its layout. Before, only the text grew, so everything was squeezed into a
window sized for 100%:

![Controls Lab at 150%: before, the window kept its 100% size and the bigger text was cramped; after, window and layout grow with the text](../images/dpi/windows-150-before-after.png)

Icons and the spin boxes in the Drawing Board toolbar, at 150%:

![Drawing Board toolbar at 150%: before, icons stayed at 16 pixels and spin-box digits used a small bitmap font; after, 24 pixel icons and the normal UI font](../images/dpi/windows-150-icons-before-after.png)

### Linux (GTK 4)

GTK already works in logical pixels and draws text, icons and canvas scenes
at the monitor's scale, so the backend mostly passes things through. When
GTK reports that a window's scale changed (for example after moving it to
another monitor), the backend sends `DisplayChanged`.

How much choice you get depends on the session:

- On X11, GTK scales by whole numbers only: 1x or 2x, set with `GDK_SCALE`.
- On Wayland, fractional scales such as 125% or 150% come from the
  compositor's display settings.
- GTK 4 ignores the old `GDK_DPI_SCALE` text-only setting. Use the desktop's
  text scaling setting instead.

![GTK toolbar at scale 1 (enlarged for comparison) and at scale 2: the scale 2 icons and text are drawn with real detail](../images/dpi/gtk-scale-1-vs-2.png)

### macOS

macOS measures everything in points, which match Native GUI's logical pixels.
On a Retina screen each point is 2 x 2 device pixels, and AppKit draws text,
controls and canvas scenes at that resolution by itself. The Metal canvas
sets its layer scale and drawable size from the window's
`backingScaleFactor`, so the GPU renders at full resolution. Changes of
screen are reported as `DisplayChanged`.

The macOS pictures in the [screenshot gallery](../screenshot-gallery.md) are
Retina captures: the Controls Lab window is 960 points wide, and its picture
is 1920 pixels wide.

### Web

In the browser, CSS pixels are the logical pixels, and
`window.devicePixelRatio` is the scale. HTML controls and text are scaled by
the browser. The one thing the browser cannot do on its own is give a
`<canvas>` more pixels, so the web backend sizes each scene canvas's pixel
buffer as its CSS size times the device pixel ratio and scales the drawing to
match. Canvas surfaces keep one buffer pixel per surface pixel and are
stretched by the browser.

![Canvas in a browser at 2x: before, the canvas was stretched and blurry; after, it is drawn at 2x and sharp](../images/dpi/web-canvas-2x-before-after.png)

### Terminal

The terminal backend draws in character cells, so display scaling does not
apply; the terminal's own font size decides how big things look.

## How to test

Check at least 100%, 150% and 200%. 125% is worth a look too, because odd
scales are where rounding shows up.

**Windows.** Open Settings, then System, then Display, and change *Scale*.
Try it with your app already open as well as starting fresh, and drag the
window between monitors with different scales if you have two. To capture
screenshots at the current scale without touching the gallery, run
`scripts/capture_windows_screenshots.ps1 -Example <names> -OutputDir <folder>`.
That script still rewrites `docs/screenshot-gallery.md` and
`docs/screenshots/manifest.json`, so restore them afterwards with
`git checkout -- docs/screenshot-gallery.md docs/screenshots/manifest.json`.

**Linux.** Run the app with `GDK_SCALE=2` for a 2x X11 session. Under Xvfb,
double the virtual screen size too, otherwise a 2x window will not fit. For
fractional scales, use a Wayland session and change the scale in the display
settings.

**macOS.** A Retina screen runs at 2x by default. To see 1x, use an external
non-Retina monitor, and drag the window between the two screens.

**Web.** Browser zoom and the device emulation in the developer tools both
change `devicePixelRatio`. The capture script can take scratch screenshots at
another ratio:
`scripts/capture_web_screenshots.sh --example <id> --output-dir <folder> --device-pixel-ratio 2`.
The gallery itself is always captured at a ratio of 1.

What to look for:

- blurry text or icons (something drawn at 1x and stretched);
- text clipped at the bottom or right edge of a control;
- icons that are tiny next to their text, or oversized;
- a control whose font differs from its neighbours;
- controls that overlap or leave odd gaps;
- a canvas whose drawing does not line up with the mouse.

## Known limits

- Canvas surfaces and other bitmaps are stretched on scaled screens and look
  soft. Vector content (scenes, text, stock icons) stays sharp.
- On Windows, sizes are rounded to whole device pixels, so at 125% or 150% a
  control can be one pixel off from the exact product.
- GTK on X11 supports whole-number scales only.
- In the browser, if the device pixel ratio changes while the page is open
  (page zoom, or moving the browser to another screen), a canvas keeps its
  old sharpness until it is next resized.
- On macOS, moving a window between a Retina and a non-Retina screen has not
  been checked by eye with this backend yet.
