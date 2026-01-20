# Hytale Skin Renderer

## NOTE: ALL FILES INSIDE OF THE `assets/` FOLDER ARE PROTECTED AND SHOULD NOT BE MODIFIED. THESE ARE CORE GAME ASSETS AND ARE IMMUTABLE.
## NOTE: ALL FILES INSIDE OF THE `references/` FOLDER ARE PROTECTED AND SHOULD NOT BE MODIFIED. THESE ARE CORE GAME ASSETS AND ARE IMMUTABLE.

## Project Overview
This project is a Rust-based tool designed to parse and render Hytale `.blockymodel` files. It produces PNG images or GIFs, allowing for the visualization of Hytale skins and animations. The core logic handles geometry generation, scene graph construction, and software-based rendering.

## Key Files
- `src/lib.rs`: The main library entry point, exposing modules and the high-level `render_blockymodel_to_png` function.
- `src/main.rs`: The CLI entry point for the `hytale-renderer` binary.
- `src/bin/*.rs`: Additional CLI tools for specific rendering tasks (animations, specific body parts).
- `Cargo.toml`: Project dependencies and configuration.
- `tests/integration.rs`: Integration tests ensuring the rendering pipeline works correctly with sample models.
- `assets/`: Contains all Hytale assets, including models, textures, animations, and tint gradients.
- `references/`: Contains references to earlier attempts at the renderer, the official Blockbench plugin, and screenshots of the player in-game.

## Usage

### Building
To build the project and all binaries:
```bash
cargo build
```

### Running the Renderer
To render a still image of a `.blockymodel`:
```bash
cargo run --bin hytale-renderer -- <path/to/model.blockymodel> [output.png] [path/to/texture.png]
```
Example:
```bash
cargo run --bin hytale-renderer -- assets/Common/Characters/Player.blockymodel output.png
```

### Running Tests
To run the integration tests:
```bash
cargo test
```

## Development Conventions
- **Code Style:** Follow standard Rust conventions (`rustfmt`).
- **Architecture:** The project is modular, separating concerns into parsing (`models`), scene management (`scene`), geometry (`geometry`), and rendering (`renderer`).
- **Testing:** Integration tests are crucial. When making changes, ensure `cargo test` passes and add new tests for significant features. Use `tests/fixtures/` for test models.
- **Dependencies:** Key libraries include `serde` (JSON), `image` (imaging), and `glam` (math).
