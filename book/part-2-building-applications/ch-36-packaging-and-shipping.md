# Chapter 36 — Packaging, Distribution, and Shipping

![Chapter 36 Illustration](../media/ch36-1792464351107-cacea21e.jpg)

> **The Packaged Legacy**  
> *In a cozy, wood-paneled attic lit by the warm glow of an oil lamp, an author reviews an open manuscript while neatly bound packages tied with string rest in orderly stacks on either side. Through the skylight, the moon illuminates a distant hill, while upon the desk, keys, letters, and wax seals signify that the work has been bundled, sealed, and prepared for shipment into the wide world.*
>
> **The Engineering Reality**  
> Writing software is only half the battle; getting it into users' hands safely is the other half. Chapter 36 covers packaging and shipping Native GUI applications: building Windows MSIX and standalone installers, creating signed and notarized macOS `.app` bundles and DMGs, packaging Linux Flatpaks and AppImages, and setting up reproducible CI release workflows.

You have written your application, attached your widgets, structured your event loop, wired background workers, and verified your business logic against the Mock backend. You run `cargo build --release`, and Cargo leaves a single executable in `target/release/`. If you double-click that binary on your development machine, it runs. But shipping software to end users requires far more than copying a raw compiler output: desktop operating systems expect application bundles, embedded metadata manifests, vector or multi-resolution icons, cryptographic code signatures, and installer packages that register uninstallers and desktop shortcuts. This chapter shows you how to take a *Native GUI* release binary and package it for production deployment on Windows, Linux, and macOS.

**In this chapter:**
- **The shipping reality.** Why `cargo build --release` produces an executable, not an installable product.
- **Windows distribution.** Embedding Windows application manifests (DPI awareness, ComCtl32 v6 styles, execution level), application icons, WiX Toolset / Inno Setup installers, and Authenticode signing.
- **Linux distribution.** Handling system shared library dependencies (`libgtk-4.so`), packaging for traditional managers (`.deb`, `.rpm`), and modern containerized sandboxes (Flatpak).
- **macOS distribution.** Constructing standard `.app` bundles, `Info.plist` configuration, High-DPI `.icns` icons, code signing, and Apple notarization.
- **Code signing and reputation.** Navigating SmartScreen, Gatekeeper, and package checksums without user friction.
- **Update strategies.** Designing in-app self-updaters versus relying on OS package managers (`winget`, Homebrew, APT).

---

## 1. The Native Shipping Model

When you build a webview-based application (such as an Electron app), the framework tooling bundles an entire Chromium browser engine, a Node.js runtime, standard web assets, and an installer script. The resulting download is 80 to 150 megabytes. In contrast, a release binary built with *Native GUI* compiles to a lean, standalone machine-code executable—typically between 15 and 30 megabytes uncompressed, and under 8 megabytes when archived:

```bash
cargo build --release --features windows-backend
# or on Linux:
cargo build --release --features gtk-backend
```

You can optimize the binary footprint even further by compiling out widget
families your application never instantiates. Setting `default-features = false`
lets you select only the target backend (`windows-backend`, `gtk-backend`, or
`cocoa-backend`) and the exact widget families required: `widgets-text`,
`widgets-choice`, `widgets-range`, `widgets-data`, `widgets-media`,
`widgets-canvas`, `widgets-chrome`, and `widgets-pickers` (B-1023). Unreached
`WidgetKind` variants and their backend control arms are eliminated at compile
time, producing an even leaner binary.

However, native compilation shifts the packaging responsibility. A native binary directly invokes operating system dynamic libraries and system services:
- On **Windows**, the binary invokes `user32.dll`, `gdi32.dll`, `comctl32.dll`, `shell32.dll`, and `ole32.dll`. These dynamic link libraries are guaranteed to exist on every Windows installation from Windows 7 through Windows 11.
- On **Linux**, the binary dynamically links against `libgtk-4.so.1`, `libglib-2.0.so.0`, `libcairo.so.2`, and `libpango-1.0.so.0`. These libraries must be present on the host or bundled within an application container.
- On **macOS**, the binary links against `AppKit.framework`, `Foundation.framework`, and `CoreGraphics.framework`, all of which are standard system frameworks provided by macOS.

