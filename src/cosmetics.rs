use crate::error::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CosmeticDefinition {
    pub hair_type: Option<String>,
    pub requires_generic_haircut: Option<bool>,
    pub id: String,
    pub name: Option<String>,
    pub model: Option<String>,
    pub greyscale_texture: Option<String>,
    pub gradient_set: Option<String>,
    pub variants: Option<HashMap<String, CosmeticVariant>>,
    /// Direct textures map for cosmetics like EyePatch
    /// Key is the color name (e.g., "Black"), value contains texture path
    pub textures: Option<HashMap<String, TextureVariant>>,
}

/// Texture variant with direct texture and base color
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TextureVariant {
    pub texture: String,
    pub base_color: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CosmeticVariant {
    pub model: String,
    pub greyscale_texture: String,
}

pub struct CosmeticRegistry {
    pub haircuts: HashMap<String, CosmeticDefinition>,
    pub face_features: HashMap<String, CosmeticDefinition>, // eyes, eyebrows, etc.
}

impl CosmeticRegistry {
    pub fn load_from_assets(assets_path: &Path) -> Result<Self> {
        let mut haircuts = HashMap::new();
        let mut face_features = HashMap::new();

        let haircut_path = assets_path.join("Cosmetics/CharacterCreator/Haircuts.json");
        if let Ok(file) = File::open(&haircut_path) {
            let reader = BufReader::new(file);
            let list: Vec<CosmeticDefinition> =
                serde_json::from_reader(reader).map_err(|e| crate::Error::Parse(e.to_string()))?;
            for item in list {
                haircuts.insert(item.id.clone(), item);
            }
        }

        let face_files = [
            "Cosmetics/CharacterCreator/Faces.json",
            "Cosmetics/CharacterCreator/Eyes.json",
            "Cosmetics/CharacterCreator/Eyebrows.json",
            "Cosmetics/CharacterCreator/Mouths.json",
            "Cosmetics/CharacterCreator/Ears.json",
        ];

        for path_str in face_files {
            let path = assets_path.join(path_str);
            if let Ok(file) = File::open(&path) {
                let reader = BufReader::new(file);
                if let Ok(list) = serde_json::from_reader::<_, Vec<CosmeticDefinition>>(reader) {
                    for item in list {
                        face_features.insert(item.id.clone(), item);
                    }
                }
            }
        }

        Ok(Self {
            haircuts,
            face_features,
        })
    }

    pub fn get_haircut(&self, id: &str) -> Option<&CosmeticDefinition> {
        self.haircuts.get(id)
    }

    pub fn get_face_feature(&self, id: &str) -> Option<&CosmeticDefinition> {
        self.face_features.get(id)
    }
}
