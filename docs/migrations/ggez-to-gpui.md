# ggez to GPUI migration

## Goal and scope

Replace ggez's rendering and event loop with GPUI while preserving SnITCH's
existing behavior: SNES input polling, RetroSpy-compatible skins, configuration
and log locations, keyboard shortcuts, window sizing, and supported release
channels. This is a framework migration, not a feature redesign.
For macOS, the GPUI migration targets Apple Silicon (arm64); Intel macOS is
out of scope. Validate currently maintained macOS releases rather than macOS
11. Linux and Windows release targets remain in scope.

Track implementation progress here. Link the pull request or commit that
completes each substantial item from the corresponding checklist entry.

## Checklist

### 1. Validate GPUI and platform support

- [x] Select and record the GPUI crate versions and licensing.
- [x] Build a minimal window prototype using `gpui` and `gpui_platform::application`.
- [x] Verify the prototype builds in CI for macOS, Windows, and Linux.
- [x] Verify Linux launch on both X11 and Wayland.
- [x] Confirm GPUI's current Linux native build dependencies and runtime libraries.
- [ ] Confirm the existing release packaging can ship the GPUI binary without
  breaking artifact names or desktop integration.

**macOS feasibility notes (2026-12-21):** Pin the prototype to `gpui` and
`gpui_platform` 0.3.0, both Apache-2.0. The sample is behind the
`gpui-prototype` feature so the current application and non-macOS CI builds
remain unchanged. GPUI's macOS setup requires full Xcode with the Metal
compiler and `metallib`. The prototype has now been confirmed working on
macOS with Metal installed. For a fresh setup, install full Xcode, open it once
to finish setup, then select it and accept the license:

```sh
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license accept
```

Verify Xcode with `xcodebuild -version`, `xcrun --sdk macosx metal --version`,
and `xcrun --sdk macosx --find metallib`. The active shell may also override
`stable` with Rust 1.97.1, which fails in `gpui-macros` on the unstable
`trim_prefix` API; use the installed Rust 1.100.1 stable toolchain explicitly:

```sh
rustup run stable cargo run --example macos_gpui_prototype --features gpui-prototype
```