The following table summarizes the packaging requirements and primary artifact formats across the three desktop platforms:

| Platform | Primary Deliverable | System Runtime Requirements | Code Signing Mechanism | Primary Ecosystem Tools |
|---|---|---|---|---|
| **Windows** | `.msi` (Windows Installer) or `.exe` setup | Universal C Runtime (built-in on Win10/11) | Microsoft Authenticode (`signtool.exe`) | WiX Toolset, Inno Setup, `cargo-wix`, `winres` |
| **Linux** | Flatpak (`.flatpakref`), `.deb`, or `.rpm` | GTK 4 (`libgtk-4-1`), GLib, Wayland/X11 | GPG repository signatures | `flatpak-builder`, `cargo-deb`, `cargo-generate-rpm` |
| **macOS** | `.dmg` disk image containing `.app` bundle | macOS 11.0+ (Big Sur or newer) | Apple Developer ID + `notarytool` | `cargo-bundle`, `create-dmg` |

---

## 2. Windows: Manifests, Icons, and Installers

On Windows, an unadorned executable file faces three immediate issues when distributed:
1. **Classic pre-XP controls.** Without an application manifest requesting Common Controls version 6, Windows defaults to Common Controls version 5. Buttons render as flat gray rectangles, text controls lack modern font smoothing, and visual styles are disabled.
2. **Blurry bitmap scaling on High-DPI displays.** Without an explicit DPI awareness declaration, Windows marks the process as DPI-unaware and scales the entire window using bitmap stretching.
3. **UAC installer detection heuristics.** Windows checks executable filenames. If your application or a subcommand contains words like `patch`, `setup`, `update`, or `install`, Windows may assume it is an installer and demand administrator elevation before launch.

### Embedding the Windows Application Manifest

To resolve these issues, you embed a Windows application manifest into the executable at link time. In *Native GUI*, the library's own `build.rs` embeds this manifest for internal examples and benchmarks. For downstream applications, you configure your own project's `build.rs` using the `winres` crate:

First, add `winres` to `[build-dependencies]` in your `Cargo.toml`:

```toml
[target.'cfg(windows)'.build-dependencies]
winres = "0.1"
```

Next, create an application manifest XML file, typically named `app.manifest`:

```xml
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity
    version="1.0.0.0"
    processorArchitecture="*"
    name="com.example.myapp"
    type="win32"
  />
  <description>My Native Rust GUI Application</description>

  <!-- Prevent UAC heuristic elevation on names containing 'patch', 'setup', etc. -->
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>

  <!-- Enable Common Controls v6 for modern visual styles -->
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>

  <!-- Declare Per-Monitor V2 DPI awareness -->
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
```

In your application's `build.rs`, compile the resource and manifest into the final binary:

```rust
// build.rs in your downstream application
fn main() {
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
            let mut res = winres::WindowsResource::new();
            res.set_manifest_file("app.manifest");
            res.set_icon("assets/app_icon.ico");
            if let Err(e) = res.compile() {
                eprintln!("Failed to compile Windows resources: {}", e);
                std::process::exit(1);
            }
        }
    }
}
```

> **Platform note.** Even if a downstream binary omits the manifest, *Native GUI* calls `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` programmatically during `Win32Backend::new`. However, programmatic calls cannot retrofit the ComCtl32 v6 activation context once the executable process has been initialized by the kernel loader. Embedding the manifest ensures visual styles load correctly before any window is created.

### Creating Windows Installers

For distributing to Windows users, two installer tools dominate the Rust desktop ecosystem:

1. **WiX Toolset (MSI packages).** MSI is the standard enterprise installation format. It supports silent installations, Active Directory group policy deployment, clean rollbacks, and standard Windows uninstall keys. The `cargo-wix` subcommand automates WiX generation directly from `Cargo.toml`.
2. **Inno Setup (Self-extracting EXE).** Inno Setup produces single-file `.exe` installers with custom wizard pages, license agreements, and automatic desktop shortcut placement. It is widely preferred for consumer software.

To create an Inno Setup script (`setup.iss`), point the compiler at your release binary:

```ini
[Setup]
AppName=Notepad Clone
AppVersion=1.0.0
DefaultDirName={autopf}\NotepadClone
DefaultGroupName=Notepad Clone
OutputDir=target\dist
OutputBaseFilename=NotepadClone-Setup-x64
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64

[Files]
Source: "target\release\gui_text_editor.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Notepad Clone"; Filename: "{app}\gui_text_editor.exe"
Name: "{autodesktop}\Notepad Clone"; Filename: "{app}\gui_text_editor.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
```

---

## 3. Linux: Dependencies, Flatpak, and Packages

Shipping native GTK 4 applications on Linux introduces the challenge of library fragmentation across distributions. Ubuntu 22.04 LTS ships with GTK 4.6, Ubuntu 24.04 LTS ships with GTK 4.14, Fedora 40 ships with GTK 4.14+, and enterprise distributions (like RHEL 8) may lack GTK 4 entirely.

### Option A: The Containerized Standard (Flatpak)

Flatpak is the recommended distribution mechanism for GTK 4 applications on Linux. Flatpak runs applications in an isolated sandbox and mounts a standardized GNOME runtime containing matching versions of GTK 4, Adwaita, Cairo, Pango, and Mesa graphics drivers. This eliminates distribution variance entirely.

A minimal Flatpak manifest (`org.nativegui.Notepad.yaml`) for building a *Native GUI* application looks like this:

```yaml
app-id: org.nativegui.Notepad
runtime: org.gnome.Platform
runtime-version: '46'
sdk: org.gnome.Sdk
sdk-extensions:
  - org.freedesktop.Sdk.Extension.rust-stable
command: gui_text_editor

finish-args:
  - --socket=wayland
  - --socket=fallback-x11
  - --share=ipc
  - --filesystem=xdg-documents:rw

modules:
  - name: notepad
    buildsystem: simple
    build-commands:
      - cargo --offline fetch --manifest-path Cargo.toml
      - cargo build --release --features gtk-backend
      - install -Dm755 target/release/gui_text_editor /app/bin/gui_text_editor
      - install -Dm644 assets/notepad.desktop /app/share/applications/org.nativegui.Notepad.desktop
      - install -Dm644 assets/icon-128.png /app/share/icons/hicolor/128x128/apps/org.nativegui.Notepad.png
    sources:
      - type: dir
        path: .
```

Building and testing the Flatpak locally requires `flatpak-builder`:

```bash
flatpak-builder --user --install --force-clean build-dir org.nativegui.Notepad.yaml
flatpak run org.nativegui.Notepad
```

### Option B: Native Distribution Packages (`.deb` and `.rpm`)

If your target audience prefers native package manager integration without container sandboxing, you can generate Debian packages using `cargo-deb`:

```bash
cargo install cargo-deb
cargo deb --features gtk-backend
```

Configure package metadata in your `Cargo.toml`:

```toml
[package.metadata.deb]
maintainer = "Your Name <you@example.com>"
copyright = "2026, Your Project Contributors"
license-file = ["LICENSE", "4"]
depends = "libgtk-4-1 (>= 4.6.0), libc6 (>= 2.34)"
section = "utils"
priority = "optional"
assets = [
    ["target/release/gui_text_editor", "usr/bin/", "755"],
    ["assets/notepad.desktop", "usr/share/applications/", "644"],
    ["assets/icon.png", "usr/share/icons/hicolor/128x128/apps/notepad.png", "644"],
]
```

---

## 4. macOS: Application Bundles and Notarization

On macOS, users cannot directly run standalone Mach-O binary executables from Finder. macOS expects an **Application Bundle**—a structured directory hierarchy ending in `.app`. If a user attempts to launch a bare executable, Terminal opens, and the process lacks dock integration, high-resolution display assets, and sandbox entitlements.

### The Structure of an Application Bundle

A standard application bundle has the following directory layout:

```text
MyApp.app/
└── Contents/
    ├── Info.plist              # Bundle metadata, version, CFBundleExecutable
    ├── MacOS/
    │   └── my_app              # The compiled Rust release binary
    └── Resources/
        ├── AppIcon.icns        # Multi-resolution icon asset
        └── Assets.car          # Optional compiled asset catalog
```

