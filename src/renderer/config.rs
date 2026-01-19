//! Configuration for rendering and tinting
//!
//! Provides configuration structures for controlling tinting and rendering behavior.

use crate::texture::TintGradient;

/// Configuration for body part tinting
///
/// Maps body part types to their tint gradients.
///
/// # Tinting Strategy
///
/// - **Skin**: Applied to body, head, hands, feet, and other parts by default
/// - **Eyes**: Optional tint for eye iris/pupil areas
/// - **Hair**: Optional tint for hair and eyebrows
/// - **Underwear**: Optional tint for pelvis underwear area (brightness automatically applied)
///
/// # Node Name Mapping
///
/// - "Pelvis" → underwear tint
/// - "Eyes" (except eyelid/eyebrow) → eyes tint
/// - "Hair" or "Eyebrow" → hair tint
/// - Background/sclera nodes → no tint (stay white/greyscale)
/// - Everything else → skin tint
///
/// Thigh tops blend with underwear for a seamless transition.
#[derive(Debug, Clone)]
pub struct TintConfig {
    /// Tint for skin (body, head, hands, feet)
    pub skin: TintGradient,
    /// Tint for eyes (optional)
    pub eyes: Option<TintGradient>,
    /// Tint for hair and eyebrows (optional)
    pub hair: Option<TintGradient>,
    /// Tint for underwear (pelvis area) - brightness is automatically applied
    pub underwear: Option<TintGradient>,
}

impl Default for TintConfig {
    fn default() -> Self {
        TintConfig {
            skin: TintGradient::identity(),
            eyes: None,
            hair: None,
            underwear: None,
        }
    }
}

impl TintConfig {
    /// Create a tint config with just skin tint
    pub fn with_skin(skin: TintGradient) -> Self {
        TintConfig {
            skin,
            eyes: None,
            hair: None,
            underwear: None,
        }
    }

    /// Set underwear tint with automatic brightness adjustment applied
    ///
    /// Brightness is automatically applied to underwear tints as fabric materials
    /// (Colored_Cotton) need brightening for correct appearance. The precision
    /// improvements ensure clean, defined lines.
    pub fn with_underwear(mut self, underwear: TintGradient) -> Self {
        // Use brightness adjustment (2.5) for color matching
        // Precision improvements in gradient lookup ensure clean, defined lines
        self.underwear = Some(underwear.with_brightness(2.5));
        self
    }

    /// Get the appropriate tint gradient for a body part based on its node name
    /// Returns None for parts that should not be tinted (e.g., eye backgrounds/sclera)
    pub fn get_tint_for_node(&self, node_name: &str) -> Option<&TintGradient> {
        // Pelvis uses underwear tint (underwear is baked into the pelvis texture)
        if node_name == "Pelvis" {
            if let Some(ref underwear) = self.underwear {
                return Some(underwear);
            }
        }

        // Eye backgrounds/sclera should NOT be tinted - they stay white/greyscale
        let lower_name = node_name.to_lowercase();
        if lower_name.contains("background") || lower_name.contains("sclera") {
            return None;
        }

        // Check for eye-related nodes (iris/pupil area)
        if node_name.contains("Eye")
            && !node_name.contains("Eyelid")
            && !node_name.contains("Eyebrow")
        {
            if let Some(ref eyes) = self.eyes {
                return Some(eyes);
            }
        }

        // Check for hair-related nodes (eyebrows use hair color)
        if node_name.contains("Hair") || node_name.contains("Eyebrow") {
            if let Some(ref hair) = self.hair {
                return Some(hair);
            }
        }

        // Default to skin tint for everything else (body, head, hands, etc.)
        Some(&self.skin)
    }
}

/// Render configuration options
#[derive(Debug, Clone, Copy)]
pub struct RenderConfig {
    /// Use bilinear filtering for smoother, softer appearance (matches in-game rendering)
    pub bilinear_filtering: bool,
    /// Apply post-processing blur for anti-aliasing (0.0 = none, 1.0 = full)
    pub blur_amount: f32,
}

impl Default for RenderConfig {
    fn default() -> Self {
        RenderConfig {
            bilinear_filtering: false, // Use nearest-neighbor for pixel-perfect rendering
            blur_amount: 0.0,          // No blur by default
        }
    }
}