The prototype confirmation covers the default Metal shader-build path and a
visible macOS launch. [GPUI's macOS documentation](https://gpui.rs/docs/platforms/macos/)
states that its macOS 12.0 Metal shader build target does not establish a
standalone application's minimum runtime version. On Apple Silicon with Rust
1.100.1 and Xcode 27.3, `vtool -show-build` reports `minos 11.0` for the
prototype; that is the Mach-O deployment target, not proof it runs on macOS
11 or a requirement to support that release. Determining an exact minimum
runtime version is not a migration gate. The existing bundle minimum (10.12)
remains unchanged.

**Linux feasibility notes (2026-12-21):** The prototype is pinned behind the
`gpui-prototype` feature and builds with the same GPUI 0.3.0 crates on Linux.
Enable `gpui_platform`'s `wayland` and `x11` features explicitly; each backend
is compiled and the prototype remains alive through both the active Wayland
session and an X11 fallback in local validation. The Linux CI build also
installs `libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`, `libxcb1-dev`,
`libxkbcommon-x11-dev`, and `libfontconfig1-dev` in addition to the existing
ALSA and udev development packages. The dedicated
`.github/workflows/gpui-prototype.yaml` workflow builds the Linux prototype on
Linux and Windows and the macOS prototype on macOS. The Linux launch checks
exercise X11 through Xvfb and Wayland through Weston running on Xvfb; the
Wayland headless backend had no `wl_seat`, which GPUI requires. The Wayland
check waits for Weston to create its socket and verifies that the prototype
remains running for ten seconds. Both checks passed in
[run 51048914988](https://github.com/ChTPwner/SnITCH/actions/runs/51048914988/job/157615740319).

**Packaging feasibility notes (2026-12-22):** The existing macOS packaging
script was run in an isolated directory with the Apple Silicon GPUI debug
prototype substituted for `target/release/SnITCH`. The resulting
`SnITCH-arm64.dmg` passed image and ad-hoc signature verification; its app
bundle, icon, and `/Applications` link were present, and its executable remained
running for five seconds on macOS 27.3. A similar packaging smoke check passed
on the macOS 26.7.3 arm64 CI runner in
[run 51048914988](https://github.com/ChTPwner/SnITCH/actions/runs/51048914988/job/157615740780).
The prototype workflow also stages Linux and Windows binaries using the release
asset names, and runs the staged Linux binary through both display backends;
these new checks still require CI verification. This is not yet proof of the
final release binary or of Windows, Linux, or Flatpak packaging. The release
workflow produces an arm64 macOS DMG; the Flatpak manifest is deferred and
references a different Linux asset name. Verify those channels and their desktop
integration before marking the packaging item complete.

**Gate:** do not begin replacing the app's rendering/event loop until the
prototype builds on supported CI runners and the Linux backends and packaging
requirements are understood.

### 2. Decouple skin data from ggez

- [x] Separate parsed skin metadata from renderer-owned image handles in
  `src/skins/`.
- [x] Keep the skin model independent of GPUI and ggez: background and button
  asset paths, dimensions, and button coordinates.
- [x] Preserve the existing RetroSpy XML format, skin validation, button
  mapping, and skin/background cycling.
- [x] Add or retain focused tests for valid/invalid skins, button ordering,
  and missing required assets.
- [ ] Add a GPUI asset-loading layer with clear errors for unavailable or invalid images.

### 3. Add GPUI rendering and interactions

- [ ] Create the GPUI application/window and root view.
- [ ] Render the selected background and all 12 button overlays at their
  existing XML-defined coordinates and image-native sizes.
- [ ] Preserve window dimensions, resizing behavior, title/layout updates,
  and visible error messages.
- [ ] Bind `j`/`k` for layouts, `h`/`l` for skins, and `b` for backgrounds;
  verify wraparound and state updates.

### 4. Keep USB polling off the UI thread

- [ ] Check `rusb2snes::SyncClient` thread-safety and choose a worker/channel
  design that respects its constraints.
- [ ] Keep connection, attach, polling, and reconnect operations out of GPUI
  event handlers and rendering.
- [ ] Keep the USB client owned by the polling worker; send it layout changes
  and publish button/connection/error state back to the UI.
- [ ] Preserve current connect, attach, disconnect, reconnect, and error-display behavior.
- [ ] Verify the UI remains responsive while the endpoint is unavailable or slow.

### 5. Switch application startup and remove ggez

- [ ] Replace ggez startup and event-loop wiring in `src/main.rs` with GPUI
  application startup.
- [ ] Preserve config loading, the optional config-path argument, logging
  initialization, and top-level error reporting.
- [ ] Remove ggez-specific APIs from rendering, skin loading, and application state.
- [ ] Remove ggez from `Cargo.toml` after no code paths depend on it.

### 6. Update CI, distribution, and documentation

- [x] Add GPUI's required Linux build dependencies and platform features to
  `.github/workflows/gpui-prototype.yaml`.
- [ ] Verify `.github/workflows/release.yaml` builds and packages all supported
  target artifacts.
- [ ] Verify Flatpak runtime libraries, permissions, and launch behavior;
  update vendored Cargo sources if they are used by the build.
  **Deferred until Flatpak is ready.**
- [ ] Verify the Apple Silicon macOS app bundle, icon, and signing.
- [ ] Update README and appstream metadata to describe GPUI instead of ggez.
- [ ] Preserve config/log paths, release asset names, and desktop integration
  unless a documented platform limitation requires a change.

### 7. Verify parity and finish

- [ ] Run formatting, unit tests, release builds, and platform packaging checks.
- [ ] Compare representative skins against the current app at native dimensions.
- [ ] Manually verify all button overlays, skin/background/layout shortcuts,
  resizing, connection errors, and disconnect/reconnect behavior.
- [ ] Search the repository for stale ggez references and remove only migration-related leftovers.
- [ ] Link final verification results and the merge/release PR here.

## Completion criteria

The migration is complete when ggez is no longer a dependency, the supported
CI/release targets build, and the behavior and packaging checks above pass with
no known regressions to existing configuration or skin compatibility.
