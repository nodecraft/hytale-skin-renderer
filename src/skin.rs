//! Skin configuration parsing and tint gradient resolution
//!
//! Parses skin.json files and resolves tint gradient paths for different body parts.

use crate::error::{Error, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Root skin configuration from skin.json
#[derive(Debug, Clone, Deserialize)]
pub struct SkinConfig {
    pub skin: SkinData,
}

/// Skin customization data
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinData {
    /// Body/skin tone: "Default.10" -> Skin_Tones/10.png
    pub body_characteristic: String,
    /// Underwear style and color
    pub underwear: Option<String>,
    /// Face texture variant
    pub face: Option<String>,
    /// Ear style
    pub ears: Option<String>,
    /// Mouth style
    pub mouth: Option<String>,
    /// Haircut style and color: "WavyShort.BrownDark" -> Hair/Brown_Dark.png
    pub haircut: Option<String>,
    /// Facial hair style
    pub facial_hair: Option<String>,
    /// Eyebrow style and color: "Medium.BrownDark" -> Hair/Brown_Dark.png
    pub eyebrows: Option<String>,
    /// Eye style and color: "Plain_Eyes.Turquoise" -> Eyes/Turquoise.png
    pub eyes: Option<String>,
    /// Pants style and color
    pub pants: Option<String>,
    /// Overpants style
    pub overpants: Option<String>,
    /// Undertop style
    pub undertop: Option<String>,
    /// Overtop style
    pub overtop: Option<String>,
    /// Shoes style
    pub shoes: Option<String>,
    /// Head accessory
    pub head_accessory: Option<String>,
    /// Face accessory
    pub face_accessory: Option<String>,
    /// Ear accessory
    pub ear_accessory: Option<String>,
    /// Skin feature (tattoos, markings, etc.)
    pub skin_feature: Option<String>,
    /// Gloves style
    pub gloves: Option<String>,
    /// Cape style
    pub cape: Option<String>,
}

impl SkinConfig {
    /// Parse skin configuration from a JSON file
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path).map_err(Error::Io)?;
        Self::from_str(&content)
    }

    /// Parse skin configuration from a JSON string
    pub fn from_str(json: &str) -> Result<Self> {
        serde_json::from_str(json).map_err(|e| Error::Parse(e.to_string()))
    }
}

/// Resolved tint gradients for rendering
#[derive(Debug, Clone)]
pub struct ResolvedTints {
    /// Base path for tint gradients (e.g., "assets/Common/TintGradients")
    pub base_path: PathBuf,
    /// Skin tone gradient path
    pub skin_tone: PathBuf,
    /// Eye color gradient path
    pub eye_color: Option<PathBuf>,
    /// Hair color gradient path (used for hair and eyebrows)
    pub hair_color: Option<PathBuf>,
    /// Underwear color gradient path (for pelvis area)
    pub underwear_color: Option<PathBuf>,
}

impl ResolvedTints {
    /// Resolve tint gradient paths from skin configuration
    pub fn from_skin_config(config: &SkinConfig, base_path: &Path) -> Self {
        let skin_data = &config.skin;

        // Parse bodyCharacteristic: "Default.10" -> "10"
        let skin_tone_num = skin_data
            .body_characteristic
            .split('.')
            .last()
            .unwrap_or("10");
        let skin_tone = base_path
            .join("Skin_Tones")
            .join(format!("{}.png", skin_tone_num));

        // Parse eyes: "Plain_Eyes.Turquoise" -> "Turquoise"
        let eye_color = skin_data.eyes.as_ref().map(|eyes| {
            let color = eyes.split('.').last().unwrap_or("Turquoise");
            base_path.join("Eyes").join(format!("{}.png", color))
        });

        // Parse haircut: "WavyShort.BrownDark" -> "Brown_Dark" (with underscore)
        let hair_color = skin_data.haircut.as_ref().map(|haircut| {
            let color = haircut.split('.').last().unwrap_or("Brown");
            // Convert camelCase to snake_case for file lookup
            let color_file = camel_to_snake_case(color);
            base_path.join("Hair").join(format!("{}.png", color_file))
        });

        // Parse underwear: "Bra.Blue" -> "Blue"
        // Underwear uses Colored_Cotton gradient set
        let underwear_color = skin_data.underwear.as_ref().map(|underwear| {
            let color = underwear.split('.').last().unwrap_or("Blue");
            base_path
                .join("Colored_Cotton")
                .join(format!("{}.png", color))
        });

        ResolvedTints {
            base_path: base_path.to_path_buf(),
            skin_tone,
            eye_color,
            hair_color,
            underwear_color,
        }
    }
}

/// Convert camelCase color names to file format (e.g., "BrownDark" -> "Brown_Dark")
fn camel_to_snake_case(s: &str) -> String {
    let mut result = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            result.push('_');
        }
        result.push(c);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_skin_json() {
        let json = r#"{
            "skin": {
                "bodyCharacteristic": "Default.10",
                "underwear": "Bra.Blue",
                "face": "Face_Neutral_Freckles",
                "ears": "Default",
                "mouth": "Mouth_Thin",
                "haircut": "WavyShort.BrownDark",
                "facialHair": null,
                "eyebrows": "Medium.BrownDark",
                "eyes": "Plain_Eyes.Turquoise",
                "pants": "Pants_Wasteland_Marauder.Orange",
                "overpants": "LongSocks_Torn.Torn",
                "undertop": "Voidbearer_CursedArm.Purple",
                "overtop": "Merchant_Tunic.Turquoise",
                "shoes": "Sneakers_Wasteland_Marauder.Brown",
                "headAccessory": "Battleworn_Helm.Green",
                "faceAccessory": null,
                "earAccessory": null,
                "skinFeature": null,
                "gloves": null,
                "cape": "Cape_Wasteland_Marauder.Red.NoNeck"
            }
        }"#;

        let config = SkinConfig::from_str(json).unwrap();
        assert_eq!(config.skin.body_characteristic, "Default.10");
        assert_eq!(config.skin.eyes, Some("Plain_Eyes.Turquoise".to_string()));
        assert_eq!(config.skin.haircut, Some("WavyShort.BrownDark".to_string()));
    }

    #[test]
    fn test_resolve_tints() {
        let json = r#"{
            "skin": {
                "bodyCharacteristic": "Default.10",
                "underwear": "Bra.Blue",
                "eyes": "Plain_Eyes.Turquoise",
                "haircut": "WavyShort.BrownDark"
            }
        }"#;

        let config = SkinConfig::from_str(json).unwrap();
        let tints = ResolvedTints::from_skin_config(&config, Path::new("assets/TintGradients"));

        assert!(tints.skin_tone.ends_with("Skin_Tones/10.png"));
        assert!(tints
            .eye_color
            .as_ref()
            .unwrap()
            .ends_with("Eyes/Turquoise.png"));
        assert!(tints
            .hair_color
            .as_ref()
            .unwrap()
            .ends_with("Hair/Brown_Dark.png"));
        assert!(tints
            .underwear_color
            .as_ref()
            .unwrap()
            .ends_with("Colored_Cotton/Blue.png"));
    }

    #[test]
    fn test_camel_to_snake_case() {
        assert_eq!(camel_to_snake_case("BrownDark"), "Brown_Dark");
        assert_eq!(camel_to_snake_case("Brown"), "Brown");
        assert_eq!(camel_to_snake_case("LightBrown"), "Light_Brown");
        assert_eq!(camel_to_snake_case("ABC"), "A_B_C");
    }
}
