# Roxel

A lightweight, open-source voxel editor for desktop: a single-window Bevy app with an egui UI, plus `rox`, a headless CLI that reads, converts, builds and renders the same models.

Read before working. Project knowledge is split by subdirectory so context stays small, and Claude Code lazy-loads each subdir's `CLAUDE.md` when reading files under it. Open the relevant one before editing:

- **`src/CLAUDE.md`** — core data flow (`VoxelGrid`, chunks, `History`, mesher, picking, preview), tools, camera, gizmo, canvas chrome, lighting, color space, snapshot, onboarding, updater, command-palette dispatch. Also `.rox` project format and new-project flow.
- **`roxel-core/src/io/CLAUDE.md`** — file I/O: async dialog rule, axis remaps, AABB-shift, format specifics (`.vox`/`.qb`/`.gox`/`.obj`/`.gltf`/`.svg`/`.ase`), shared helpers, persisted resources (`palettes.ron`, `recent.ron`).
- **`src/ui/CLAUDE.md`** — egui surface implementation: panels and floating surfaces, widget helpers, theme + preferences plumbing, font loading, icons, toasts, focus mode, mac titlebar, command-palette draw, onboarding overlay.
- **`DESIGN.md`** — the design system: colors, typography, spacing, radius, elevation, icons, components, states, copy, motion. **Read before any visual change** (UI, canvas chrome, docs styling). Not lazy-loaded — open it yourself.
- **`docs/CLAUDE.md`** — user-facing docs: page map, which feature changes touch which page, the keep-current rule. Read when adding/altering user-facing behavior.

## Commands

- `cargo run` — dev build (opt-level=1 crate, 0 deps)
- `cargo run --features dev` — faster link via Bevy shared lib
- `cargo run --release` — release
- `cargo check` — iterate with this, not `cargo build`
- `cargo test --workspace` — unit tests (root crate, `roxel-core`, `roxel-cli`)
- `cargo run -p roxel-cli -- <args>` — the headless `rox` CLI
- `cargo fmt` / `cargo clippy`
- `scripts/release --dry-run` — what the next release would be

### Git hooks

Tracked in `.githooks/`. Opt in once per clone: `git config core.hooksPath .githooks`.

- `pre-commit` — `cargo fmt --all -- --check`
- `pre-push` — `cargo clippy --workspace --all-targets --no-deps -- -D warnings`, then `cargo test --workspace`

CI re-runs all three (fmt, clippy `-D warnings`, test), so `--no-verify` is caught upstream. Clippy is a hard gate — keep the tree warning-free.

## Layout

Single-window Bevy 0.20 app, `bevy_egui` UI, `bevy_panorbit_camera` viewport. Three-crate workspace: the `roxel` binary (`src/main.rs`), the `roxel-core` lib (grid, history, shapes, mesher, palettes, face projection and every file format, imported as `roxel::`), and `roxel-cli`, the headless `rox` binary (no Bevy renderer; `info`, `convert`, `apply` (RON op lists) and `render`, the last an ortho camera plus a depth-buffered rasterizer over `roxel::projection`). The CLI bin is `rox`, never `roxel`: it would collide with the app's `Roxel` bin on case-insensitive macOS.

### Bevy registration

`EguiPlugin` added with `auto_create_primary_context: false` (via `EguiGlobalSettings`) — required by the gizmo secondary camera. New resources: register with `init_resource` in `main.rs`. `Palettes` is the exception — uses `insert_resource(Palettes::with_user_loaded())` so user palettes load on startup.

## Invariants and footguns

Apply everywhere — read before editing any module.

