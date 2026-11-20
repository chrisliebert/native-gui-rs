# Desktop Packaging and Distribution Recipe

> Canonical Reference: [Chapter 36 — Packaging, Distribution, and Shipping](../../book/part-2-building-applications/ch-36-packaging-and-shipping.md)  
> Quality Audit: [v1.0 Release Readiness Audit](../quality/v1-release-readiness-audit.md)  
> Tracking Item: `B-612`

Converting a native Rust application into a polished desktop product requires more than running `cargo build --release`. Desktop operating systems require native application manifests, high-resolution multi-size icons, operating-system-specific installer packages or containerized bundles, and cryptographic code signatures with timestamping to satisfy platform gatekeepers (Windows SmartScreen and macOS Gatekeeper).

This guide provides end-to-end recipes and production-ready configuration files for packaging applications built with `native-gui` (`native-gui`) across Windows, Linux, and macOS.

---

## Packaging Architecture Overview

Unlike webview or browser-based frameworks that bundle an entire Chromium engine (80–150 MB), an `native-gui` application compiles directly to native machine code (typically 15–30 MB uncompressed, < 8 MB compressed):

```mermaid
flowchart TD
    Src[Rust Source Code + native-gui] --> Cargo[cargo build --release]
    Cargo --> Bin[Native Binary target/release]

    Bin --> WinPkg[Windows Packaging]
    Bin --> LinPkg[Linux Packaging]
    Bin --> MacPkg[macOS Packaging]

    subgraph Windows
        WinPkg --> WinRes[winres embed app.manifest + icon.ico]
        WinRes --> Inno[Inno Setup .exe / WiX .msi]
        Inno --> WinSign[signtool Authenticode + Timestamp]
    end

    subgraph Linux
        LinPkg --> Flatpak[Flatpak org.gnome.Platform 46]
        LinPkg --> AppImage[AppImage linuxdeploy AppDir]
        Flatpak --> Flathub[Flathub Repository]
        AppImage --> TarGz[Standalone Portable Distribution]
    end

    subgraph macOS
        MacPkg --> AppBundle[.app Directory Hierarchy]
        AppBundle --> Plist[Contents/Info.plist + AppIcon.icns]
        Plist --> Codesign[codesign Hardened Runtime]
        Codesign --> Notary[xcrun notarytool Notarization]
        Notary --> DMG[create-dmg Stapled Disk Image]
    end
```

| Platform | Recommended Formats | System Linkage | Code Signing Mechanism | Primary Packaging Tools |
|---|---|---|---|---|
| **Windows** | Inno Setup (`.exe`), WiX Toolset (`.msi`) | Universal CRT, ComCtl32, GDI32, User32 | Authenticode (`signtool.exe`, Azure Trusted Signing) | `iscc`, `cargo-wix`, `winres` |
| **Linux** | Flatpak (`.flatpakref`), AppImage (`.AppImage`) | GTK 4 (`libgtk-4.so.1`), GLib, Cairo | GPG Package Signatures | `flatpak-builder`, `linuxdeploy`, `appimagetool` |
| **macOS** | `.dmg` containing signed `.app` bundle | AppKit, Foundation, CoreGraphics | Apple Developer ID (`codesign`, `notarytool`) | `cargo-bundle`, `create-dmg`, `hdiutil` |

---

## Phase 0: Release Optimization & Asset Staging

Before packaging, optimize your release binary in `Cargo.toml` and establish a standard assets directory structure.

### 1. Cargo.toml Release Profile

Configure Link-Time Optimization (LTO), symbol stripping, and single codegen unit in your application's `Cargo.toml`:

```toml
[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
panic = "abort"
strip = true
```

### 2. Standard Asset Directory Layout

Organize your application assets so packaging scripts can locate binaries, icons, manifests, and desktop entries consistently:

