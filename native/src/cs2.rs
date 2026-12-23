use crate::page_profile::{col, row, toned, txt};
use crate::text::fr;
use crate::{ms, on_ui, ss, stat, App, JeuxData};
use serde_json::Value;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PORT: u16 = 47931;
const FILE: &str = "gamestate_integration_kairo.cfg";
const MAX: usize = 1 << 20;

static LAST: Mutex<Option<(Instant, Value, Value)>> = Mutex::new(None);

fn folder() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("KAIRO_CS2_DIR") {
        return Some(d.into());
    }
    let steam = crate::page_jeux::steam_dir()?;
    let mut all = libraries(&std::fs::read_to_string(format!("{steam}/steamapps/libraryfolders.vdf")).unwrap_or_default());
    all.push(steam);
    all.iter().map(|d| PathBuf::from(d).join("steamapps/common/Counter-Strike Global Offensive/game/csgo/cfg")).find(|p| p.is_dir())
}

fn libraries(vdf: &str) -> Vec<String> {
    vdf.lines().filter_map(|l| {
        let w: Vec<&str> = l.split('"').collect();
        (w.get(1) == Some(&"path")).then(|| w.get(3).map(|p| p.replace("\\\\", "/"))).flatten()
    }).collect()
}

fn token(cfg: &str) -> Option<String> {
    cfg.lines().find(|l| l.contains("\"token\"")).and_then(|l| l.split('"').nth(3)).filter(|t| !t.is_empty()).map(String::from)
}

fn config(token: &str) -> String {
    format!("\"Kairo\"\n{{\n  \"uri\" \"http://127.0.0.1:{PORT}\"\n  \"timeout\" \"3.0\"\n  \"buffer\" \"0.2\"\n  \"throttle\" \"0.5\"\n  \"heartbeat\" \"15.0\"\n  \"auth\"\n  {{\n    \"token\" \"{token}\"\n  }}\n  \"data\"\n  {{\n    \"provider\" \"1\"\n    \"map\" \"1\"\n    \"round\" \"1\"\n    \"player_id\" \"1\"\n    \"player_state\" \"1\"\n    \"player_weapons\" \"1\"\n    \"player_match_stats\" \"1\"\n  }}\n}}\n")
}

fn linked() -> Option<String> {
    token(&std::fs::read_to_string(folder()?.join(FILE)).ok()?)
}

pub fn listen() {
    static ON: AtomicBool = AtomicBool::new(false);
    if linked().is_none() || ON.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let Ok(server) = std::net::TcpListener::bind(("127.0.0.1", PORT)) else {
            ON.store(false, Ordering::SeqCst);
            return;
        };
        for mut s in server.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let got = body(&mut s);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            if let Some(v) = got.filter(|v| trusted(v, linked().as_deref())) {
                keep(v);
                on_ui(|a| {
                    if a.page() == "c-direct" {
                        crate::page_jeux::render(a);
                    }
                });
            }
        }
    });
}

fn trusted(v: &Value, token: Option<&str>) -> bool {
    token.is_some_and(|t| v["auth"]["token"] == t)
}

fn body(s: &mut impl Read) -> Option<Value> {
    let (mut all, mut part) = (vec![], [0u8; 8192]);
    loop {
        let n = s.read(&mut part).ok()?;
        all.extend_from_slice(&part[..n]);
        if n == 0 || all.len() > MAX {
            return None;
        }
        let Some(at) = all.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&all[..at]).to_ascii_lowercase();
        let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:"))?.trim().parse().ok()?;
        if len > MAX {
            return None;
        }
        if all.len() >= at + 4 + len {
            return serde_json::from_slice(&all[at + 4..at + 4 + len]).ok();
        }
    }
}

fn keep(v: Value) {
    let Ok(mut last) = LAST.lock() else { return };
    let mine = v["player"]["steamid"] == v["provider"]["steamid"];
    let own = if mine { v["player"].clone() } else { last.take().filter(|_| v["map"].is_object()).map(|l| l.2).unwrap_or_default() };
    *last = Some((Instant::now(), v, own));
}

