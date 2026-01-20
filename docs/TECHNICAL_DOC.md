# Hytale Skin Renderer Technical Documentation

This document provides a detailed overview of the technical architecture and rendering pipeline of the Hytale Skin Renderer.

## Architecture Overview

The project is built in Rust and follows a modular architecture designed for performance and clarity. It is a software-based renderer, meaning all rasterization, depth testing, and shading are performed on the CPU using the `image` crate for pixel manipulation and `glam` for linear algebra.

### Key Components

- **`models`**: Handles parsing of Hytale `.blockymodel` and `.blockyanim` files (JSON format).
- **`scene`**: Manages the Scene Graph, including node hierarchies, transforms, and bone-based animations.
- **`skin`**: Resolves skin configurations, mapping skin tones and cosmetic selections to specific textures and tint gradients.
- **`cosmetics`**: Manages the registry of available cosmetics and their metadata.
- **`cosmetic_attachment`**: Implements the logic for "skinning" the character, attaching models to bone nodes, and handling hair culling.
- **`render_pipeline`**: The high-level orchestrator (`BodyRenderer`) that ties everything together.
- **`renderer`**: The core rendering engine, including clipping, projection, and rasterization.

---

## Asset Loading & Parsing

Hytale assets are primarily JSON-based:
- **BlockyModel**: Defines geometry (cubes/planes), UV mapping, and the node hierarchy.
- **BlockyAnim**: Contains keyframe data for bone rotations, translations, and scales.
- **Skin JSON**: A high-level descriptor that specifies which cosmetics are active and what colors are used.

Parsing is performed using `serde_json` into strongly-typed Rust structures in `src/models.rs`.

---

## The Rendering Pipeline

The rendering process follows a standard graphics pipeline, adapted for a software implementation.

### 1. Scene Setup & Skinning
The `BodyRenderer` initializes the `SceneGraph` by applying the base animation pose. It then:
1.  **Iterates through the skeleton**: Collects the base body parts (Pelvis, Chest, Head, etc.).
2.  **Attaches Cosmetics**: For each selected cosmetic (e.g., Hair, Cape), the renderer loads the corresponding `.blockymodel`, maps its nodes to the player's skeleton, and collects the geometry.
3.  **Applies Tints**: Each face is associated with a specific `TintGradient` based on the character's configuration.

### 2. Geometry Processing
Each "Face" (a quad or plane) undergoes several transformations:
- **Model-to-World Transform**: Applied based on the node hierarchy and animation.
- **World-to-Clip Projection**: The `Camera` generates a View-Projection matrix. 
- **Frustum Clipping**: Faces are clipped against the view frustum in clip space. If a face is partially outside the view, new vertices are generated to keep it within bounds.

### 3. Visibility & Culling
- **Backface Culling**: Calculated using the signed area of the projected triangle in screen space. If the winding order is clockwise (relative to the camera), the face is culled (unless it's marked as `double_sided`).
- **Depth Buffering (Z-Buffer)**: A per-pixel depth buffer (initialized to `f32::MAX`) ensures correct visibility of overlapping surfaces.

### 4. Rasterization Engine
The core rasterizer (`src/renderer/rasterizer.rs`) processes triangles using **Barycentric Coordinates**:
1.  **Bounding Box**: For each triangle, a screen-space bounding box is calculated.
2.  **Perv-pixel Sampling**: For every pixel in the bounding box:
    - Compute barycentric weights $(u, v, w)$.
    - If the pixel is inside the triangle ($u, v, w \ge 0$):
        - **Interpolate Depth**: Calculate the $Z$ value and compare it against the `depth_buffer`.
        - **Interpolate UVs**: Fetch texture coordinates.
        - **Sample Texture**: Support for Point sampling and Bilinear filtering.
        - **Apply Tinting**: If the sampled pixel is "tintable" (greyscale), its luminance is used as an index into a 256-pixel `TintGradient`.
        - **Lighting**: Apply a simple N·L diffuse + ambient light model.
        - **Alpha Blending**: Simple "alpha test" (skip if alpha is 0).

---

## The Tinting System

One of the most complex parts of the renderer is the tinting system. Hytale textures are often greyscale specifically where they should be colorized.

1.  **Greyscale Detection**: The renderer checks if a pixel's $R \approx G \approx B$. If the deviation is above a small threshold, it's considered a "fixed-color" decorative element and is NOT tinted.
2.  **Luminance Mapping**: For greyscale pixels, the average luminance is calculated.
3.  **Gradient Lookup**: This luminance (0-255) serves as the X-coordinate lookup into the `TintGradient` (a 1D image).
4.  **Special Handling**: The system supports "inverted" lookups (common for fabric materials) and brightness adjustments.

---

## Special Features

### Hair Culling
When a character wears a hat or helmet, the renderer must avoid "clipping" where hair pokes through the model. 
- **Spatial Culling**: The system can hide specific hair nodes or apply spatial clipping bounds based on the head accessory's `HalfCovering` or `FullyCovering` status.

### Software Post-Processing
Currently supports Gaussian Blur for background effects or UI elements.
