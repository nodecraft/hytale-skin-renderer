# Adding New Cosmetics

This guide explains how to add new cosmetic items to the Hytale Skin Renderer.

## Part 1: Adding Content (Artists/Modders)

If the cosmetic category (e.g., Hats, Glasses) is already supported by the code, follow these steps to add a new item.

### Step 1: Add Assets

1.  Place the **model file** in `assets/Common/Cosmetics/<Category>/<ItemName>.blockymodel`.
    *   *Example:* `assets/Common/Cosmetics/Face_Accessories/MyNewGlasses.blockymodel`
2.  Place the **texture file** in `assets/Common/Cosmetics/<Category>/<ItemName>.png`.
    *   *Example:* `assets/Common/Cosmetics/Face_Accessories/MyNewGlasses.png`

> [!NOTE]
> The directory structure inside `assets/Common` mimics the official Hytale asset structure. Try to keep it organized.

### Step 2: Register the Cosmetic

You need to add a definition entry to the appropriate JSON file in `assets/Cosmetics/CharacterCreator/`.

1.  Identify the correct JSON file based on the item type (e.g., `FaceAccessory.json`, `Faces.json`, `Haircuts.json`).
2.  Open the JSON file and add a new entry to the array.

**Basic Entry Format**
```json
{
  "Id": "MyNewGlasses",
  "Name": "My New Glasses",
  "Model": "Cosmetics/Face_Accessories/MyNewGlasses.blockymodel",
  "GreyscaleTexture": "Cosmetics/Face_Accessories/MyNewGlasses.png",
  "GradientSet": "Colored_Cotton"
}
```

*   **Id**: Unique identifier for the item. This is what you put in `skin.json`.
*   **Model/GreyscaleTexture**: Paths relative to `assets/Common`.
*   **GradientSet**: (Optional) The name of the tint gradient set to use (e.g., "Skin", "Hair", "Colored_Cotton", "Faded_Leather"). If omitted, the default used in code for that category (if any) will be used.
*   **Textures**: (Optional) For non-tintable variants, you can specify direct texture paths mapped by color name.

**Example with Direct Textures (e.g., EyePatch):**
```json
{
  "Id": "EyePatch",
  "Name": "avatarCustomization.faceaccessory.EyePatch.name",
  "Model": "Cosmetics/Face_Accessories/EyePatch.blockymodel",
  "Textures": {
    "Black": {
      "Texture": "Cosmetics/Face_Accessories/EyePatch_Texture.png",
      "BaseColor": ["#000000"]
    }
  }
}
```

### Step 3: Test It

1.  Open `skin.json` in the root directory.
2.  Update the relevant field with your new ID (e.g., `"face_accessory": "MyNewGlasses.Red"`).
3.  Run the renderer:
    ```bash
    # Render a still image to verify the cosmetic
    cargo run -- --pipeline body --output test_cosmetic.png

    # Or render with a specific camera angle
    cargo run -- --pipeline body --camera headshot --output test_headshot.png
    ```

---

## Part 2: Adding Code Support (Developers)

If you want to add a completely NEW category of cosmetics (e.g., Capes, Gloves, Overpants) that the renderer doesn't currently support, follow these steps.

### Step 1: Create the Registry File

1.  Create a new JSON registry file in `assets/Cosmetics/CharacterCreator/`.
    *   *Example:* `assets/Cosmetics/CharacterCreator/Capes.json`
2.  Add at least one sample entry (or an empty array `[]`) to valid JSON.

### Step 2: Update Data Structures

**1. Update `src/cosmetics.rs`**

Add a field for your new category to the `CosmeticRegistry` struct.

```rust
pub struct CosmeticRegistry {
    // ... existing fields
    pub face_accessories: HashMap<String, CosmeticDefinition>,
    pub capes: HashMap<String, CosmeticDefinition>,
    pub gloves: HashMap<String, CosmeticDefinition>, // <--- Add this
}
```

**2. Update `src/cosmetics.rs` (Loader)**

Update `CosmeticRegistry::load_from_assets` (or `load_from_provider` for asset provider support) to load your new JSON file.

```rust
Ok(Self {
    // ... existing fields
    face_accessories: load_file("Cosmetics/CharacterCreator/FaceAccessory.json"),
    capes: load_file("Cosmetics/CharacterCreator/Capes.json"),
    gloves: load_file("Cosmetics/CharacterCreator/Gloves.json"), // <--- Add this
})
```

**3. Update `src/skin.rs`**

If `skin.json` doesn't already have a field for this category, update `SkinData` struct in `src/skin.rs`.

```rust
pub struct SkinData {
    // ... existing fields
    pub gloves: Option<String>, // <--- Ensure this exists
}
```

**4. Update `src/skin.rs` (ResolvedTints)**

Add a field for the color gradient path in the `ResolvedTints` struct.

```rust
pub struct ResolvedTints {
    // ... existing fields
    pub cape_color: Option<PathBuf>,
    pub gloves_color: Option<PathBuf>, // <--- Add this
}
```

**5. Update `src/skin.rs` (Resolve Gradient Set)**

In `ResolvedTints::from_skin_config`, add logic to resolve the gradient set for your new category.

```rust
// Gloves: "FlowerBracer.Gold_Red"
let gloves_color = resolve_gradient_set(skin_data.gloves.as_ref(), &registry.gloves, None);

ResolvedTints {
    // ... existing fields
    cape_color,
    gloves_color, // <--- Add this
}
```

**6. Update `src/renderer/config.rs`**