pub fn show(out: &mut JeuxData) {
    out.search = false;
    let ask = |out: &mut JeuxData, title: &str, text: &str, button: &str, key: &str| {
        (out.empty, out.error, out.button, out.key) = (ss(title), ss(text), ss(button), ss(key));
    };
    if folder().is_none() {
        return ask(out, "Counter-Strike 2 n'est pas installé", "Installe le jeu avec Steam, puis reviens ici.", "Réessayer", "retry");
    }
    if linked().is_none() {
        return ask(out, "Relier Counter-Strike 2", &format!("Kairo ajoute un petit fichier de réglage, {FILE}, dans le dossier cfg du jeu. C'est la méthode officielle de Valve : le jeu envoie lui-même ton score à Kairo. Supprime ce fichier pour arrêter."), "Relier le jeu", "cs2-link");
    }
    let last = LAST.lock().ok().and_then(|l| l.clone()).filter(|l| l.0.elapsed() < Duration::from_secs(40) && l.1["map"].is_object());
    match last {
        Some((_, v, me)) => fill(out, &v, &me),
        None => ask(out, "Aucune partie en cours", "Lance une partie : ton score s'affiche ici tout seul. Si le jeu était déjà ouvert quand tu l'as relié, redémarre-le.", "Actualiser", "retry"),
    }
}

fn mode(m: &str) -> &str {
    match m {
        "competitive" => "Compétitif",
        "premier" => "Premier",
        "casual" => "Occasionnel",
        "deathmatch" => "Match à mort",
        "scrimcomp2v2" => "Wingman",
        "gungameprogressive" => "Course à l'armement",
        _ => "Partie",
    }
}

fn phase(v: &Value) -> &'static str {
    match (v["map"]["phase"].as_str().unwrap_or_default(), v["round"]["phase"].as_str().unwrap_or_default(), v["round"]["bomb"].as_str().unwrap_or_default()) {
        ("warmup", ..) => "Échauffement",
        ("intermission", ..) => "Mi-temps",
        ("gameover", ..) => "Partie terminée",
        (_, "live", "planted") => "Bombe posée",
        (_, _, "defused") => "Bombe désamorcée",
        (_, _, "exploded") => "Bombe explosée",
        (_, "freezetime", _) => "Achats",
        (_, "over", _) => "Manche terminée",
        _ => "Manche en cours",
    }
}

fn pretty(name: &str) -> String {
    let n = name.trim_start_matches("weapon_");
    let fixed = match n {
        "ak47" => "AK-47",
        "m4a1" => "M4A4",
        "m4a1_silencer" => "M4A1-S",
        "awp" => "AWP",
        "deagle" => "Desert Eagle",
        "usp_silencer" => "USP-S",
        "hkp2000" => "P2000",
        "sg556" => "SG 553",
        "ssg08" => "SSG 08",
        "hegrenade" => "Grenade explosive",
        "flashbang" => "Grenade flash",
        "smokegrenade" => "Fumigène",
        "molotov" => "Molotov",
        "incgrenade" => "Grenade incendiaire",
        "decoy" => "Leurre",
        "c4" => "Bombe C4",
        "taser" => "Zeus",
        x if x.starts_with("knife") || x == "bayonet" => "Couteau",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.into();
    }
    if n.chars().any(|c| c.is_ascii_digit()) {
        return n.to_uppercase();
    }
    capital(n)
}

