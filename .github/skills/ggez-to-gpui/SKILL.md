---
name: ggez-to-gpui
description:
  Use when implementing or reviewing SnITCH's migration from ggez to GPUI,
  including rendering, input polling, platform builds, and packaging.
---

# SnITCH ggez-to-GPUI migration

Use this skill for code changes that advance the SnITCH ggez-to-GPUI rewrite.
The progress checklist is
[`docs/migrations/ggez-to-gpui.md`](../../../docs/migrations/ggez-to-gpui.md);
keep it aligned with completed work and link substantial PRs or commits there.

## Migration contract

Treat this as a framework replacement, not a UX redesign. Preserve:

- SNES input polling through `rusb2snes`, including connection, attach,
  disconnect, reconnect, and error behavior.
- The current configuration format, optional config-path argument, settings
  and log locations, and logging behavior.
- RetroSpy-compatible skin XML, the 12-button mapping, background selection,
  and skin selection.
- Existing keyboard shortcuts: `j`/`k` for layouts, `h`/`l` for skins, and `b`
  for backgrounds.
- Image-native button sizing and XML-defined coordinates, background sizing,
  window title/layout updates, and supported release channels.

Keep controller and skin-domain logic independent of both GUI frameworks
wherever practical. Do not retain ggez-specific image/context types in the skin
model.

## Implementation workflow

1. **Check the migration checklist and current code.** Identify the smallest
   unchecked deliverable and read its direct dependencies. Avoid unrelated
   cleanup.
2. **Resolve platform constraints early.** Before replacing the main loop,
   verify the chosen GPUI crates/version, required platform features, CI build
   dependencies, Linux X11 and Wayland behavior, Flatpak runtime requirements,
   and macOS deployment target. Record decisions and update the checklist.
3. **Separate data from rendering.** Parse skin paths, dimensions, coordinates,
   and button identity into framework-neutral data. Load renderer-specific
   image handles in the GPUI layer. Keep parser and mapping behavior testable
   without opening a window.
4. **Build the GPUI view around the existing model.** Render the background and
   button overlays at their established positions. Route keyboard actions
   through GPUI and keep title, size, error, and selection state synchronized.
5. **Keep USB I/O non-blocking.** `ControllerAddresses::pushed` calls
   synchronous `SyncClient` operations. Do not perform connection or polling
   work from GPUI event handlers or render methods. Check `SyncClient`'s
   thread-safety before choosing an execution model; if using a worker, keep
   the client owned by that worker and exchange only the required requests and
   state updates.
6. **Migrate packaging with the application.** Update platform build
   dependencies and verify each existing release target. Preserve release
   artifact names, Flatpak permissions/runtime, macOS bundle behavior, and app
   metadata unless a verified GPUI constraint requires a documented change.
7. **Verify and record.** Run the smallest relevant tests while iterating, then
   formatting, tests, release builds, and packaging checks for the completed
   phase. Manually check rendering parity and USB reconnect/error behavior.
   Mark checklist items complete only after evidence exists.

## Useful code boundaries

- `src/main.rs`: current ggez context creation and application entry point.
- `src/input_viewer.rs`: current rendering, shortcuts, window title/size, and USB polling integration.
- `src/skins/`: ggez-dependent image loading and skin/background descriptions.
- `src/controller/`: button state, layout selection, and synchronous USB reads.
- `Cargo.toml`: framework dependencies.
- `.github/workflows/` and `dist/`: CI, release, and platform packaging.

## Good and bad migration patterns

**Good:** introduce a framework-neutral skin descriptor, test that it preserves
XML coordinates and button mapping, then load those assets from the GPUI view.

**Avoid:** passing GPUI or ggez contexts into controller/model parsing, or
changing the skin file format to make the new renderer easier.

**Good:** have a polling task/worker perform blocking USB operations and
notify the GPUI state when button or connection state changes.

**Avoid:** polling synchronously from `Render::render` or a UI event callback;
a slow or unavailable endpoint can stall the entire window.

**Good:** gate the larger port on a minimal GPUI app building and launching on
supported operating systems and Linux backends.

**Avoid:** removing ggez before the GPUI platform dependencies and release
packaging have been proven in CI.
