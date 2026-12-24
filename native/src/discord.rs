use crate::{on_ui, App};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

const APP_ID: &str = "1584943298768797878";
static STATE: AtomicU8 = AtomicU8::new(0);

pub fn status() -> &'static str {
    if APP_ID.is_empty() {
        return "Pas encore active : il manque l'identifiant de l'application Discord de Kairo.";
    }
    match STATE.load(Ordering::SeqCst) {
        1 => "Connecté à Discord. Ton profil montre ta sélection, ta partie et ton champion.",
        2 => "Discord n'est pas ouvert sur ce PC.",
        _ => "Montre sur ton profil Discord ce que tu fais : salon, sélection, partie et champion.",
    }
}

fn frame(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = op.to_le_bytes().to_vec();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
    out
}

fn reply(pipe: &mut File) -> Option<(u32, Value)> {
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
    let mut body = vec![0; len.min(1 << 20)];
    pipe.read_exact(&mut body).ok()?;
    Some((u32::from_le_bytes(head[..4].try_into().ok()?), serde_json::from_slice(&body).ok()?))
}

fn connect() -> Option<File> {
    (0..10).find_map(|n| {
        let mut pipe = File::options().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()?;
        pipe.write_all(&frame(0, &json!({"v": 1, "client_id": APP_ID}))).ok()?;
        reply(&mut pipe).filter(|r| r.0 == 1).map(|_| pipe)
    })
}

pub fn activity(game: &str, phase: &str, champ: Option<(&str, &str)>, score: &str, since: i64) -> Value {
    let (title, state) = match (game, phase) {
        ("valo", "PREGAME") => ("VALORANT", "Sélection des agents"),
        ("valo", "INGAME") => ("VALORANT", "En partie"),
        ("valo", _) => ("VALORANT", "Dans les menus"),
        ("lol" | "tft", "ChampSelect") => ("League of Legends", "Sélection des champions"),
        ("lol" | "tft", "InProgress" | "GameStart" | "Reconnect") => ("League of Legends", "En partie"),
        ("lol" | "tft", "Matchmaking" | "ReadyCheck") => ("League of Legends", "En file d'attente"),
        ("lol" | "tft", "Lobby") => ("League of Legends", "Dans le salon"),
        ("tft", _) => ("Teamfight Tactics", "Regarde ses parties"),
        ("deadlock", _) => ("Deadlock", "Regarde les héros"),
        ("rivals", _) => ("Marvel Rivals", "Regarde les héros"),
        ("apex", _) => ("Apex Legends", "Regarde les légendes"),
        ("cs2", _) => ("Counter-Strike 2", "Regarde les skins"),
        ("fortnite", _) => ("Fortnite", "Regarde la boutique"),
        _ => ("League of Legends", "Regarde ses stats"),
    };
    let mut a = json!({"details": title, "state": state, "timestamps": {"start": since}});
    if let Some((name, icon)) = champ {
        a["state"] = json!(format!("{state}, {name}"));
        a["assets"] = json!({"large_image": icon, "large_text": name});
    }
    if !score.is_empty() {
        a["state"] = json!(format!("{}, {score}", a["state"].as_str().unwrap_or_default()));
    }
    a
}

type Wanted = (String, String, Option<(String, String)>, String);

fn wanted(a: &App) -> Wanted {
    let lol = a.phase.clone().unwrap_or_default();
    let valo = a.vph.clone().filter(|_| a.vopen).unwrap_or_default();
    let game = if ["ChampSelect", "InProgress", "GameStart", "Reconnect"].contains(&lol.as_str()) {
        if a.game == "tft" { "tft" } else { "lol" }
    } else if ["PREGAME", "INGAME"].contains(&valo.as_str()) {
        "valo"
    } else {
        &a.game
    }
    .to_string();
    if game == "valo" {
        let live = a.valo.live.as_ref().filter(|_| ["PREGAME", "INGAME"].contains(&valo.as_str()));
        let agent = live.zip(a.valo.d.as_ref()).and_then(|(l, d)| {
            let me = l.players.iter().find(|p| Some(&p.puuid) == a.vself.as_ref())?;
            let x = d.agents.get(&me.agent.to_lowercase())?;
            Some((x.name.clone(), x.icon.clone()))
        });
        let score = live.and_then(|l| l.score).filter(|_| valo == "INGAME").map(|(x, y)| format!("{x} à {y}")).unwrap_or_default();
        return (game, valo, agent, score);
    }
    let phase = lol;
    let busy = ["ChampSelect", "InProgress", "GameStart"].contains(&phase.as_str());
    let id = crate::ov_extra::lobby().list.iter().find(|p| p.me).map(|p| p.champ).filter(|c| *c > 0 && phase != "ChampSelect");
    let champ = id.filter(|_| busy).zip(a.d.as_ref()).and_then(|(id, d)| Some((d.champs.get(&id)?.name.clone(), crate::lol::img_champ(d, id))));
    let score = crate::overlay::now().filter(|_| champ.is_some()).map(|n| n.score).unwrap_or_default();
    (game, phase, champ, score)
}

pub fn start() {
    if APP_ID.is_empty() {
        return;
    }
    std::thread::spawn(|| {
        let mut pipe: Option<File> = None;
        let mut last = None;
        let mut since = 0;
        loop {
            std::thread::sleep(Duration::from_secs(if STATE.load(Ordering::SeqCst) == 2 { 15 } else { 5 }));
            if !crate::store::settings().discord_rpc {
                (pipe, last) = (None, None);
                STATE.store(0, Ordering::SeqCst);
                continue;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            on_ui(move |a| {
                let _ = tx.send(wanted(a));
            });
            let Ok(now) = rx.recv_timeout(Duration::from_secs(5)) else { continue };
            if pipe.is_none() {
                pipe = connect();
                last = None;
            }
            STATE.store(if pipe.is_some() { 1 } else { 2 }, Ordering::SeqCst);
            let Some(p) = pipe.as_mut().filter(|_| last.as_ref() != Some(&now)) else { continue };
            since = if last.is_none() || last.as_ref().is_some_and(|l: &Wanted| l.1 != now.1) { chrono::Local::now().timestamp() } else { since };
            let act = activity(&now.0, &now.1, now.2.as_ref().map(|c| (c.0.as_str(), c.1.as_str())), &now.3, since);
            let msg = json!({"cmd": "SET_ACTIVITY", "nonce": since.to_string(), "args": {"pid": std::process::id(), "activity": act}});
            if p.write_all(&frame(1, &msg)).is_ok() && reply(p).is_some() {
                last = Some(now);
            } else {
                pipe = None;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_text() {
        let f = frame(1, &json!({"a": 1}));
        assert_eq!((&f[..8], &f[8..]), (&[1, 0, 0, 0, 7, 0, 0, 0][..], &b"{\"a\":1}"[..]));
        let a = activity("lol", "InProgress", Some(("Ahri", "https://x/a.png")), "3/1/7", 5);
        assert_eq!((a["state"].as_str(), a["assets"]["large_image"].as_str()), (Some("En partie, Ahri, 3/1/7"), Some("https://x/a.png")));
        assert_eq!(activity("valo", "PREGAME", None, "", 1)["state"], "Sélection des agents");
        assert_eq!(activity("deadlock", "", None, "", 1)["details"], "Deadlock");
    }
}
