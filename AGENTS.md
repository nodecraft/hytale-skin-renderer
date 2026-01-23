# Repository Guidelines

## NOTE: ALL FILES INSIDE OF THE `assets/` FOLDER ARE PROTECTED AND SHOULD NOT BE MODIFIED. THESE ARE CORE GAME ASSETS AND ARE IMMUTABLE.
## NOTE: ALL FILES INSIDE OF THE `references/` FOLDER ARE PROTECTED AND SHOULD NOT BE MODIFIED. THESE ARE CORE GAME ASSETS AND ARE IMMUTABLE.

## Project Structure & Module Organization
- `src/` contains the core library modules:
  - Core: `animation`, `asset_provider`, `camera`, `cosmetics`, `cosmetic_attachment`, `error`, `geometry`, `math`, `models`, `output`, `playerdb`, `render_pipeline`, `renderer`, `scene`, `skin`, `texture`
  - `renderer/` subdirectory: `clip`, `config`, `debug`, `face`, `math`, `mod`, `postprocess`, `rasterizer`
- `src/main.rs` is the single CLI entry point (`hytale-renderer`) that supports multiple pipelines via `--pipeline` flag.
- `tests/` contains test suites: `integration.rs`, `geometry_tests.rs`, `lighting_tests.rs`, `renderer_tests.rs`
- `tests/fixtures/` stores sample `.blockymodel` and JSON inputs for testing.
- `assets/` includes example models, animations, textures, and tint gradients used by the CLI tools.
- `target/` is Cargo build output (ignored in reviews).

## Build, Test, and Development Commands
- `cargo build` compiles the library and binary.
- `cargo run -- --help` shows all CLI options for the unified `hytale-renderer` tool.
- `cargo run -- --pipeline body` renders still images (default pipeline).
- `cargo run -- --pipeline gif` renders GIF animations.
- `cargo run -- --pipeline webm` renders WebM animations.
- Common flags: `--model`, `--animation`, `--texture`, `--output`, `--skin`, `--camera`, `--size`, `--fps`, `--cycles`, etc.
- `cargo test` runs all tests (integration, geometry, lighting, renderer).

## Coding Style & Naming Conventions
- Rust 2021 edition; follow `rustfmt` defaults (4-space indentation, standard brace style).
- Names: `snake_case` for modules/functions/files, `CamelCase` for types/traits, `SCREAMING_SNAKE_CASE` for constants.
- Keep module-level docs concise; prefer small, focused functions for renderer and scene logic.

## Testing Guidelines
- Multiple test suites: `integration.rs` (full pipeline), `geometry_tests.rs`, `lighting_tests.rs`, `renderer_tests.rs`.
- Integration tests exercise the full render pipeline; keep fixtures in `tests/fixtures/` up to date.
- Tests may skip if fixtures are missing locally; avoid removing fixtures unless replacing them.
- Add/adjust tests when changing geometry, scene graph, rendering logic, or output formats.

## Commit & Pull Request Guidelines
- Commit messages follow `type: subject` (examples: `feat: ...`, `fix: ...`, `wip: ...`).
- PRs should include a short description, test command output, and before/after renders (PNG/GIF) for visual changes.
