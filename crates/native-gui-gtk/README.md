# native-gui-gtk

Native GTK4 backend implementation for [Native GUI](https://github.com/chrisliebert/native-gui-rs) on Linux.

Typically enabled via `native-gui` with the `gtk-backend` feature rather than depended on directly.

## Renderer and startup

By default GTK picks its renderer (OpenGL on most systems). For the fastest first window, draw with GTK's cairo renderer instead:

```rust
native_gui::backend::linux_gtk::set_renderer(native_gui::backend::linux_gtk::GtkRenderer::Software);
// ...then create the backend / App as usual.
```

or run the app with `NATIVE_GUI_GTK_RENDERER=software` (`=gpu` forces the default; the variable wins over the code). The software renderer switches GDK's OpenGL and Vulkan support off for the process, so no GPU driver is loaded before the window maps: on the published Linux suite (chris-rtx, RTX 3090 Ti, X11) a bare window shows in 102.4 ms with the default GPU renderer and 21.2 ms with the software renderer. Frames are then drawn on the CPU: cheaper than the GPU renderer for the cairo-drawn `DataGrid`, about 12x more CPU per frame for ordinary widgets. See [comparison-linux.md](https://github.com/chrisliebert/native-gui-rs/blob/main/docs/benchmarks/comparison-linux.md#beating-tauris-time-to-window).

On X11 machines whose GPUs are all NVIDIA's (and whose X server runs NVIDIA's driver), the GPU renderer loads only NVIDIA's EGL vendor library instead of every installed vendor.

The switches are set only while GTK initializes and only if not already set, and the environment is restored afterwards. A user-set `GSK_RENDERER` or `__EGL_VENDOR_LIBRARY_*` wins, flags already in `GDK_DEBUG`/`GDK_DISABLE` are kept (the software renderer appends its own), and `NATIVE_GUI_GTK_KEEP_ENV=1` turns all of it off. Code that calls `gtk4::init()` itself before the backend is created bypasses these settings; call `native_gui_gtk::init()` instead.

## License

Licensed under the [MIT License](LICENSE).
