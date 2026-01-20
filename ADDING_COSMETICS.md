# Adding New Cosmetics

This guide explains how to add new cosmetic items (like hats, clothes, or accessories) to the Hytale Skin Renderer.

## Prerequisites

- You have the 3D model file (`.blockymodel`) for the cosmetic.
- You have the texture file (`.png`) for the cosmetic.
- You know which category the cosmetic belongs to (e.g., specific Hat, Face Accessory, etc.).

## Step 1: Add Assets

1.  Place the **model file** in `assets/Common/Cosmetics/<Category>/<ItemName>.blockymodel`.
    *   *Example:* `assets/Common/Cosmetics/Face_Accessories/MyNewGlasses.blockymodel`
2.  Place the **texture file** in `assets/Common/Cosmetics/<Category>/<ItemName>.png`.
    *   *Example:* `assets/Common/Cosmetics/Face_Accessories/MyNewGlasses.png`

> [!NOTE]
> The directory structure inside `assets/Common` mimics the official Hytale asset structure. Try to keep it organized.

## Step 2: Register the Cosmetic

You need to add a definition entry to the appropriate JSON file in `assets/Cosmetics/CharacterCreator/`.

1.  Identify the correct JSON file based on the item type:
    *   `Faces.json`
    *   `Eyes.json`
    *   `Eyebrows.json`
    *   `Mouths.json`
    *   `Ears.json`
    *   `Haircuts.json`
    *   `FacialHair.json`
    *   `Underwear.json`
    *   `FaceAccessory.json`

2.  Open the JSON file and add a new entry to the array.

### Basic Entry Format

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
*   **Model**: Path to the model relative to `assets/Common`.
*   **GreyscaleTexture**: Path to the texture relative to `assets/Common`.
*   **GradientSet**: (Optional) The name of the tint gradient set to use (e.g., "Skin", "Hair", "Colored_Cotton", "Faded_Leather"). If omitted, no tinting is applied.

### Advanced: Variants (e.g., Haircuts)

If your item has shape variants, use the `Variants` field.

```json
{
  "Id": "MyHair",
  "HairType": "Short",
  "Model": "Cosmetics/Haircuts/MyHair.blockymodel",
  "GreyscaleTexture": "Cosmetics/Haircuts/MyHair.png",
  "GradientSet": "Hair",
  "Variants": {
    "Variant1": {
      "Model": "Cosmetics/Haircuts/MyHair_Variant1.blockymodel",
      "GreyscaleTexture": "Cosmetics/Haircuts/MyHair_Variant1.png"
    }
  }
}
```

### Advanced: Direct Textures (e.g., Eye Patches)

If your item changes texture based on color instead of using a tint gradient, use the `Textures` field.

```json
{
  "Id": "MyEyePatch",
  "Model": "Cosmetics/Face_Accessories/EyePatch.blockymodel",
  "Textures": {
    "Black": {
      "Texture": "Cosmetics/Face_Accessories/EyePatch_Black.png"
    },
    "Brown": {
       "Texture": "Cosmetics/Face_Accessories/EyePatch_Brown.png"
    }
  }
}
```

## Step 3: Test It

1.  Open `skin.json` in the root directory.
2.  Update the relevant field with your new ID.
    *   *Example:* `"FaceAccessory": "MyNewGlasses.Red"` (if using a gradient) or just `"MyNewGlasses"`.
3.  Run the renderer:
    ```powershell
    cargo run --bin render-body
    ```
4.  Check `pelvis_legs_render.png` (or the configured output) to verify the cosmetic appears correctly.

## New Categories

If you are adding a completely NEW category (e.g., "Capes"):

1.  Create a new JSON file: `assets/Cosmetics/CharacterCreator/Capes.json`.
2.  Update `src/cosmetics.rs` to include a `capes` field in `CosmeticRegistry`.
3.  Update `load_from_assets` in `src/cosmetics.rs` to load the new file.
4.  Update `src/render_pipeline.rs` in `attach_from_skin_config` to handle the new field from `skin.json`.