- **Mutations through `History::record`**, never `grid.set` directly. Undo cap `MAX_UNDO = 200`. New stroke clears redo.
- **Async file dialogs only.** Sync `rfd::FileDialog` blocks winit on macOS (beachball). Go through `PendingDialog`. Never reintroduce sync `rfd::FileDialog::*` in egui draw code.
- **`p.y >= 0`** — writes below floor silently refused at `VoxelGrid::set`.
- **Follow `DESIGN.md`.** Every size resolves to a `src/ui/tokens.rs` token and every color to a `Theme` field — no inline literals; add a token if none fits. Build from `src/ui/widgets.rs` helpers, not hand-rolled egui windows or hlines.
- **No `eprintln!` for user-facing I/O errors.** Use `Toasts` — terminal output is invisible in packaged apps. Internal diagnostics (dropped-voxel counts) can still go to stderr.
- **`Preferences` field changes:** every field after `theme` is `#[serde(default)]`. New fields need a default provider or older `preferences.ron` becomes unparseable and reverts to `Default`.
- **App-level write paths:** `NewProject.apply` clears the grid (don't poke `VoxelGrid` from UI). `Palettes` mutations must call `io::palettes::save(...)` — no autosave.
- **Buttons render icons only**, never Unicode glyphs or emoji.

## Conventions

- Conventional Commits with Title-Case scopes: `feat(Tools): …`. The body explains why.
- A `feat`, `fix` or `perf` commit that someone using Roxel would notice adds a line under `## [Unreleased]` in `CHANGELOG.md` (Added, Changed, Fixed or Removed), in the same commit, written for them, not as a code summary.
- This repo is public. Keep real names, logins, paths and work data out of code, fixtures, docs, the changelog and commits.
- Breaking means `.rox` files or `preferences.ron` that no longer open, changed `rox` flags or output, or plugins written for the current `apiVersion` that stop working.
- The plugin API is the JS surface in `docs/src/roxel.d.ts`, the spec: change it first, with `docs/src/plugin-api.md`. `roxel-core` types behind it stay free to refactor.

### Tests

Tests are inline `#[cfg(test)] mod tests` at the bottom of each `src/*.rs` and `roxel-core/src/*.rs`. No `tests/` dir; the only lib target is `roxel-core` (`roxel-cli` tests live in its bin target). Coverage focuses on pure logic (grid, history, shapes, picking, mesh, camera, theme, io::*). **Don't spin up a Bevy `App` in tests** — exercise pure functions. File-IO tests use `std::env::temp_dir()`; don't add `tempfile`.

**Always add/update tests when adding/modifying a feature** — `cargo test --workspace` is a pre-push gate.

### Features: every surface, every doc

Roxel has four ways in: the app, the `rox` CLI, the plugin API and plugin UI. **When adding or changing a feature, decide for each surface whether the feature should reach it, and document every surface it reaches in the same change.** State what you decided per surface in the plan or PR description. Skipping a surface is fine; skipping it silently isn't. A feature with code but no docs isn't done.

| Surface | Reach it when… | Docs to update |
| --- | --- | --- |
| **App** | always (it's the main surface) | the matching page in `docs/CLAUDE.md`'s page map (`tools.md`, `keyboard-shortcuts.md`, `preferences.md`, …); `README.md` Features/Controls if it's marquee |
| **CLI** | the feature works headless: grid edits, formats, palettes, rendering. Add a `rox` command or flag, or a `rox apply` RON op | `docs/src/command-line.md`, plus the hand-written `USAGE` string in `roxel-cli/src/main.rs` |
| **Plugin API** | a plugin could reasonably want to drive or read it. Add a `ctx` method, manifest field or `panel` row | spec first, before code: `docs/src/roxel.d.ts` and `docs/src/plugin-api.md`. Add or extend an example in `docs/src/plugins/examples/` when the usage isn't obvious |
| **Plugin UI** | plugin toolbar buttons, menu items or inspector panels should interact with it | `docs/src/plugins.md` |

Put the logic in `roxel-core` where it's renderer-free, so the app, `rox` and the plugin host share it rather than reimplement it. Docs live in `docs/src/*.md` (generator-agnostic markdown, rendered by mdBook); see `docs/CLAUDE.md` for the full page map and conventions. Not CI-gated; it rides on this rule.

## Releasing

Releases happen only when asked. Never bump, tag or publish on your own.

- `scripts/release [auto|patch|minor|major|X.Y.Z] [--dry-run]` works out the bump from commits since the last tag, writes `[workspace.package] version` in `Cargo.toml`, turns `## [Unreleased]` into the version's section, commits `chore(Release): X.Y.Z`, tags `vX.Y.Z` and pushes. It stops if `[Unreleased]` is empty while there are `feat`/`fix`/`perf` commits.
- Only the pushed `v*` tag runs `.github/workflows/release.yml`. It fails when the tag doesn't match `Cargo.toml`, and uses `scripts/changelog-notes` for the release body. A tag without the `v` (`0.14.0`) silently never triggers the workflow.
- The `rox` formula (`packaging/homebrew/rox.rb`) and the `Roxel.app` cask (`packaging/homebrew/roxel.rb`) are templates. `starzonmyarmz/homebrew-tap` renders them from `main` against the latest release's `SHA256SUMS` (`@VERSION@`, `@SHA256:<file>@`), hourly or when its Update workflow is run. Roxel's release pushes nothing to the tap and needs no token for it. Edit them here, never in the tap, and keep each `@SHA256:<file>@` naming a file the release uploads.
- Put release notes under `## [Unreleased]` in `CHANGELOG.md`. `scripts/release` renames that section to the version; don't add version headings yourself.