The critical file is `Contents/Info.plist`, which informs macOS how to launch and display the application:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>dev.nativegui.notepad</string>
    <key>CFBundleName</key>
    <string>Notepad Clone</string>
    <key>CFBundleDisplayName</key>
    <string>Notepad</string>
    <key>CFBundleExecutable</key>
    <string>gui_text_editor</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
```

You can automate bundle assembly using `cargo-bundle`:

```bash
cargo install cargo-bundle
cargo bundle --release --features cocoa-backend
```

`cargo-bundle` copies the compiled binary, compiles PNG icons into `.icns`, writes `Info.plist`, and produces `target/release/bundle/osx/MyApp.app`.

---

## 5. Code Signing and Platform Gatekeepers

Unsigned desktop binaries face severe operating system friction:
- **Windows SmartScreen:** Windows Defender SmartScreen displays a blue banner stating *"Windows protected your PC — Microsoft Defender SmartScreen prevented an unrecognized app from starting"*. Users must click "More info" followed by "Run anyway".
- **macOS Gatekeeper:** macOS blocks unsigned binaries downloaded from the web with an alert stating *"MyApp cannot be opened because the developer cannot be verified"*. Unnotarized applications are quarantined via the `com.apple.quarantine` extended file attribute.

```mermaid
flowchart TD
    Build[Compile Release Binary] --> Bundle[Package Bundle / Installer]
    Bundle --> WinSign{Target Windows?}
    Bundle --> MacSign{Target macOS?}
    Bundle --> LinSign{Target Linux?}

    WinSign -- Yes --> Signtool[Sign with Authenticode Certificate]
    Signtool --> SmartScreen[SmartScreen Trust Established]

    MacSign -- Yes --> Codesign[Sign with Developer ID Application]
    Codesign --> Notary[Submit to Apple Notary Service]
    Notary --> Staple[Staple Ticket to .dmg]

    LinSign -- Yes --> GPG[Sign Repository / Package with GPG]