fn capital(n: &str) -> String {
    let mut c = n.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn fill(out: &mut JeuxData, v: &Value, me: &Value) {
    let n = |x: &Value| x.as_i64().unwrap_or(0);
    let (map, st, score) = (&v["map"], &me["state"], &me["match_stats"]);
    let name = map["name"].as_str().unwrap_or_default();
    let name = name.rsplit('/').next().unwrap_or_default().split_once('_').map_or(name, |x| x.1);
    let (ct, t) = (n(&map["team_ct"]["score"]), n(&map["team_t"]["score"]));
    let terro = me["team"] == "T";
    let (us, them) = if terro { (t, ct) } else { (ct, t) };
    out.title = ss(format!("{} : {us} à {them}", capital(name)));
    out.text = ss(format!("{}, manche {}. {}. Tu joues {}.", mode(map["mode"].as_str().unwrap_or_default()), n(&map["round"]) + 1, phase(v), if terro { "terroriste" } else { "antiterroriste" }));
    let (k, d) = (n(&score["kills"]), n(&score["deaths"]));
    let kd = k as f64 / d.max(1) as f64;
    out.stats = ms(vec![
        stat(format!("{k} / {d} / {}", n(&score["assists"])), "K / D / A", 0),
        stat(crate::text::d2(kd), "K/D", crate::good(kd >= 1.0)),
        stat(n(&score["mvps"]).to_string(), "MVP", 0),
        stat(n(&score["score"]).to_string(), "Score", 0),
        stat(n(&st["round_kills"]).to_string(), "Kills de la manche", 0),
        stat(n(&st["health"]).to_string(), "Vie", 0),
        stat(n(&st["armor"]).to_string(), "Armure", 0),
        stat(format!("{} $", fr(n(&st["money"]))), "Argent", 0),
        stat(format!("{} $", fr(n(&st["equip_value"]))), "Équipement", 0),
    ]);
    out.cols = ms(vec![col("Ton arsenal", 0.0), col("Munitions", 140.0), col("", 120.0)]);
    out.rows = ms(me["weapons"].as_object().into_iter().flatten().map(|(_, w)| {
        let ammo = w["ammo_clip"].as_i64().map(|c| format!("{c} / {}", n(&w["ammo_reserve"]))).unwrap_or_default();
        row(vec![txt(pretty(w["name"].as_str().unwrap_or_default())), txt(ammo), toned(if w["state"] == "active" { "En main" } else { "" }, 1)], "")
    }).collect());
}

pub fn link(a: &mut App) {
    let done = match folder() {
        Some(_) if crate::net::readonly() && std::env::var("KAIRO_CS2_DIR").is_err() => return,
        Some(d) => std::fs::write(d.join(FILE), config(&format!("{:016x}", std::hash::RandomState::new().build_hasher().finish()))),
        None => return,
    };
    if let Err(e) = done {
        a.jeux.fail(format!("Impossible d'écrire dans le dossier du jeu : {e}"));
        return crate::page_jeux::render(a);
    }
    listen();
    crate::page_jeux::render(a);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_current_token_is_trusted() {
        let v = json!({"auth": {"token": "neuf"}});
        assert!(trusted(&v, token(&config("neuf")).as_deref()));
        assert!(!trusted(&v, Some("ancien")) && !trusted(&v, None) && !trusted(&json!({}), Some("neuf")));
    }

    #[test]
    fn game_state_is_read_and_shown() {
        assert_eq!(token(&config("abc")), Some("abc".into()));
        assert_eq!(libraries("\"path\"\t\t\"D:\\\\Jeux\""), ["D:/Jeux"]);
        let v = json!({"provider": {"steamid": "1"}, "map": {"name": "de_dust2", "mode": "competitive", "round": 9, "team_ct": {"score": 3}, "team_t": {"score": 6}}, "round": {"phase": "live", "bomb": "planted"}, "player": {"steamid": "1", "team": "T", "match_stats": {"kills": 12, "deaths": 6}, "state": {"money": 4150}, "weapons": {"weapon_0": {"name": "weapon_ak47", "state": "active", "ammo_clip": 30, "ammo_reserve": 90}}}});
        let raw = v.to_string();
        let post = format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n{raw}", raw.len());
        assert_eq!(body(&mut post.as_bytes()), Some(v.clone()));
        assert_eq!(body(&mut &b"POST / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n"[..]), None);
        keep(v.clone());
        let mut seen = v.clone();
        seen["player"] = json!({"steamid": "2", "match_stats": {"kills": 1}});
        keep(seen);
        let (_, now, me) = LAST.lock().unwrap().clone().unwrap();
        let mut out = JeuxData::default();
        fill(&mut out, &now, &me);
        assert_eq!(out.title, "Dust2 : 6 à 3");
        assert!(out.text.contains("manche 10. Bombe posée. Tu joues terroriste"));
        use slint::Model;
        assert_eq!(out.stats.row_data(0).unwrap().value, "12 / 6 / 0");
        assert_eq!(out.rows.row_count(), 1);
    }
}
