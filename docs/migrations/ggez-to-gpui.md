# ggez to GPUI migration

## Goal and scope

Replace ggez's rendering and event loop with GPUI while preserving SnITCH's existing behavior: SNES input polling, RetroSpy-compatible skins, configuration and log locations, keyboard shortcuts, window sizing, and supported release channels. This is a framework migration, not a feature redesign.

Track implementation progress here. Link the pull request or commit that completes each substantial item from the corresponding checklist entry.

## Checklist

### 1. Validate GPUI and platform support

- [x] Select and record the GPUI crate versions and licensing.
- [ ] Build a minimal window prototype using `gpui` and `gpui_platform::application`.
- [ ] Verify the prototype builds in CI for macOS, Windows, and Linux.
- [ ] Verify Linux launch on both X11 and Wayland, including the Flatpak environment.
- [ ] Confirm GPUI's current native build dependencies, runtime libraries, and minimum macOS deployment target.
- [ ] Confirm the existing release packaging can ship the GPUI binary without breaking artifact names or desktop integration.

**macOS feasibility notes (2026-12-21):** Pin the prototype to `gpui` and
`gpui_platform` 0.3.0, both Apache-2.0. The sample is behind the
`gpui-prototype` feature so the current application and non-macOS CI builds
remain unchanged. GPUI's macOS setup requires full Xcode with the Metal
compiler and `metallib`; the current development machine has only Command Line
Tools, so the default prototype build stops at the missing `metal` compiler.
Install full Xcode, open it once to finish setup, then select it and accept the
license:

```sh
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license accept
```

Verify the installation with `xcodebuild -version`,
`xcrun --sdk macosx metal --version`, and
`xcrun --sdk macosx --find metallib`. The active shell may also override
`stable` with Rust 1.97.1, which fails in `gpui-macros` on the unstable
`trim_prefix` API. Use the installed Rust 1.100.1 stable toolchain explicitly:

```sh
rustup run stable cargo run --example macos_gpui_prototype --features gpui-prototype
```

The sample type-checks locally with GPUI's `runtime_shaders` feature, but that
does not validate the default shader-build path or a visible launch. The macOS
CI job checks for the full toolchain and builds the default sample; its result
has not yet been verified. GPUI documents macOS 12.0 as the Metal shader build
target, but explicitly does not identify that as the minimum runtime version.
The existing bundle minimum (10.12) is therefore unverified and has not been
changed.

**Gate:** do not begin replacing the app's rendering/event loop until the prototype builds on supported CI runners and the Linux backends and packaging requirements are understood.

### 2. Decouple skin data from ggez

- [ ] Separate parsed skin metadata from renderer-owned image handles in `src/skins/`.
- [ ] Keep the skin model independent of GPUI and ggez: background and button asset paths, dimensions, and button coordinates.
- [ ] Preserve the existing RetroSpy XML format, skin validation, button mapping, and skin/background cycling.
- [ ] Add or retain focused tests for valid/invalid skins, button ordering, and missing required assets.
- [ ] Add a GPUI asset-loading layer with clear errors for unavailable or invalid images.

### 3. Add GPUI rendering and interactions

- [ ] Create the GPUI application/window and root view.
- [ ] Render the selected background and all 12 button overlays at their existing XML-defined coordinates and image-native sizes.
- [ ] Preserve window dimensions, resizing behavior, title/layout updates, and visible error messages.
- [ ] Bind `j`/`k` for layouts, `h`/`l` for skins, and `b` for backgrounds; verify wraparound and state updates.

### 4. Keep USB polling off the UI thread

- [ ] Check `rusb2snes::SyncClient` thread-safety and choose a worker/channel design that respects its constraints.
- [ ] Keep connection, attach, polling, and reconnect operations out of GPUI event handlers and rendering.
- [ ] Keep the USB client owned by the polling worker; send it layout changes and publish button/connection/error state back to the UI.
- [ ] Preserve current connect, attach, disconnect, reconnect, and error-display behavior.
- [ ] Verify the UI remains responsive while the endpoint is unavailable or slow.

### 5. Switch application startup and remove ggez

- [ ] Replace ggez startup and event-loop wiring in `src/main.rs` with GPUI application startup.
- [ ] Preserve config loading, the optional config-path argument, logging initialization, and top-level error reporting.
- [ ] Remove ggez-specific APIs from rendering, skin loading, and application state.
- [ ] Remove ggez from `Cargo.toml` after no code paths depend on it.

### 6. Update CI, distribution, and documentation

- [ ] Add GPUI's required Linux build dependencies and platform features to `.github/workflows/build.yaml`.
- [ ] Verify `.github/workflows/release.yaml` builds and packages all currently published target artifacts.
- [ ] Verify Flatpak runtime libraries, permissions, and launch behavior; update vendored Cargo sources if they are used by the build.
- [ ] Verify the macOS app bundle, icon, signing, and deployment target.
- [ ] Update README and appstream metadata to describe GPUI instead of ggez.
- [ ] Preserve config/log paths, release asset names, and desktop integration unless a documented platform limitation requires a change.

### 7. Verify parity and finish

- [ ] Run formatting, unit tests, release builds, and platform packaging checks.
- [ ] Compare representative skins against the current app at native dimensions.
- [ ] Manually verify all button overlays, skin/background/layout shortcuts, resizing, connection errors, and disconnect/reconnect behavior.
- [ ] Search the repository for stale ggez references and remove only migration-related leftovers.
- [ ] Link final verification results and the merge/release PR here.

## Completion criteria

The migration is complete when ggez is no longer a dependency, the supported CI/release targets build, and the behavior and packaging checks above pass with no known regressions to existing configuration or skin compatibility.
