use crate::{on_ui, spawn, App};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::Mutex;

const FLAG: &str = "--video";
const PAGE: &str = include_str!("../assets/video.html");

static CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);

pub fn has(skin: &Value) -> bool {
    ["levels", "chromas"].iter().any(|k| skin[*k].as_array().into_iter().flatten().any(|x| x["streamedVideo"].is_string()))
}

fn label(item: &str) -> &'static str {
    match item.rsplit("::").next().unwrap_or_default() {
        "VFX" => tr!("Effets", "Effects"),
        "Animation" => "Animation",
        "Finisher" => tr!("Coup final", "Finisher"),
        "KillCounter" => tr!("Compteur", "Kill counter"),
        "KillBanner" => tr!("Bannière", "Banner"),
        "KillEffect" => tr!("Effet d'élimination", "Kill effect"),
        "SoundEffects" => tr!("Sons", "Sounds"),
        "InspectAndKill" => "Inspection",
        "Transformation" => "Transformation",
        "SongShuffle" => tr!("Musique", "Music"),
        "Voiceover" => tr!("Voix", "Voice"),
        "TopFrag" => tr!("Meilleur joueur", "Top player"),
        "FishAnimation" => tr!("Poisson", "Fish"),
        "AttackerDefenderSwap" => tr!("Attaque et défense", "Attack and defense"),
        "HeartbeatAndMapSensor" => tr!("Capteur", "Sensor"),
        "Randomizer" => tr!("Aléatoire", "Random"),
        _ => "",
    }
}

fn items(skin: &Value) -> Value {
    let list = |k: &str| skin[k].as_array().cloned().unwrap_or_default();
    let levels = list("levels").iter().enumerate().map(|(i, x)| json!({"name": tf!("Niveau {}", "Level {}", i + 1), "sub": label(x["levelItem"].as_str().unwrap_or_default()), "video": x["streamedVideo"]})).collect::<Vec<_>>();
    let colors = list("chromas")
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let name = x["displayName"].as_str().unwrap_or_default().split('\n').nth(1).unwrap_or_default().trim().trim_matches(['(', ')']).to_string();
            json!({"name": if i == 0 { tr!("D'origine", "Default").to_string() } else { name }, "pic": x["swatch"], "render": x["fullRender"], "video": x["streamedVideo"]})
        })
        .collect::<Vec<_>>();
    json!({"name": skin["displayName"], "levels": levels, "colors": colors})
}

fn page(skin: &Value) -> String {
    PAGE.replace("__SKIN__", &items(skin).to_string().replace('<', "\\u003c"))
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some(id) = key.strip_prefix("skin-video:") else { return false };
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return true;
    }
    a.toast(tr!("Ouverture de la vidéo", "Opening the video"));
    let id = id.to_string();
    spawn(async move {
        let r = show(&id).await;
        on_ui(move |a| {
            if r.is_err() {
                a.toast(tr!("Vidéo indisponible. Vérifie ta connexion.", "Video unavailable. Check your connection."));
            }
        });
    });
    true
}

async fn show(id: &str) -> Result<(), String> {
    let v = crate::net::json_url(&format!("https://valorant-api.com/v1/weapons/skins/{id}?language={}", crate::lang::valorant())).await?;
    let dir = crate::store::data_dir().join("video");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("page.html"), page(&v["data"])).map_err(|e| e.to_string())?;
    if std::env::var("KAIRO_OFFSCREEN").is_ok() {
        return Ok(());
    }
    let child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?).arg(FLAG).arg(&dir).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    if let Some(mut old) = CHILD.lock().unwrap().replace(child) {
        let _ = old.kill();
        let _ = old.wait();
    }
    Ok(())
}

pub fn child() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some(FLAG) {
        return false;
    }
    let dir = PathBuf::from(args.get(2).cloned().unwrap_or_default());
    if let Ok(html) = std::fs::read_to_string(dir.join("page.html")) {
        crate::riot_web::view(tr!("Kairo, vidéo du skin", "Kairo, skin video"), (1040.0, 760.0), dir, html);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_lists_levels_and_colors() {
        let skin = json!({"displayName": "</script>Vandal", "levels": [{"streamedVideo": null, "levelItem": null}, {"streamedVideo": "https://x/a.mp4", "levelItem": "EEquippableSkinLevelItem::Finisher"}], "chromas": [{"displayName": "Vandal", "streamedVideo": null}, {"displayName": "Vandal\n(variante 1 Vert)", "streamedVideo": "https://x/b.mp4"}]});
        assert!(has(&skin) && !has(&json!({"levels": [{"streamedVideo": null}]})));
        let i = items(&skin);
        assert_eq!((i["levels"][1]["sub"].as_str(), i["colors"][1]["name"].as_str()), (Some("Coup final"), Some("variante 1 Vert")));
        let p = page(&skin);
        assert!(p.contains("https://x/a.mp4") && !p.contains("__SKIN__") && !p.contains("</script>Vandal"));
    }
}