```text
my-app/
├── Cargo.toml
├── build.rs                        # Windows manifest and icon compiler
├── app.manifest                    # Windows ComCtl32 v6 and DPI manifest
├── assets/
│   ├── icons/
│   │   ├── app.ico                 # Multi-res Windows icon (16, 32, 48, 64, 128, 256 px)
│   │   ├── app.icns                # Multi-res macOS iconset
│   │   ├── 128x128.png             # Linux desktop icon
│   │   └── 512x512.png             # High-res master icon
│   ├── linux/
│   │   ├── com.example.MyApp.desktop
│   │   └── com.example.MyApp.metainfo.xml
│   ├── macos/
│   │   ├── Info.plist
│   │   └── entitlements.plist
│   └── windows/
│       ├── setup.iss               # Inno Setup configuration
│       └── main.wxs                # WiX Toolset MSI definition
├── src/
│   └── main.rs
└── target/
    └── release/
        └── my_app                  # Compiled binary
```

---

## Part 1: Windows Distribution (Inno Setup & MSI)

### 1.1 Embedding Manifests and Icons via `winres`

On Windows, a shipped executable should declare Per-Monitor V2 DPI awareness, Common Controls version 6 (visual styles), and UAC execution level `asInvoker` in a compiled PE resource. `native-gui` sets the first two up at runtime when the manifest is missing (see the note below), but the manifest is still the best place for them: it also covers the UAC level, version info and icon, and it applies before any code runs.

Add `winres` under `[target.'cfg(windows)'.build-dependencies]` in `Cargo.toml`:

```toml
[target.'cfg(windows)'.build-dependencies]
winres = "0.1"
```

Create `app.manifest`:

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

  <!-- Prevent UAC elevation prompts for filenames matching heuristics -->
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>

  <!-- Enable Common Controls v6 for modern Windows themes -->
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

  <!-- Declare Per-Monitor V2 High-DPI Awareness -->
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
```

In `build.rs`:

```rust
fn main() {
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
            let mut res = winres::WindowsResource::new();
            res.set_manifest_file("app.manifest");
            res.set_icon("assets/icons/app.ico");
            if let Err(e) = res.compile() {
                eprintln!("Failed to compile Windows resources: {}", e);
                std::process::exit(1);
            }
        }
    }
}
```

> [!NOTE]
> **What you get without a manifest.** `Win32Backend::new` checks which `comctl32.dll` the current activation context resolves. If it is the classic 5.82 DLL (no manifest, or a manifest without the Common-Controls dependency), the backend creates an activation context that names only Common Controls 6.0 and activates it on that thread, the same way Windows Forms' `EnableVisualStyles` does. Controls then draw with modern visual styles, and the v6-only APIs the backend uses (button image lists) work. The backend also resolves its own comctl32 calls from that v6 DLL instead of importing them, and calls `SetProcessDpiAwarenessContext` for Per-Monitor V2. None of this depends on the linker. It has been checked on MSVC x64 and ARM64 builds; GNU targets run the same code.
>
> **What you can override.** If your exe manifest already selects Common Controls 6.0, as the one above does, the backend detects it and changes nothing, so there is no duplicate manifest or conflict. Your manifest also stays in charge of everything else: DPI mode, UAC level, `supportedOS`, long-path awareness. The runtime fallback only applies to threads that create a `Win32Backend`, so other libraries in your process that load comctl32 earlier, or that statically import v6-only functions such as `TaskDialogIndirect`, still need the manifest. `scripts/check_downstream_comctl6.ps1` builds a manifest-less app outside the repository and fails if any of its controls is on the classic DLL.

---

### 1.2 Inno Setup Installer (`.exe`)

Inno Setup is the standard for consumer-facing Windows desktop software. It creates a compact single-file setup wizard, registers uninstaller keys, and creates Start Menu and Desktop shortcuts.

Save this script as `assets/windows/setup.iss`:

```ini
#define MyAppName "MyApp"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "Example Organization"
#define MyAppURL "https://example.com"
#define MyAppExeName "my_app.exe"
#define MyAppMutex "Global\MyAppSingleInstanceMutex"

