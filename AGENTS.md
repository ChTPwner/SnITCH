# AGENTS.md

## Project overview

SnITCH is a Rust desktop input HUD for SNES controller data. It uses GPUI for
rendering, with RetroSpy-compatible skin support and rusb2snes/SNI
connectivity.
Preserve existing behavior unless the request explicitly changes it.

## Repository layout

- `src/main.rs`: application entry point, configuration and logging startup.
- `src/gpui_viewer.rs`: GPUI window, rendering, and keyboard shortcuts.
- `src/controller/`: layout selection, button state, memory addresses, and the
  USB polling worker.
- `src/skins/`: skin XML parsing, asset metadata, and image loading.
- `src/configuration/`: settings loading and platform-specific configuration
  paths and logging.
- `confs/`: example configuration files.
- `dist/`: platform-specific packaging and distribution assets.

## Runtime architecture

- GPUI owns the window, rendering, focus, mouse interaction, and key handling.
- Controller layouts, memory addresses, and 12-button state live under
  `src/controller/`.
- RetroSpy-compatible XML and image loading live under `src/skins/`.
- USB polling runs through `UsbPolling` and must remain outside GPUI render
  and event-handler paths.
- Configuration uses the existing TOML format and platform-specific settings
  paths. Do not silently change defaults or formats.

## Working conventions

- Make surgical changes and keep controller, skin, configuration, and UI
  concerns separated.
- Follow existing Rust edition, module, naming, and error-handling patterns.
- Keep parsing and domain logic independent from GPUI types wherever
  practical.
- Do not alter the settings TOML format or documented RetroSpy skin XML format
  without an explicit requirement.
- Preserve the optional configuration-file command-line argument.
- Preserve platform-specific settings and log paths documented in `README.md`.
- Use `log`/`fern` for application logging; do not replace it with ad hoc
  output in normal code paths.
- Preserve the 12-button controller mapping, skin and background cycling,
  keyboard shortcuts (`j`/`k`, `h`/`l`, `b`, Escape), native physical-pixel
  image dimensions, and XML-defined coordinates.
- Keep blocking `rusb2snes::SyncClient` operations on the USB polling worker,
  and account for worker replacement and stalled-worker behavior.
- Do not edit files under `target/` or committed build/package outputs unless
  the task explicitly requires it.
- Do not undo unrelated worktree changes.

## Validation

Run the smallest relevant check during development, then broader checks before
considering a change complete.

```sh
cargo fmt --all
cargo test
cargo check --all-targets
cargo clippy --all-targets --all-features -- -D warnings
```

The repository pre-commit configuration also checks formatting, TOML, Markdown,
gitleaks, Cargo checks, Clippy, and trailing whitespace. Where available, run:

```sh
prek run --all-files
```

After the agent finishes a commit session, run `prek run --all-files` and
report its result before considering the commit session complete.

## Testing and review

- Add focused Rust tests for behavior that is introduced or fixed, especially
  configuration parsing, skin validation, button mapping, and state cycling.
- Test edge cases and invalid/missing assets rather than only happy paths.
- For UI or USB behavior that cannot be exercised automatically, state exactly
  what manual verification is still needed.
- Before finishing, inspect `git --no-pager diff` and report pre-existing
  unrelated worktree changes separately.
