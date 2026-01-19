use crate::skin::ResolvedTints;
use crate::texture::TintGradient;
use std::path::PathBuf;
#[derive(Debug, Clone)]
pub struct TintConfig {
    /// Tint for skin (body, head, hands, feet)
    pub skin: TintGradient,
    /// Tint for eyes (optional)
    pub eyes: Option<TintGradient>,
    /// Tint for hair and eyebrows (optional)
    pub hair: Option<TintGradient>,
    /// Tint for underwear (used for thigh blending) - brightness is automatically applied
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

    /// Get the appropriate tint gradient for a body part based on its node name
    /// Returns None for parts that should not be tinted (e.g., eye backgrounds/sclera)
    pub fn get_tint_for_node(&self, node_name: &str) -> Option<&TintGradient> {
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

        // Anything ending in -Suit is underwear related
        if node_name.ends_with("-Suit") {
            if let Some(ref underwear) = self.underwear {
                return Some(underwear);
            }
        }

        // Default to skin tint for everything else (body, head, hands, etc.)
        Some(&self.skin)
    }

    /// Apply optional tints from ResolvedTints to this config
    /// This programmatically loads and assigns tints for eyes, hair, underwear, etc.
    pub fn apply_resolved_tints(&mut self, resolved: &ResolvedTints) {
        // Helper function to load an optional tint from a path
        fn apply_optional_tint(path: &Option<PathBuf>, target: &mut Option<TintGradient>) {
            if let Some(ref path) = path {
                *target = TintGradient::from_file(path).ok();
            }
        }

        apply_optional_tint(&resolved.eye_color, &mut self.eyes);
        apply_optional_tint(&resolved.hair_color, &mut self.hair);
        apply_optional_tint(&resolved.underwear_color, &mut self.underwear);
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
