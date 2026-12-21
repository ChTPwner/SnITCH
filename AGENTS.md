# AGENTS.md

## Project overview

SnITCH is a Rust desktop input HUD for SNES controller data. It currently
uses ggez for rendering and polling integration, with RetroSpy-compatible skin
support and rusb2snes/SNI connectivity.

The repository is also in the process of migrating rendering from ggez to
GPUI. Preserve existing behavior unless the request explicitly changes it.

## Repository layout

- `src/main.rs`: application entry point and ggez context setup.
- `src/input_viewer.rs`: rendering, event handling, keyboard shortcuts, and
  USB polling integration.
- `src/controller/`: layout selection, button state, memory addresses, and
  USB reads.
- `src/skins/`: skin XML parsing and asset metadata.
- `src/configuration/`: settings loading and platform-specific configuration
  paths and logging.
- `confs/`: example configuration files.
- `dist/`: platform-specific packaging and distribution assets.
- `docs/migrations/ggez-to-gpui.md`: migration scope and progress checklist.
- `.github/skills/ggez-to-gpui/SKILL.md`: detailed migration conventions.
- `examples/macos_gpui_prototype.rs`: optional GPUI feasibility prototype.

## Working conventions

- Make surgical changes and keep controller, skin, configuration, and UI
  concerns separated.
- Follow existing Rust edition, module, naming, and error-handling patterns.
- Keep parsing and domain logic independent from ggez and GPUI types wherever
  practical.
- Do not alter the settings TOML format or documented RetroSpy skin XML format
  without an explicit requirement.
- Preserve the optional configuration-file command-line argument.
- Preserve platform-specific settings and log paths documented in `README.md`.
- Use `log`/`fern` for application logging; do not replace it with ad hoc
  output in normal code paths.
- Do not edit files under `target/` or committed build/package outputs unless
  the task explicitly requires it.
- Do not undo unrelated worktree changes.

## Migration rules

For ggez-to-GPUI implementation or review, first read
`docs/migrations/ggez-to-gpui.md` and
`.github/skills/ggez-to-gpui/SKILL.md`.

- Treat the migration as a framework replacement, not a UX redesign.
- Preserve the 12-button mapping, skin and background cycling, keyboard
  shortcuts (`j`/`k`, `h`/`l`, `b`), native image dimensions, and
  XML-defined coordinates.
- Keep blocking `rusb2snes::SyncClient` operations outside GPUI event handlers
  and render methods.
- Do not remove ggez or change startup, packaging, or release behavior until
  the relevant migration gate is complete.
- Update the migration checklist when implementation or verification makes a
  checklist item complete, linking a commit or PR when available.

## Validation

Run the smallest relevant check during development, then broader checks before
considering a change complete.

```sh
cargo fmt --all
cargo test
cargo check --all-targets
cargo clippy --all-targets --all-features -- -D warnings
```

For the macOS GPUI prototype:

```sh
cargo build --example macos_gpui_prototype --features gpui-prototype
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
