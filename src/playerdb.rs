use crate::error::{Error, Result};
use crate::skin::{SkinConfig, SkinData};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct PlayerDbResponse {
    success: bool,
    message: Option<String>,
    data: Option<PlayerDbData>,
}

#[derive(Debug, Deserialize)]
struct PlayerDbData {
    player: PlayerDbPlayer,
}

#[derive(Debug, Deserialize)]
struct PlayerDbPlayer {
    skin: Option<PlayerDbSkin>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayerDbSkin {
    body_characteristic: Option<String>,
    underwear: Option<String>,
    face: Option<String>,
    ears: Option<String>,
    mouth: Option<String>,
    haircut: Option<String>,
    facial_hair: Option<String>,
    eyebrows: Option<String>,
    eyes: Option<String>,
    pants: Option<String>,
    overpants: Option<String>,
    undertop: Option<String>,
    overtop: Option<String>,
    shoes: Option<String>,
    head_accessory: Option<String>,
    face_accessory: Option<String>,
    ear_accessory: Option<String>,
    skin_feature: Option<String>,
    gloves: Option<String>,
    cape: Option<String>,
}

pub fn fetch_skin_config(player_id: &str) -> Result<SkinConfig> {
    let url = format!("https://playerdb.co/api/player/hytale/{}", player_id);
    let user_agent = format!("HytaleSkinRenderer/{}", env!("CARGO_PKG_VERSION"));
    let client = reqwest::blocking::Client::builder()
        .user_agent(user_agent)
        .build()
        .map_err(|e| Error::Parse(format!("Failed to build HTTP client: {}", e)))?;
    let response = client
        .get(&url)
        .send()
        .map_err(|e| Error::Parse(format!("Failed to request PlayerDB: {}", e)))?;

    if !response.status().is_success() {
        return Err(Error::Parse(format!(
            "PlayerDB request failed with status {}",
            response.status()
        )));
    }

    let payload: PlayerDbResponse = response
        .json()
        .map_err(|e| Error::Parse(format!("Failed to parse PlayerDB response: {}", e)))?;

    if !payload.success {
        return Err(Error::Parse(
            payload
                .message
                .unwrap_or_else(|| "PlayerDB request failed".to_string()),
        ));
    }

    let skin = payload
        .data
        .and_then(|data| data.player.skin)
        .ok_or_else(|| Error::Parse("PlayerDB response missing skin data".to_string()))?;

    let body_characteristic = skin
        .body_characteristic
        .ok_or_else(|| Error::Parse("PlayerDB response missing bodyCharacteristic".to_string()))?;

    Ok(SkinConfig {
        skin: SkinData {
            body_characteristic,
            underwear: skin.underwear,
            face: skin.face,
            ears: skin.ears,
            mouth: skin.mouth,
            haircut: skin.haircut,
            facial_hair: skin.facial_hair,
            eyebrows: skin.eyebrows,
            eyes: skin.eyes,
            pants: skin.pants,
            overpants: skin.overpants,
            undertop: skin.undertop,
            overtop: skin.overtop,
            shoes: skin.shoes,
            head_accessory: skin.head_accessory,
            face_accessory: skin.face_accessory,
            ear_accessory: skin.ear_accessory,
            skin_feature: skin.skin_feature,
            gloves: skin.gloves,
            cape: skin.cape,
        },
    })
}