Add a field for the tint gradient in the `TintConfig` struct.

```rust
pub struct TintConfig {
    // ... existing fields
    pub cape: Option<TintGradient>,
    pub gloves: Option<TintGradient>, // <--- Add this
}
```

**7. Update `src/renderer/config.rs` (Default and Methods)**

Update the `Default` implementation and `with_skin` method to include your new field.

```rust
impl Default for TintConfig {
    fn default() -> Self {
        TintConfig {
            // ... existing fields
            cape: None,
            gloves: None, // <--- Add this
        }
    }
}

impl TintConfig {
    pub fn with_skin(skin: TintGradient) -> Self {
        TintConfig {
            // ... existing fields
            cape: None,
            gloves: None, // <--- Add this
        }
    }
}
```

**8. Update `src/renderer/config.rs` (Apply Tints)**

In `TintConfig::apply_tints`, add logic to apply the tint for your new category.

```rust
pub fn apply_tints(&mut self, resolved: &ResolvedTints) {
    // ... existing apply_optional_tint calls
    apply_optional_tint(&resolved.cape_color, &mut self.cape);
    apply_optional_tint(&resolved.gloves_color, &mut self.gloves); // <--- Add this
}
```

### Step 3: Update Render Logic

**Update `src/render_pipeline.rs`**

In `BodyRenderer::attach_from_skin_config`, add a block to handle the new category. Use `cosmetic_attachment::attach_cosmetic` which handles ID parsing (splitting by '.') and variant/color resolution automatically.

```rust
// Gloves
if let Some(ref id_full) = config.skin.gloves {
    cosmetic_attachment::attach_cosmetic(
        id_full, // Full ID like "FlowerBracer.Gold_Red"
        &self.registry.gloves, // Use your new registry map
        &self.scene,
        &mut self.faces,
        &mut self.shapes,
        &self.tint_config,
    );
}
```

> [!NOTE]
> The `attach_cosmetic` function automatically:
> - Parses the full ID (e.g., "FlowerBracer.Gold_Red") by splitting on '.'
> - Resolves variants and colors from the modifiers
> - Handles gradient set resolution via the `TintConfig`
> - Supports both tintable cosmetics (with GradientSet) and direct texture variants

> [!TIP]
> If your cosmetic requires special logic (like Face Accessories having direct textures), you might need to write a custom attachment function in `src/cosmetic_attachment.rs` and call that instead. However, `attach_cosmetic` should handle most common cases including variants and color selection.

### Step 4: Update PlayerDB Integration (Optional)

If your cosmetic category should be fetchable from PlayerDB, update `src/playerdb.rs`:

1. Add the field to `PlayerDbSkin` struct:
```rust
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerDbSkin {
    // ... existing fields
    pub gloves: Option<String>, // <--- Add this
}
```

2. Map it in `fetch_skin_config`:
```rust
Ok(SkinConfig {
    skin: SkinData {
        // ... existing fields
        gloves: skin.gloves, // <--- Add this
    },
})
```

### Step 5: Update skin.json (Optional)

If `skin.json` doesn't already have a field for your new category, you can add it. However, the renderer will work fine if the field is missing (it will just be `None`).

```json
{
  "skin": {
    // ... existing fields
    "gloves": "FlowerBracer.Gold_Red"
  }
}
```

### Step 6: Verify

1.  Rebuild the project: `cargo build`.
2.  Add a test item to your new JSON registry.
3.  Reference that item in `skin.json`.
4.  Run the renderer and verify it appears:
    ```bash
    # Test with body pipeline
    cargo run -- --pipeline body --output test_new_cosmetic.png

    # Test with animation
    cargo run -- --pipeline gif --output test_animation.gif

    # Test with PlayerDB skin (if integrated)
    cargo run -- --skin "PlayerUsername" --output player_render.png
    ```

---

## Cosmetic Categories Reference

The following cosmetic categories are currently supported:

| Category | JSON File | skin.json Field | Description |
|----------|-----------|-----------------|-------------|
| Body Characteristic | `BodyCharacteristics.json` | `body_characteristic` | Base body type |
| Face | `Faces.json` | `face` | Facial features |
| Eyes | `Eyes.json` | `eyes` | Eye styles |
| Eyebrows | `Eyebrows.json` | `eyebrows` | Eyebrow styles |
| Mouth | `Mouths.json` | `mouth` | Mouth styles |
| Ears | `Ears.json` | `ears` | Ear styles |
| Haircut | `Haircuts.json` | `haircut` | Hair styles |
| Facial Hair | `FacialHair.json` | `facial_hair` | Beards, mustaches |
| Head Accessory | `HeadAccessory.json` | `head_accessory` | Hats, helmets |
| Face Accessory | `FaceAccessory.json` | `face_accessory` | Glasses, masks |
| Ear Accessory | `EarAccessory.json` | `ear_accessory` | Earrings |
| Underwear | `Underwear.json` | `underwear` | Base layer |
| Undertop | `Undertops.json` | `undertop` | Under shirts |
| Overtop | `Overtops.json` | `overtop` | Over shirts, jackets |
| Pants | `Pants.json` | `pants` | Leg wear |
| Overpants | `Overpants.json` | `overpants` | Over pants, skirts |
| Shoes | `Shoes.json` | `shoes` | Footwear |
| Gloves | `Gloves.json` | `gloves` | Hand wear |
| Cape | `Capes.json` | `cape` | Back accessories |
| Skin Feature | `SkinFeatures.json` | `skin_feature` | Tattoos, markings |