```
*Figure 36.1: The release signing pipeline across desktop targets.*

### Signing on Windows (Authenticode)

To sign on Windows, obtain an Authenticode code signing certificate (EV hardware token or cloud-based service such as Azure Trusted Signing). Use Microsoft's `signtool.exe`:

```powershell
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /a "target\dist\NotepadClone-Setup-x64.exe"
```

Timestamping (`/tr` and `/td`) is critical: it guarantees the signature remains valid even after the signing certificate expires, provided the binary was signed while the certificate was active.

### Signing and Notarizing on macOS

On macOS, signing requires an Apple Developer Program membership. The process involves two mandatory steps:

1. **Code signing:**
   ```bash
   codesign --deep --force --options runtime \
     --sign "Developer ID Application: Your Company (TEAMID)" \
     --entitlements entitlements.plist \
     "target/release/bundle/osx/Notepad.app"
   ```
   The `--options runtime` flag enables Apple's Hardened Runtime, required for notarization.

2. **Notarization:**
   Pack the `.app` into a `.dmg` or `.zip`, then submit it to Apple's notarization servers:
   ```bash
   xcrun notarytool submit "Notepad.dmg" \
     --apple-id "developer@example.com" \
     --team-id "TEAMID" \
     --password "app-specific-password" \
     --wait
   ```
   Once approved, staple the notarization ticket to the disk image:
   ```bash
   xcrun stapler staple "Notepad.dmg"
   ```

---

## 6. Auto-Update Strategies

Desktop applications, unlike web apps, do not automatically refresh to the latest deployment when restarted. Developers have two primary strategies for keeping distributed desktop apps up to date:

### Strategy 1: Managed OS Repositories

The cleanest, lowest-overhead distribution strategy delegates updates to system package managers:
- **Windows:** Submit your application to the `winget-pkgs` repository. The Windows Package Manager (`winget upgrade --all`) manages downloads, hash checks, and silent upgrades.
- **macOS:** Publish a Homebrew Cask (`brew install --cask myapp`).
- **Linux:** Distribute via Flathub (`flatpak update`) or distribution PPAs/repositories.

This approach requires zero custom update code inside your Rust executable, preventing potential security flaws associated with home-grown updater processes.

### Strategy 2: Embedded Self-Updating

If your application must update itself out-of-band (e.g., for non-technical users downloading direct from your website), integrate an update crate such as `self_update`.

Because an operating system typically locks a running executable file from being overwritten while executing:
- On **Linux and macOS**, an executable can be unlinked (`unlink()`) or renamed (`rename()`) while running. The updated binary can be written to the original path, taking effect on the next restart.
- On **Windows**, an executing `.exe` cannot be deleted or overwritten directly. The update process must download the new binary to a temporary file, spawn a separate detached helper script or process, terminate the main application, have the helper replace the original executable, and relaunch the application.

---

## 7. What the Library Leaves to You

> **Honesty.** *Native GUI* does not include an installer generation engine, a code-signing runner, or an integrated auto-updater. The library's boundary ends at providing the native window, the controls, and the event pump. Creating installers (MSI, Inno Setup, Flatpak, DMG), acquiring certificates, and running platform notarization tools are tasks for the broader Rust and platform build ecosystem.

The following checklist summarizes the division of responsibility:

| Feature | Handled by Native GUI | Handled by Application / Packaging Pipeline |
|---|---|---|
| ComCtl32 v6 styles | Programmatic fallback where possible | Link-time manifest via `build.rs` and `winres` |
| Per-Monitor DPI awareness | Runtime API call in backend constructor | Application manifest declaration for pre-window scaling |
| Application Icons | Window titlebar and taskbar icons via `set_icon` | Multi-resolution `.ico` and `.icns` files embedded in binary/bundle |
| Dynamic Libraries | Dynamic linking declarations in `Cargo.toml` | Distributing or ensuring presence of GTK 4 on Linux hosts |
| Code Signing | None | `signtool.exe` (Windows), `codesign`/`notarytool` (macOS) |
| Installation / Uninstallation | None | WiX, Inno Setup, Flatpak, or system packages |

---

## Summary

- **Lean binaries with native dependencies.** Release builds compile to compact executables (15–30 MB) that dynamically link directly against platform controls and system libraries.
- **Windows requires embedded manifests.** Always use `winres` to embed `app.manifest` declaring Common Controls v6, `asInvoker` UAC level, and Per-Monitor V2 DPI awareness.
- **Linux benefits from Flatpak.** Flatpak encapsulates GTK 4 runtime variances across distributions into a stable, sandboxed container. Native `.deb` and `.rpm` packages are suitable for distribution-specific releases.
- **macOS mandates `.app` bundles.** Finder requires a directory structure with `Contents/MacOS/`, `Info.plist`, and `AppIcon.icns`. Unnotarized apps trigger Gatekeeper blocks.
- **Code signing is non-negotiable for consumer software.** Windows SmartScreen and macOS Gatekeeper display high-friction security alerts unless executables are digitally signed and timestamped.
- **Distribution scope is distinct from UI code.** The library provides cross-platform controls and rendering; your packaging and CI pipeline owns installers, signing, and updates.

---

## Try it

1. **Inspect an executable's manifest on Windows.** Build any example in release mode with `cargo build --release --example gui_text_editor --features windows-backend`. Run the Microsoft SDK tool `mt.exe -inputresource:target\release\examples\gui_text_editor.exe;#1 -out:extracted.manifest` and verify that the manifest contains the Common Controls v6 and Per-Monitor V2 DPI elements embedded by `build.rs`.
2. **Verify dependency linkage on Linux.** Build the GTK backend example `cargo build --release --example gui_text_editor --features gtk-backend`. Run `ldd target/release/examples/gui_text_editor` and verify that `libgtk-4.so` is listed among the resolved dynamic dependencies.
3. **Simulate an application bundle on macOS.** In a macOS terminal, create a directory `Test.app/Contents/MacOS`, copy your compiled release binary into it, add a minimal `Info.plist`, and launch it with `open Test.app`. Observe that the app appears cleanly in the macOS Dock with full menu bar focus.

---

*Sources:* `crates/native-gui/build.rs`, `Cargo.toml`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `.github/workflows/ci.yml`, `docs/quality/testing-matrix.md`.

**Next:** [Chapter 37 — Accessibility](ch-37-accessibility.md) →