[Setup]
AppId={{8B264E2A-946A-4A0B-9750-67A7EB7B7841}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\dist\windows
OutputBaseFilename=MyApp-{#MyAppVersion}-Setup-x64
SetupIconFile=..\icons\app.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
AppMutex={#MyAppMutex}
UninstallDisplayIcon={app}\{#MyAppExeName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE*"; DestDir: "{app}"; Flags: ignoreversion; DestName: "LICENSE.txt"

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
```

Compile the installer using the Inno Setup command-line compiler:

```powershell
# Build the release binary
cargo build --release --features windows-backend

# Compile Inno Setup installer
iscc assets\windows\setup.iss
```

---

### 1.3 WiX Toolset Installer (`.msi`)

For corporate and enterprise distribution, MSI packages support silent installation via Active Directory Group Policy (GPO) and SCCM/Intune:

```powershell
# Install cargo-wix
cargo install cargo-wix

# Initialize WiX configuration
cargo wix init

# Build release MSI installer
cargo wix --no-build --nocapture
```

A production WiX v4 definition (`assets/windows/main.wxs`):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package
    Name="MyApp"
    Manufacturer="Example Organization"
    Version="1.0.0.0"
    UpgradeCode="6B1D2C7E-3841-48C7-8B7C-5F18E9B9A1C2"
    Scope="perMachine">

    <MajorUpgrade DowngradeErrorMessage="A newer version of MyApp is already installed." />
    <MediaTemplate EmbedCab="yes" />

    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="MyApp">
        <Component Id="MainExecutable" Guid="3E4F5A6B-7C8D-9E0F-1A2B-3C4D5E6F7A8B" Bitness="always64">
          <File Id="AppExe" Source="target\release\my_app.exe" KeyPath="yes">
            <Shortcut
              Id="AppStartMenuShortcut"
              Directory="ProgramMenuFolder"
              Name="MyApp"
              WorkingDirectory="INSTALLFOLDER"
              Advertise="yes" />
          </File>
        </Component>
      </Directory>
    </StandardDirectory>

    <StandardDirectory Id="ProgramMenuFolder" />

    <Feature Id="MainFeature" Title="MyApp" Level="1">
      <ComponentRef Id="MainExecutable" />
    </Feature>
  </Package>
</Wix>
```

Build the `.msi` directly using WiX v4 CLI:

```powershell
wix build assets\windows\main.wxs -o dist\windows\MyApp-1.0.0.msi
```

---

## Part 2: Linux Distribution (Flatpak & AppImage)

Linux deployments encounter dynamic library version differences across distributions (e.g. Ubuntu 22.04 LTS ships GTK 4.6 while Fedora 40 ships GTK 4.14). Packaging as a **Flatpak** or **AppImage** ensures consistent execution across all distributions.

### 2.1 Linux Desktop Integration Files

All Linux packaging formats require a standard FreeDesktop `.desktop` entry file and AppStream metadata.

Create `assets/linux/com.example.MyApp.desktop`:

```ini
[Desktop Entry]
Type=Application
Name=MyApp
Comment=My Native Rust GUI Application
Exec=my_app
Icon=com.example.MyApp
Terminal=false
Categories=Utility;GTK;
Keywords=GUI;Native;Rust;
StartupNotify=true
```

Create `assets/linux/com.example.MyApp.metainfo.xml`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>com.example.MyApp</id>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>MIT</project_license>
  <name>MyApp</name>
  <summary>Native GTK 4 application written in Rust</summary>
  <description>
    <p>A fast, native desktop application built with Native GUI.</p>
  </description>
  <launchable type="desktop-id">com.example.MyApp.desktop</launchable>
  <provides>
    <binary>my_app</binary>
  </provides>
</component>
```

---

### 2.2 Flatpak Manifest (Flathub Target)

Flatpak isolates the application in a sandbox and bundles the standard GNOME runtime containing GTK 4, Adwaita, Cairo, and graphics drivers.

Create `com.example.MyApp.yaml`:

```yaml
app-id: com.example.MyApp
runtime: org.gnome.Platform
runtime-version: '46'
sdk: org.gnome.Sdk
sdk-extensions:
  - org.freedesktop.Sdk.Extension.rust-stable
command: my_app

finish-args:
  - --socket=wayland
  - --socket=fallback-x11
  - --share=ipc
  - --filesystem=xdg-documents:rw

build-options:
  append-path: /usr/lib/sdk/rust-stable/bin
  env:
    CARGO_HOME: /run/build/myapp/cargo

modules:
  - name: myapp
    buildsystem: simple
    build-commands:
      - cargo build --release --features gtk-backend
      - install -Dm755 target/release/my_app /app/bin/my_app
      - install -Dm644 assets/linux/com.example.MyApp.desktop /app/share/applications/com.example.MyApp.desktop
      - install -Dm644 assets/linux/com.example.MyApp.metainfo.xml /app/share/metainfo/com.example.MyApp.metainfo.xml
      - install -Dm644 assets/icons/128x128.png /app/share/icons/hicolor/128x128/apps/com.example.MyApp.png
    sources:
      - type: dir
        path: .
```

Build, install, and test the Flatpak bundle locally:

```bash
# Build into local directory and register for current user
flatpak-builder --user --install --force-clean build-dir com.example.MyApp.yaml

# Run the packaged flatpak
flatpak run com.example.MyApp

# Export standalone single-file .flatpak bundle for offline distribution
flatpak build-bundle repo dist/linux/MyApp.flatpak com.example.MyApp
```

---

### 2.3 Standalone AppImage

An AppImage bundles your application and its non-standard libraries into a self-mounting squashfs filesystem that executes on any glibc-compatible Linux system.

The target directory structure (`AppDir`):

```text
AppDir/
├── AppRun                          # Entry point script
├── com.example.MyApp.desktop       # Desktop launcher
├── com.example.MyApp.png           # Master icon
└── usr/
    ├── bin/
    │   └── my_app                  # Compiled release binary
    └── share/
        ├── applications/
        └── icons/hicolor/128x128/apps/
```

Create an automated build script `build-appimage.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail

APP_NAME="MyApp"
APP_ID="com.example.MyApp"
TARGET_DIR="dist/linux"
APPDIR="build/AppDir"

echo "==> Building release binary with gtk-backend..."
cargo build --release --features gtk-backend

echo "==> Preparing AppDir hierarchy..."
rm -rf "${APPDIR}"
mkdir -p "${APPDIR}/usr/bin"
mkdir -p "${APPDIR}/usr/share/applications"
mkdir -p "${APPDIR}/usr/share/icons/hicolor/128x128/apps"

cp "target/release/my_app" "${APPDIR}/usr/bin/"
cp "assets/linux/${APP_ID}.desktop" "${APPDIR}/usr/share/applications/"
cp "assets/linux/${APP_ID}.desktop" "${APPDIR}/"
cp "assets/icons/128x128.png" "${APPDIR}/usr/share/icons/hicolor/128x128/apps/${APP_ID}.png"
cp "assets/icons/128x128.png" "${APPDIR}/${APP_ID}.png"
cp "assets/icons/128x128.png" "${APPDIR}/.DirIcon"

# Write standard AppRun launcher
cat << 'EOF' > "${APPDIR}/AppRun"
#!/bin/sh
SELF=$(readlink -f "$0")
HERE=${SELF%/*}
export PATH="${HERE}/usr/bin:${PATH}"
export LD_LIBRARY_PATH="${HERE}/usr/lib:${LD_LIBRARY_PATH:-}"
export XDG_DATA_DIRS="${HERE}/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "${HERE}/usr/bin/my_app" "$@"
EOF
chmod +x "${APPDIR}/AppRun"

echo "==> Packaging AppImage with appimagetool..."
mkdir -p "${TARGET_DIR}"
if ! command -v appimagetool >/dev/null 2>&1; then
    echo "Downloading appimagetool..."
    wget -q "https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-x86_64.AppImage" -O appimagetool
    chmod +x appimagetool
    TOOL="./appimagetool"
else
    TOOL="appimagetool"
fi

ARCH=x86_64 ${TOOL} "${APPDIR}" "${TARGET_DIR}/${APP_NAME}-x86_64.AppImage"
echo "==> AppImage created at ${TARGET_DIR}/${APP_NAME}-x86_64.AppImage"
```

---

## Part 3: macOS Distribution (.app Bundle & DMG)

On macOS, binaries cannot be distributed as raw Mach-O executables. macOS requires a structured **Application Bundle** (`.app`) directory containing metadata (`Info.plist`), an iconset (`.icns`), and code-signed Mach-O binaries.

### 3.1 macOS `.app` Directory Layout

```text
MyApp.app/
└── Contents/
    ├── Info.plist                  # Bundle property list
    ├── PkgInfo                     # Bundle type declaration (APPL????)
    ├── MacOS/
    │   └── my_app                  # Compiled release binary
    └── Resources/
        └── AppIcon.icns            # Multi-resolution icon asset
```

### 3.2 Contents/Info.plist

Create `assets/macos/Info.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>com.example.myapp</string>
    <key>CFBundleName</key>
    <string>MyApp</string>
    <key>CFBundleDisplayName</key>
    <string>MyApp</string>
    <key>CFBundleExecutable</key>
    <string>my_app</string>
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
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
```

### 3.3 Generating Multi-Resolution `.icns`

macOS requires an `.icns` file containing 1x and 2x versions of standard resolutions. Create a directory named `AppIcon.iconset` and generate standard icon dimensions:

```bash
mkdir -p AppIcon.iconset
sips -z 16 16     assets/icons/512x512.png --out AppIcon.iconset/icon_16x16.png
sips -z 32 32     assets/icons/512x512.png --out AppIcon.iconset/icon_16x16@2x.png
sips -z 32 32     assets/icons/512x512.png --out AppIcon.iconset/icon_32x32.png
sips -z 64 64     assets/icons/512x512.png --out AppIcon.iconset/icon_32x32@2x.png
sips -z 128 128   assets/icons/512x512.png --out AppIcon.iconset/icon_128x128.png
sips -z 256 256   assets/icons/512x512.png --out AppIcon.iconset/icon_128x128@2x.png
sips -z 256 256   assets/icons/512x512.png --out AppIcon.iconset/icon_256x256.png
sips -z 512 512   assets/icons/512x512.png --out AppIcon.iconset/icon_256x256@2x.png
sips -z 512 512   assets/icons/512x512.png --out AppIcon.iconset/icon_512x512.png

# Compile into .icns
iconutil -c icns AppIcon.iconset -o assets/icons/AppIcon.icns
rm -rf AppIcon.iconset
```

### 3.4 Packaging into `.dmg` with `create-dmg`

Once the `.app` bundle is assembled, package it into an end-user `.dmg` with a drag-and-drop link to `/Applications`:

```bash
# Assemble the .app structure
mkdir -p "dist/macos/MyApp.app/Contents/MacOS"
mkdir -p "dist/macos/MyApp.app/Contents/Resources"

cp "target/release/my_app" "dist/macos/MyApp.app/Contents/MacOS/my_app"
cp "assets/macos/Info.plist" "dist/macos/MyApp.app/Contents/Info.plist"
cp "assets/icons/AppIcon.icns" "dist/macos/MyApp.app/Contents/Resources/AppIcon.icns"
echo -n "APPL????" > "dist/macos/MyApp.app/Contents/PkgInfo"

# Create distributable DMG image
create-dmg \
  --volname "MyApp Installer" \
  --window-pos 200 120 \
  --window-size 600 400 \
  --icon-size 100 \
  --icon "MyApp.app" 175 120 \
  --hide-extension "MyApp.app" \
  --app-drop-link 425 120 \
  "dist/macos/MyApp-1.0.0.dmg" \
  "dist/macos/MyApp.app"
```

---

## Part 4: Code Signing, Notarization & Trust Guidelines

Distributing unsigned binaries leads to immediate security friction:
- **Windows SmartScreen**: Displays a prominent warning (*"Windows protected your PC — Microsoft Defender SmartScreen prevented an unrecognized app from starting"*).
- **macOS Gatekeeper**: Blocks execution entirely (*"MyApp cannot be opened because the developer cannot be verified"*).

```mermaid
sequenceDiagram
    autonumber
    participant Dev as Developer / CI
    participant Gate as OS Gatekeeper / SmartScreen
    participant Trust as Certificate Authority / Apple Notary
    participant User as End User

    Dev->>Trust: Sign binary with Code Signing Certificate
    Note over Dev,Trust: Windows: signtool Authenticode + Timestamp<br/>macOS: codesign Hardened Runtime + notarytool
    Trust-->>Dev: Notarization Ticket / Authenticode Signature
    Dev->>User: Distribute Signed Installer / DMG
    User->>Gate: Launch Application
    Gate->>Trust: Validate Certificate Path & Revocation
    Gate-->>User: Seamless launch (No warning banners)
```

---

### 4.1 Windows Authenticode Signing

Windows code signing requires a digital certificate from a trusted public Certificate Authority (CA) such as DigiCert, Sectigo, or SSL.com.

#### Local Signing via Hardware Token or PFX

```powershell
# Sign the installer executable with SHA-256 and RFC 3161 timestamping
signtool sign `
  /fd SHA256 `
  /tr http://timestamp.digicert.com `
  /td SHA256 `
  /d "MyApp Desktop Application" `
  /du "https://example.com" `
  /a "dist\windows\MyApp-1.0.0-Setup-x64.exe"

# Verify signature integrity
signtool verify /pa /v "dist\windows\MyApp-1.0.0-Setup-x64.exe"
```

> [!TIP]
> **Timestamping is mandatory**: The `/tr http://timestamp.digicert.com /td SHA256` parameter records a cryptographically signed timestamp from the CA. This ensures Windows continues to trust your executable even after your signing certificate expires.

#### Cloud Signing (Azure Trusted Signing)

For CI/CD runners where hardware USB tokens are unavailable, use Microsoft Azure Trusted Signing (formerly Azure Code Signing):

```powershell
# Sign using Azure CLI / dlib sign tool
trusted-signing sign `
  --endpoint "https://eus.codesigning.azure.net" `
  --account-name "MyOrgSigner" `
  --certificate-profile-name "MyAppRelease" `
  --file "dist\windows\MyApp-1.0.0-Setup-x64.exe"
```

---

### 4.2 macOS Gatekeeper & Apple Notarization

macOS Gatekeeper requires three steps: code signing with Hardened Runtime, notarization by Apple's automated scanner, and stapling the resulting ticket.

#### Step 1: Prepare Entitlements

Create `assets/macos/entitlements.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <!-- Hardened Runtime entitlements -->
    <key>com.apple.security.cs.allow-jit</key>
    <false/>
    <key>com.apple.security.cs.allow-unsigned-executable-memory</key>
    <false/>
    <key>com.apple.security.cs.disable-library-validation</key>
    <false/>
</dict>
</plist>
```

#### Step 2: Deep Sign the Bundle

```bash
# Sign all nested dynamic libraries and the main bundle
codesign --deep --force --options runtime \
  --sign "Developer ID Application: Your Organization (TEAM_ID)" \
  --entitlements assets/macos/entitlements.plist \
  --timestamp \
  "dist/macos/MyApp.app"

# Verify signature and runtime flags
codesign --verify --deep --strict --verbose=2 "dist/macos/MyApp.app"
```

#### Step 3: Notarize the Package

Submit the assembled `.dmg` or `.zip` to Apple Notary Service using `xcrun notarytool`:

```bash
# Submit for notarization and wait for response
xcrun notarytool submit "dist/macos/MyApp-1.0.0.dmg" \
  --apple-id "developer@example.com" \
  --team-id "TEAM_ID" \
  --password "app-specific-apple-password" \
  --wait
```

#### Step 4: Staple Notarization Ticket

Once notarization returns `Accepted`, staple the ticket directly into the DMG so Gatekeeper can verify trust offline:

```bash
xcrun stapler staple "dist/macos/MyApp-1.0.0.dmg"

# Verify with Gatekeeper assessment tool
spctl --assess -vvv --type install "dist/macos/MyApp-1.0.0.dmg"
```

---

### 4.3 Linux Package Verification & Flathub Signing

1. **Flathub / Flatpak**: When distributing via Flathub, Flathub's build infrastructure signs runtime commits and flatpakref bundles with their trusted GPG key.
2. **AppImage**: Sign standalone AppImages using GPG or Minisign:
   ```bash
   # GPG detached signature
   gpg --armor --detach-sign dist/linux/MyApp-x86_64.AppImage

   # Or minisign cryptographic signature
   minisign -Sm dist/linux/MyApp-x86_64.AppImage
   ```

---

## Part 5: Automated Multi-Platform CI/CD Pipeline

Here is a complete, copy-pasteable GitHub Actions workflow (`.github/workflows/release.yml`) that builds, packages, signs, and uploads release artifacts for all three operating systems:

```yaml
name: Release Packaging

on:
  push:
    tags:
      - 'v*'

permissions:
  contents: write

jobs:
  # -------------------------------------------------------------
  # Windows Packaging (Inno Setup)
  # -------------------------------------------------------------
  package-windows:
    name: Package Windows (x64)
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install Rust Toolchain
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: x86_64-pc-windows-msvc

      - name: Build Release Binary
        run: cargo build --release --features windows-backend

      - name: Install Inno Setup
        run: choco install innosetup --no-progress

      - name: Compile Inno Setup Installer
        run: iscc assets/windows/setup.iss

      - name: Upload Windows Artifact
        uses: actions/upload-artifact@v4
        with:
          name: windows-installer
          path: dist/windows/*.exe

  # -------------------------------------------------------------
  # Linux Packaging (AppImage)
  # -------------------------------------------------------------
  package-linux:
    name: Package Linux (x86_64 AppImage)
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install System Dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y libgtk-4-dev libglib2.0-dev libcairo2-dev libpango1.0-dev wget file

      - name: Install Rust Toolchain
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: x86_64-unknown-linux-gnu

      - name: Build Release Binary
        run: cargo build --release --features gtk-backend

      - name: Build AppImage
        run: bash assets/linux/build-appimage.sh

      - name: Upload Linux Artifact
        uses: actions/upload-artifact@v4
        with:
          name: linux-appimage
          path: dist/linux/*.AppImage

  # -------------------------------------------------------------
  # macOS Packaging (.app Bundle & DMG)
  # -------------------------------------------------------------
  package-macos:
    name: Package macOS (Universal / aarch64)
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install Rust Toolchain
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: aarch64-apple-darwin

      - name: Build Release Binary
        run: cargo build --release --target aarch64-apple-darwin --features cocoa-backend

      - name: Assemble .app Bundle
        run: |
          mkdir -p dist/macos/MyApp.app/Contents/{MacOS,Resources}
          cp target/aarch64-apple-darwin/release/my_app dist/macos/MyApp.app/Contents/MacOS/
          cp assets/macos/Info.plist dist/macos/MyApp.app/Contents/
          cp assets/icons/AppIcon.icns dist/macos/MyApp.app/Contents/Resources/
          echo -n "APPL????" > dist/macos/MyApp.app/Contents/PkgInfo

      - name: Install create-dmg
        run: brew install create-dmg

      - name: Create DMG
        run: |
          create-dmg \
            --volname "MyApp Installer" \
            --window-pos 200 120 \
            --window-size 600 400 \
            --icon-size 100 \
            --icon "MyApp.app" 175 120 \
            --app-drop-link 425 120 \
            "dist/macos/MyApp-macos-arm64.dmg" \
            "dist/macos/MyApp.app"

      - name: Upload macOS Artifact
        uses: actions/upload-artifact@v4
        with:
          name: macos-dmg
          path: dist/macos/*.dmg

  # -------------------------------------------------------------
  # Publish GitHub Release
  # -------------------------------------------------------------
  publish-release:
    name: Publish Release Assets
    needs: [package-windows, package-linux, package-macos]
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Download Windows Artifacts
        uses: actions/download-artifact@v4
        with:
          name: windows-installer
          path: release-assets

      - name: Download Linux Artifacts
        uses: actions/download-artifact@v4
        with:
          name: linux-appimage
          path: release-assets

      - name: Download macOS Artifacts
        uses: actions/download-artifact@v4
        with:
          name: macos-dmg
          path: release-assets

      - name: Create Release
        uses: softprops/action-gh-release@v2
        with:
          files: release-assets/*
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

---

## Packaging Troubleshooting & Diagnostics

| Symptom | Root Cause | Remedy |
|---|---|---|
| **Buttons look like Windows 95 / flat gray** | Common Controls v6 not active on the thread that creates the controls (the backend activates it itself in `Win32Backend::new`, so check controls created on another thread or before the backend) | Embed `app.manifest` specifying `Microsoft.Windows.Common-Controls` version `6.0.0.0` via `winres` in `build.rs`, and run `scripts/check_downstream_comctl6.ps1` to confirm a manifest-less build gets v6. |
| **Window text is blurry on 4K display** | Missing High-DPI declaration in manifest | Ensure manifest specifies `<dpiAware>true/pm</dpiAware>` and `<dpiAwareness>PerMonitorV2</dpiAwareness>`. |
| **Linux binary fails: `cannot open shared object file: libgtk-4.so.1`** | Target machine lacks GTK 4 shared libraries | Distribute as Flatpak using `org.gnome.Platform` runtime, or bundle GTK 4 libraries with AppImage. |
| **macOS alerts: "MyApp is damaged and cannot be opened"** | App quarantine flag set; binary not notarized | Sign with Developer ID and run `xcrun notarytool submit --wait`. For local debugging: `xattr -d com.apple.quarantine MyApp.app`. |
| **macOS Dock icon shows generic executable icon** | Missing `CFBundleIconFile` or `.icns` corrupted | Verify `Info.plist` has `<key>CFBundleIconFile</key><string>AppIcon</string>` and `AppIcon.icns` is in `Contents/Resources/`. |
| **Windows SmartScreen blocks download** | New certificate with insufficient reputation | Sign with Authenticode EV certificate or wait for download reputation to accumulate across Microsoft telemetry. |

---

## Verification Checklist

Before publishing production distributions:

- [ ] **Windows**: Embedded manifest verified with `mt.exe -inputresource:target\release\my_app.exe;#1 -out:test.manifest`.
- [ ] **Windows**: Installer installs to `{autopf}\MyApp`, registers uninstaller in Control Panel, and runs cleanly on clean VM without dev tools.
- [ ] **Linux**: Flatpak passes `flatpak-builder --lint` checks and validates against GNOME 46 runtime.
- [ ] **Linux**: AppImage executes on minimum supported distribution (e.g. Ubuntu 22.04 LTS).
- [ ] **macOS**: `codesign --verify --deep --strict MyApp.app` exits with code 0.
- [ ] **macOS**: `spctl --assess -vvv --type install MyApp.dmg` returns `source=Notarized Developer ID`.
- [ ] **Checksums**: SHA-256 sums generated and published alongside all release assets.
