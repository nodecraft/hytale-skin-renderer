# Hytale Skin Renderer Technical Documentation

This document provides a detailed overview of the technical architecture and rendering pipeline of the Hytale Skin Renderer.

## Architecture Overview

The project is built in Rust (2021 edition) and follows a modular architecture designed for performance and clarity. It supports both CPU-based software rendering and optional GPU acceleration via wgpu.

### Core Modules

| Module | Path | Description |
|--------|------|-------------|
| `models` | `src/models.rs` | Parsing of `.blockymodel` and `.blockyanim` files |
| `scene` | `src/scene.rs` | Scene graph, node hierarchies, and bone-based transforms |
| `animation` | `src/animation.rs` | Animation playback and keyframe interpolation |
| `skin` | `src/skin.rs` | Skin configuration and tint resolution |
| `cosmetics` | `src/cosmetics.rs` | Cosmetic registry and metadata management |
| `cosmetic_attachment` | `src/cosmetic_attachment.rs` | Attaching cosmetics to skeleton, hair culling |
| `render_pipeline` | `src/render_pipeline.rs` | High-level render orchestration (`BodyRenderer`) |
| `renderer` | `src/renderer/` | Core rendering engine (CPU and GPU backends) |
| `camera` | `src/camera.rs` | Camera presets and projection systems |
| `geometry` | `src/geometry.rs` | 3D geometry generation from model data |
| `texture` | `src/texture.rs` | Texture loading and sampling |
| `output` | `src/output.rs` | PNG, GIF, and WebM export |
| `playerdb` | `src/playerdb.rs` | PlayerDB API integration for fetching skins |
| `asset_provider` | `src/asset_provider.rs` | Abstracted asset loading (filesystem, archives) |

### Renderer Submodules

| Module | Path | Description |
|--------|------|-------------|
| `rasterizer` | `src/renderer/rasterizer.rs` | CPU triangle rasterization |
| `clip` | `src/renderer/clip.rs` | Frustum clipping utilities |
| `face` | `src/renderer/face.rs` | Face/quad rendering logic |
| `config` | `src/renderer/config.rs` | Render and tint configuration |
| `math` | `src/renderer/math.rs` | Renderer-specific math utilities |
| `postprocess` | `src/renderer/postprocess.rs` | Post-processing effects |
| `debug` | `src/renderer/debug.rs` | Debug visualization utilities |
| `gpu` | `src/renderer/gpu.rs` | GPU rendering backend (optional) |

---

## Asset Loading & Parsing

Hytale assets are primarily JSON-based:

- **BlockyModel (`.blockymodel`)**: Defines geometry (cubes/planes), UV mapping, and the node hierarchy.
- **BlockyAnim (`.blockyanim`)**: Contains keyframe data for bone rotations, translations, and scales.
- **Skin JSON (`skin.json`)**: A high-level descriptor that specifies which cosmetics are active and what colors are used.

Parsing is performed using `serde_json` into strongly-typed Rust structures in `src/models.rs`.

### Asset Provider

The `asset_provider` module abstracts asset loading, supporting:
- Direct filesystem access
- ZIP archive extraction
- Memory-mapped assets

This enables the renderer to work with both extracted assets and packed game archives.

---

## The Rendering Pipeline

The rendering process follows a standard graphics pipeline, adapted for both software and hardware implementations.

### Pipeline Overview

```
┌─────────────────┐
│  Load Assets    │  models, textures, animations
└────────┬────────┘
         │
┌────────▼────────┐
│  Scene Setup    │  skeleton, cosmetics, tints
└────────┬────────┘
         │
┌────────▼────────┐
│  Animation      │  keyframe interpolation (per-frame for GIF/WebM)
└────────┬────────┘
         │
┌────────▼────────┐
│  Geometry       │  transform vertices, generate faces
└────────┬────────┘
         │
┌────────▼────────┐
│  Projection     │  camera view-projection matrix
└────────┬────────┘
         │
┌────────▼────────┐
│  Clipping       │  frustum clipping in clip space
└────────┬────────┘
         │
┌────────▼────────┐
│  Rasterization  │  CPU or GPU triangle fill
└────────┬────────┘
         │
┌────────▼────────┐
│  Post-process   │  supersampling downscale, effects
└────────┬────────┘
         │
┌────────▼────────┐
│  Output         │  PNG, GIF, or WebM encoding
└─────────────────┘
```

### 1. Scene Setup & Skinning

The `BodyRenderer` initializes the `SceneGraph` by applying the base animation pose. It then:

1. **Iterates through the skeleton**: Collects the base body parts (Pelvis, Chest, Head, etc.).
2. **Attaches Cosmetics**: For each selected cosmetic (e.g., Hair, Cape), the renderer loads the corresponding `.blockymodel`, maps its nodes to the player's skeleton, and collects the geometry.
3. **Applies Tints**: Each face is associated with a specific `TintGradient` based on the character's configuration.

### 2. Geometry Processing

Each "Face" (a quad or plane) undergoes several transformations:

- **Model-to-World Transform**: Applied based on the node hierarchy and animation state.
- **World-to-Clip Projection**: The `Camera` generates a View-Projection matrix using `glam`.
- **Frustum Clipping**: Faces are clipped against the view frustum in clip space. If a face is partially outside the view, new vertices are generated to keep it within bounds.

### 3. Visibility & Culling

- **Backface Culling**: Calculated using the signed area of the projected triangle in screen space. If the winding order is clockwise (relative to the camera), the face is culled (unless it's marked as `double_sided`).
- **Depth Buffering (Z-Buffer)**: A per-pixel depth buffer (initialized to `f32::MAX`) ensures correct visibility of overlapping surfaces.

### 4. Rasterization Engine

#### CPU Backend (Default)

The core rasterizer (`src/renderer/rasterizer.rs`) processes triangles using **Barycentric Coordinates**:

1. **Bounding Box**: For each triangle, a screen-space bounding box is calculated.
2. **Per-pixel Sampling**: For every pixel in the bounding box:
   - Compute barycentric weights (u, v, w).
   - If the pixel is inside the triangle (u, v, w >= 0):
     - **Interpolate Depth**: Calculate the Z value and compare it against the `depth_buffer`.
     - **Interpolate UVs**: Fetch texture coordinates.
     - **Sample Texture**: Support for point sampling and bilinear filtering.
     - **Apply Tinting**: If the sampled pixel is "tintable" (greyscale), its luminance is used as an index into a 256-pixel `TintGradient`.
     - **Lighting**: Apply a simple N·L diffuse + ambient light model.
     - **Alpha Blending**: Simple "alpha test" (skip if alpha is 0).

#### GPU Backend (Optional)

When compiled with the `gpu` feature (`cargo build --features gpu`), the renderer can use wgpu for hardware-accelerated rendering:

- **VP9 Shader Pipeline**: Custom vertex and fragment shaders
- **Automatic Fallback**: Falls back to CPU if GPU is unavailable
- **Backend Selection**: Use `--backend gpu`, `--backend cpu`, or `--backend auto`

---

## The Tinting System

One of the most complex parts of the renderer is the tinting system. Hytale textures are often greyscale specifically where they should be colorized.

### How Tinting Works

1. **Greyscale Detection**: The renderer checks if a pixel's R ≈ G ≈ B. If the deviation is above a small threshold, it's considered a "fixed-color" decorative element and is NOT tinted.

2. **Luminance Mapping**: For greyscale pixels, the average luminance is calculated.

3. **Gradient Lookup**: This luminance (0-255) serves as the X-coordinate lookup into the `TintGradient` (a 1D image, typically 256x1 pixels).

4. **Special Handling**: The system supports "inverted" lookups (common for fabric materials) and brightness adjustments.

### Tint Categories

Different parts of the character use different tint gradients:

| Category | Example Gradients | Used For |
|----------|-------------------|----------|
| Skin | `Skin_Light`, `Skin_Dark` | Body, face, hands |
| Hair | `Hair_Brown`, `Hair_Blonde` | Hair, eyebrows, facial hair |
| Eyes | `Eyes_Blue`, `Eyes_Green` | Eye color |
| Fabric | `Colored_Cotton`, `Faded_Leather` | Clothing |

---

## Camera System

The renderer supports multiple camera types and presets.

### Camera Types

- **Orthographic Camera** (`Camera`): Fixed-size projection, no perspective distortion
- **Perspective Camera** (`PerspectiveCamera`): FOV-based projection with depth perception

### Built-in Presets

| Preset | Type | Best For |
|--------|------|----------|
| `legacy` | Orthographic | Original style renders |
| `full-body-front` | Orthographic | Full character front view |
| `front-right` | Orthographic | Angled full body |
| `back-right` | Orthographic | Back view |
| `front-left` | Orthographic | Angled full body (mirrored) |
| `back-left` | Orthographic | Back view (mirrored) |
| `headshot` | Perspective | Close-up portraits |
| `isometric-head` | Perspective | Isometric head view |
| `player-bust` | Perspective | Upper body shots |

---

## Animation System

The animation system handles playback of `.blockyanim` files.

### Keyframe Interpolation

- **Linear interpolation** for position and scale
- **Spherical linear interpolation (slerp)** for rotations (quaternions)
- **Frame skipping** for target FPS conversion (source is 60fps)

### Animation Pipelines

| Pipeline | Output | Encoding |
|----------|--------|----------|
| `body` | Single PNG | Direct image write |
| `gif` | Animated GIF | FFmpeg with palette generation |
| `webm` | WebM video | FFmpeg with VP9 codec |

### Multi-threaded Frame Rendering

For GIF and WebM output, frames are rendered in parallel:

1. Worker threads claim frame indices atomically
2. Each worker maintains its own `BodyRenderer` instance
3. Frames are collected and ordered after rendering
4. FFmpeg encodes the final output

---

## PlayerDB Integration

The renderer can fetch player skins directly from the PlayerDB API.

### API Flow

```
User provides username/UUID
         │
         ▼
GET https://playerdb.co/api/player/hytale/{id}
         │
         ▼
Parse JSON response → SkinConfig
         │
         ▼
Apply to BodyRenderer
```

### Supported Fields

All standard Hytale cosmetic categories are supported:
- Body characteristic, face, eyes, eyebrows, mouth, ears
- Haircut, facial hair
- Clothing (underwear, undertop, overtop, pants, overpants, shoes)
- Accessories (head, face, ear)
- Special (gloves, cape, skin features)

---

## Output Formats

### PNG Export

- Direct image write using the `image` crate
- Supports arbitrary dimensions
- Alpha channel preserved

### GIF Export

Requires FFmpeg on PATH. Uses a two-pass encoding:

1. **Palette Generation**: Analyzes all frames to create optimal 256-color palette
2. **GIF Encoding**: Applies palette with Bayer dithering for quality

### WebM Export

Requires FFmpeg on PATH. Uses VP9 codec:

- **Codec**: libvpx-vp9
- **Pixel Format**: yuva420p (supports alpha)
- **Quality**: CRF 32 (configurable)
- **Row Multi-threading**: Enabled for performance

---

## Performance Optimizations

### Supersampling

Renders at a higher resolution and downsamples for anti-aliasing:

```bash
# 2x supersampling: renders 2048x2048, outputs 1024x1024
cargo run -- --size 1024 --supersample 2
```

### Worker Threading

Configurable thread pools for rendering and encoding:

```bash
# 8 render workers, 4 encoder threads
cargo run -- --pipeline gif --workers 8 --encode-workers 4
```

### Batch Processing

Process multiple animations efficiently:

```bash
cargo run -- --pipeline gif \
  --animations-dir "path/to/animations" \
  --recursive \
  --output "output/{anim_name}.gif"
```

---

## Special Features

### Hair Culling

When a character wears a hat or helmet, the renderer must avoid "clipping" where hair pokes through the model.

- **Spatial Culling**: The system can hide specific hair nodes or apply spatial clipping bounds based on the head accessory's `HalfCovering` or `FullyCovering` status.
- **Fallback System**: `HaircutFallbacks.json` defines which hair nodes to hide for each accessory type.

### Software Post-Processing

- **Gaussian Blur**: For background effects or UI elements
- **Downsampling**: High-quality resize for supersampling

---

## Building and Testing

### Build Commands

```bash
# Standard build
cargo build --release

# With GPU support
cargo build --release --features gpu
```

### Test Suites

```bash
# Run all tests
cargo test

# Individual test suites
cargo test --test integration      # Full pipeline tests
cargo test --test geometry_tests   # Geometry unit tests
cargo test --test lighting_tests   # Lighting unit tests
cargo test --test renderer_tests   # Renderer unit tests
```

### Dependencies

| Crate | Purpose |
|-------|---------|
| `serde` / `serde_json` | JSON parsing |
| `image` | Image I/O and manipulation |
| `glam` | Linear algebra (Vec3, Mat4, Quat) |
| `clap` | CLI argument parsing |
| `reqwest` | HTTP client (PlayerDB API) |
| `zip` | Asset archive handling |
| `wgpu` (optional) | GPU rendering backend |
| `bytemuck` (optional) | Safe transmutation for GPU buffers |
| `pollster` (optional) | Async runtime for wgpu |

### External Dependencies

- **FFmpeg**: Required for GIF and WebM encoding (must be on PATH)
