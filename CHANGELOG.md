# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Initial public release

## [0.1.0] - 2025-01-23

### Added
- Core blockymodel and blockyanim parsing
- Software-based CPU renderer with depth buffering and texture sampling
- Optional GPU rendering backend (via `gpu` feature flag)
- Multiple output formats: PNG, GIF, WebM
- PlayerDB integration for fetching player skins by username/UUID
- Cosmetic registry system supporting all Hytale character customization options
- Tint gradient system for skin tones and colored cosmetics
- Hair culling system for proper hat/helmet rendering
- Multi-threaded frame rendering for animations
- Multiple camera presets (headshot, full-body, isometric, bust, directional views)
- Animation playback with keyframe interpolation
- Supersampling support for anti-aliasing
- Batch processing for multiple animations
- Three rendering pipelines:
  - `body` - Static PNG renders with multiple camera views
  - `gif` - Animated GIF output with FFmpeg encoding
  - `webm` - WebM video output with VP9 codec
- Configurable worker threads for parallel rendering
- CLI tool with comprehensive options
- Library API for programmatic use
- Comprehensive documentation (README, TECHNICAL_DOC, ADDING_COSMETICS)
- Full test suite (integration, geometry, lighting, renderer tests)
- GitHub Actions CI/CD workflows (build, test, release)
- Cross-platform builds (Linux, Windows, macOS - x86_64 and ARM64)

### Dependencies
- serde 1.0 - JSON serialization/deserialization
- image 0.25 - Image loading and PNG/GIF encoding
- glam 0.28 - Fast linear algebra
- clap 4.4 - CLI argument parsing
- reqwest 0.12 - HTTP client for PlayerDB API
- zip 0.6 - Asset archive handling
- wgpu 0.19 (optional) - GPU rendering backend
- FFmpeg (external) - GIF and WebM video encoding

[Unreleased]: https://github.com/nodecraft/hytale-skin-renderer/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/nodecraft/hytale-skin-renderer/releases/tag/v0.1.0
