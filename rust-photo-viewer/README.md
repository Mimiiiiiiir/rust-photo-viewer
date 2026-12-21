# Rust Photo Viewer

Native Win32 desktop application written in Rust. It uses the real Windows 11 window frame and native Win32 controls, with a classic Windows 7 Photo Viewer-inspired layout.

## Current prototype

- Native Windows top-level window and standard Windows 11 frame
- Native Win32 buttons
- Open image dialog
- Display JPEG, PNG, BMP, GIF, TIFF using GDI+
- Previous/next image navigation in the opened image's folder
- Fit-to-window and 100% display modes
- Keyboard shortcuts: Left/Right, O, Esc

## Build

Requires Rust and the MSVC C++ Build Tools on Windows.

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo build --release
```

The executable is created at `target\release\rust-photo-viewer.exe`.

## Important prototype notes

This is the first functional foundation, not a feature-complete replacement yet. Rotation currently changes internal state but the GDI+ transform is not wired up; slideshow, thumbnails, EXIF, ICC color management, HEIC/RAW and polished toolbar icons are planned next. GDI+ is used as a temporary native Windows image decoder/rendering backend. The next engineering step is moving decoding/rendering to WIC + Direct2D while retaining the native Win32 shell.

## Project direction

- Keep the UI native: Win32 + DWM, no Electron, no WebView, no browser UI.
- Preserve the familiar Windows 7 Photo Viewer layout and interaction model.
- Use Windows 11's real system frame and native controls rather than faking Aero.
