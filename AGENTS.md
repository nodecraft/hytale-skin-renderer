# Repository Guidelines

## NOTE: ALL FILES INSIDE OF THE `assets/` FOLDER ARE PROTECTED AND SHOULD NOT BE MODIFIED. THESE ARE CORE GAME ASSETS AND ARE IMMUTABLE.
## NOTE: ALL FILES INSIDE OF THE `references/` FOLDER ARE PROTECTED AND SHOULD NOT BE MODIFIED. THESE ARE CORE GAME ASSETS AND ARE IMMUTABLE.

## Project Structure & Module Organization
- `src/` contains the core library (renderer, scene graph, models, animation, texture, output).
- `src/bin/` holds CLI tools: `hytale-renderer` (main entry), `render-gif`, `render-webm`, and `render-pelvis`.
- `tests/` contains integration tests; `tests/fixtures/` stores sample `.blockymodel` and JSON inputs.
- `assets/` includes example models, animations, and textures used by the CLI tools.
- `target/` is Cargo build output (ignored in reviews).

## Build, Test, and Development Commands
- `cargo build` compiles the library and all binaries.
- `cargo run --bin hytale-renderer -- <model.blockymodel> [output.png] [texture.png]` renders a still image.
- `cargo run --bin render-gif -- --help` lists GIF animation options (defaults use `assets/`).
- `cargo run --bin render-webm -- --help` lists WebM animation options (defaults use `assets/`).
- `cargo test` runs integration tests in `tests/integration.rs`.

## Coding Style & Naming Conventions
- Rust 2021 edition; follow `rustfmt` defaults (4-space indentation, standard brace style).
- Names: `snake_case` for modules/functions/files, `CamelCase` for types/traits, `SCREAMING_SNAKE_CASE` for constants.
- Keep module-level docs concise; prefer small, focused functions for renderer and scene logic.

## Testing Guidelines
- Integration tests exercise the full render pipeline; keep fixtures in `tests/fixtures/` up to date.
- Tests may skip if fixtures are missing locally; avoid removing fixtures unless replacing them.
- Add/adjust tests when changing geometry, scene graph, or output formats.

## Commit & Pull Request Guidelines
- Commit messages follow `type: subject` (examples: `feat: ...`, `fix: ...`, `wip: ...`).
- PRs should include a short description, test command output, and before/after renders (PNG/GIF) for visual changes.
