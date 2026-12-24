use crate::lang::Tr;
use crate::{net, on_ui, spawn, text, App};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::SeqCst};
use std::time::{Duration, Instant};

static BUSY: AtomicBool = AtomicBool::new(false);
static WANTS_API: AtomicBool = AtomicBool::new(false);
static OPENED: AtomicI64 = AtomicI64::new(0);

const GAME: &str = "League of Legends.exe";
const PLAYBACK: &str = "https://127.0.0.1:2999/replay/playback";
const CLOSED: Tr = Tr("Ouvre le client League of Legends, puis réessaie.", "Open the League of Legends client, then try again.");
const DOWNLOAD_FAILED: Tr = Tr("Le téléchargement du replay a raté. Réessaie dans un instant.", "The replay download failed. Try again in a moment.");

struct Busy;

impl Busy {
    fn take() -> Option<Busy> {
        (!BUSY.swap(true, SeqCst)).then_some(Busy)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, SeqCst);
    }
}

#[derive(Debug, PartialEq)]
enum Step {
    Wait,
    Download,
    Watch,
}

pub fn wants_api() -> bool {
    WANTS_API.load(SeqCst)
}

pub fn ready(id: i64, puuid: &str) -> bool {
    !net::readonly()
        && id > 0
        && !crate::public::is_public(id)
        && !puuid.is_empty()
        && net::known_json("lcu:/lol-summoner/v1/current-summoner").is_some_and(|m| m["puuid"] == puuid)
        && net::process_running("LeagueClientUx.exe")
}

fn parse(key: &str) -> Option<(i64, i64)> {
    let (id, at) = key.strip_prefix("replay:")?.split_once(':')?;
    Some((id.parse().ok()?, at.parse().ok()?))
}

fn start_at(death_ms: i64) -> f64 {
    (death_ms as f64 / 1000.0 - 15.0).max(0.0)
}

fn step(state: &str, waited: u64, asked: Option<u64>) -> Result<Step, &'static str> {
    let fresh = asked.is_some_and(|s| s < 5);
    match state {
        "watch" => Ok(Step::Watch),
        "download" | "retryDownload" if asked.is_none() => Ok(Step::Download),
        "found" if asked.is_none() && waited >= 5 => Ok(Step::Download),
        "missingOrExpired" => Err(tr!("Ce replay a expiré : Riot les retire au patch suivant.", "This replay has expired: Riot removes them on the next patch.")),
        "incompatible" => Err(tr!("Ce replay vient d'un ancien patch : le jeu ne peut plus le lire.", "This replay comes from an old patch: the game can't play it anymore.")),
        "lost" => Err(tr!("Riot n'a pas gardé le replay de cette partie.", "Riot didn't keep the replay of this game.")),
        "unsupported" => Err(tr!("Ce type de partie n'a pas de replay.", "This type of game has no replay.")),
        "retryDownload" | "error" if !fresh => Err(DOWNLOAD_FAILED.get()),
        _ => Ok(Step::Wait),
    }
}

fn with_replay_api(text: &str) -> String {
    let eol = if text.contains("\r\n") || !text.contains('\n') { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(text.len() + 32);
    let mut general = false;
    let mut found = false;
    let mut insert = None;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let name = body.trim_start_matches("\u{ef}\u{bb}\u{bf}").trim();
        if name.starts_with('[') {
            general = name.eq_ignore_ascii_case("[General]");
        }
        match body.split_once('=') {
            Some((k, v)) if general && k.trim().eq_ignore_ascii_case("EnableReplayApi") => {
                found = true;
                if v.trim() == "1" {
                    out.push_str(line);
                } else {
                    out.push_str(&format!("{k}=1{}", &line[body.len()..]));
                }
            }
            _ => out.push_str(line),
        }
        if general && insert.is_none() {
            insert = Some(out.len());
        }
    }
    if found {
        return out;
    }
    let at = insert.unwrap_or(out.len());
    let gap = if at == 0 || out[..at].ends_with('\n') { "" } else { eol };
    let head = if insert.is_none() { format!("[General]{eol}") } else { String::new() };
    out.insert_str(at, &format!("{gap}{head}EnableReplayApi=1{eol}"));
    out
}

fn patched(old: &[u8]) -> Option<Vec<u8>> {
    if old.contains(&0) {
        return None;
    }
    let text: String = old.iter().map(|b| *b as char).collect();
    Some(with_replay_api(&text).chars().map(|c| c as u8).collect())
}

fn plain(e: String) -> String {
    let http = e.starts_with(|c: char| c.is_ascii_digit());
    if http || e == "LECTURE_SEULE" { text::friendly_error(&e) } else { CLOSED.into() }
}

async fn config_file() -> Result<PathBuf, String> {
    let dir = net::lcu("GET", "/data-store/v1/install-dir", None).await.map_err(plain)?;
    let dir = dir.as_str().filter(|d| !d.is_empty()).ok_or(tr!("Dossier de League of Legends introuvable.", "League of Legends folder not found."))?;
    Ok(PathBuf::from(dir).join("Config").join("game.cfg"))
}

async fn api_on() -> Option<bool> {
    let old = std::fs::read(config_file().await.ok()?).ok()?;
    Some(patched(&old)? == old)
}

async fn free() -> Result<(), String> {
    let phase = net::lcu("GET", "/lol-gameflow/v1/gameflow-phase", None).await.map_err(plain)?;
    if matches!(phase.as_str(), Some("ReadyCheck" | "ChampSelect" | "GameStart" | "InProgress" | "Reconnect")) {
        return Err(tr!("Une partie est en cours ou va commencer : attends la fin pour ouvrir le replay.", "A game is in progress or about to start: wait for it to end to open the replay.").into());
    }
    if net::process_running(GAME) {
        return Err(tr!("Le jeu est déjà ouvert : ferme-le d'abord.", "The game is already open: close it first.").into());
    }
    Ok(())
}

async fn wait_game() {
    for _ in 0..20 {
        if net::process_running(GAME) {
            return;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn create_metadata(id: i64) -> Result<(), String> {
    let g = net::get(&format!("/lol-match-history/v1/games/{id}")).await.map_err(plain)?;
    let end = g["gameCreation"].as_i64().unwrap_or(0) + g["gameDuration"].as_i64().unwrap_or(0) * 1000;
    let body = json!({"gameVersion": g["gameVersion"], "gameType": g["gameType"], "queueId": g["queueId"], "gameEnd": end});
    net::lcu("POST", &format!("/lol-replays/v2/metadata/{id}/create"), Some(body)).await.map(|_| ()).map_err(plain)
}

async fn prepare(id: i64, context: &Value) -> Result<(), String> {
    let path = format!("/lol-replays/v1/metadata/{id}");
    let start = Instant::now();
    let mut asked: Option<Instant> = None;
    let mut created = false;
    while start.elapsed() < Duration::from_secs(180) {
        match net::lcu("GET", &path, None).await {
            Ok(m) => match step(m["state"].as_str().unwrap_or_default(), start.elapsed().as_secs(), asked.map(|t| t.elapsed().as_secs()))? {
                Step::Watch => return Ok(()),
                Step::Download => {
                    net::lcu("POST", &format!("/lol-replays/v1/rofls/{id}/download"), Some(context.clone())).await.map_err(|e| if e.starts_with(|c: char| c.is_ascii_digit()) { DOWNLOAD_FAILED.into() } else { plain(e) })?;
                    asked = Some(Instant::now());
                    on_ui(|a| a.toast(tr!("Téléchargement du replay…", "Downloading the replay…")));
                }
                Step::Wait => {}
            },
            Err(e) if e.starts_with("404") => {
                if !created {
                    create_metadata(id).await?;
                    created = true;
                }
            }
            Err(e) => return Err(plain(e)),
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Err(tr!("Le replay met trop de temps à arriver. Réessaie dans un instant.", "The replay is taking too long to arrive. Try again in a moment.").into())
}

async fn playback(body: Option<Value>) -> Option<Value> {
    let http = &net::net().http;
    let req = match body {
        Some(b) => http.post(PLAYBACK).json(&b),
        None => http.get(PLAYBACK),
    };
    req.send().await.ok()?.error_for_status().ok()?.json().await.ok()
}

fn arrived(p: &Value, target: f64) -> bool {
    p["seeking"] != true && p["time"].as_f64().is_some_and(|t| t >= target - 3.0 && t <= target + 20.0)
}

async fn seek(target: f64) -> bool {
    let start = Instant::now();
    let mut asked = false;
    let mut seen = false;
    while start.elapsed() < Duration::from_secs(120) {
        let running = net::process_running(GAME);
        if seen && !running {
            return false;
        }
        seen |= running;
        if let Some(p) = playback(None).await.filter(|p| p["length"].as_f64().unwrap_or(0.0) > 0.0) {
            if asked && arrived(&p, target) {
                return true;
            }
            if p["seeking"] != true {
                playback(Some(json!({"time": target}))).await;
                asked = true;
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    false
}

async fn open(id: i64, death_ms: i64) -> Result<String, String> {
    let target = start_at(death_ms);
    let by_hand = tf!("Avance jusqu'à {}", "Skip forward to {}", text::mmss(target));
    let c = net::lcu("GET", "/lol-replays/v1/configuration", None).await.map_err(plain)?;
    let already = c["isPlayingReplay"] == true;
    if already && OPENED.load(SeqCst) != id {
        return Err(tr!("Un replay est déjà ouvert : ferme-le d'abord.", "A replay is already open: close it first.").into());
    }
    if !already {
        free().await?;
        if c["isPatching"] == true {
            return Err(tr!("League of Legends se met à jour : réessaie après.", "League of Legends is updating: try again afterwards.").into());
        }
        if c["isReplaysEnabled"] != true {
            return Err(tr!("Les replays sont désactivés par Riot pour le moment.", "Replays are currently disabled by Riot.").into());
        }
    }
    let api = api_on().await;
    WANTS_API.store(api == Some(false), SeqCst);
    if !already {
        let context = json!({"componentType": "replay-button_match-history"});
        prepare(id, &context).await?;
        free().await?;
        net::lcu("POST", &format!("/lol-replays/v1/rofls/{id}/watch"), Some(context)).await.map_err(plain)?;
        OPENED.store(id, SeqCst);
    }
    if api != Some(true) {
        let text = tf!("Le replay s'ouvre. {by_hand}", "The replay is opening. {by_hand}");
        if !already {
            let now = text.clone();
            on_ui(move |a| a.toast(now));
            wait_game().await;
        }
        return Ok(text);
    }
    if !already {
        on_ui(|a| a.toast(tr!("Le replay s'ouvre, Kairo va avancer jusqu'à ta mort", "The replay is opening, Kairo will skip to your death")));
    }
    Ok(if seek(target).await { tr!("Le replay est 15 secondes avant ta mort", "The replay is 15 seconds before your death").into() } else { tf!("Kairo n'a pas pu avancer seul. {by_hand}", "Kairo couldn't skip forward on its own. {by_hand}") })
}

async fn enable_api() -> Result<String, String> {
    let path = config_file().await?;
    if net::process_running(GAME) {
        return Err(tr!("Ferme d'abord la partie ou le replay, puis réessaie.", "Close the game or the replay first, then try again.").into());
    }
    let old = std::fs::read(&path).map_err(|e| tf!("Impossible de lire game.cfg : {e}", "Can't read game.cfg: {e}"))?;
    let new = patched(&old).ok_or(tr!("Format de game.cfg inconnu : Kairo n'y touche pas.", "Unknown game.cfg format: Kairo leaves it alone."))?;
    if new != old {
        if std::fs::metadata(&path).is_ok_and(|m| m.permissions().readonly()) {
            return Err(tr!("game.cfg est en lecture seule : Kairo n'y touche pas.", "game.cfg is read-only: Kairo leaves it alone.").into());
        }
        let fail = |e: std::io::Error| tf!("Impossible de modifier game.cfg : {e}", "Can't edit game.cfg: {e}");
        std::fs::copy(&path, path.with_file_name("game.cfg.kairo-sauvegarde")).map_err(fail)?;
        let tmp = path.with_file_name("game.cfg.kairo-tmp");
        std::fs::write(&tmp, new).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            fail(e)
        })?;
    }
    WANTS_API.store(false, SeqCst);
    Ok(tr!("C'est activé. Reclique sur une mort pour y aller directement", "It's on. Click a death again to go straight to it").into())
}

pub fn action(a: &mut App, key: &str) -> bool {
    let target = parse(key);
    if target.is_none() && key != "replay-api-on" {
        return false;
    }
    if net::readonly() || net::faked() {
        a.toast(text::friendly_error("LECTURE_SEULE"));
        return true;
    }
    if target.is_some_and(|(id, _)| id <= 0 || crate::public::is_public(id)) {
        a.toast(tr!("Cette partie ne vient pas du client League of Legends : pas de replay.", "This game doesn't come from the League of Legends client: no replay."));
        return true;
    }
    let Some(busy) = Busy::take() else {
        a.toast(tr!("Un replay est déjà en préparation, patiente un instant", "A replay is already being prepared, hang on"));
        return true;
    };
    if target.is_some() {
        a.toast(tr!("Préparation du replay…", "Preparing the replay…"));
    }
    spawn(async move {
        let done = match target {
            Some((id, at)) => open(id, at).await,
            None => enable_api().await,
        };
        drop(busy);
        on_ui(move |a| {
            a.toast(done.unwrap_or_else(|e| e));
            if a.page() == "match" && a.match_.tab == "morts" {
                crate::page_profile::action(a, "mtab:morts");
            }
        });
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_api_keeps_the_rest_of_the_file() {
        let off = "\r\n[HUD]\r\nEnableReplayApi=0\r\n[General]\r\nA=1\r\nEnableReplayApi=0\r\nB=2";
        let on = "\r\n[HUD]\r\nEnableReplayApi=0\r\n[General]\r\nA=1\r\nEnableReplayApi=1\r\nB=2";
        assert_eq!(with_replay_api(off), on);
        assert_eq!(with_replay_api(on), on);
        assert_eq!(with_replay_api("[General]\nA=1\n\n[HUD]\nB=2\n"), "[General]\nEnableReplayApi=1\nA=1\n\n[HUD]\nB=2\n");
        assert_eq!(with_replay_api("[General]"), "[General]\r\nEnableReplayApi=1\r\n");
        assert_eq!(with_replay_api("[HUD]\r\nB=2"), "[HUD]\r\nB=2\r\n[General]\r\nEnableReplayApi=1\r\n");
        assert_eq!(with_replay_api(""), "[General]\r\nEnableReplayApi=1\r\n");
    }

    #[test]
    fn unknown_bytes_survive() {
        assert_eq!(patched(b"\xef\xbb\xbf[General]\r\nNom=\xe9\xff\x80\r\nEnableReplayApi=0\r\n").unwrap(), b"\xef\xbb\xbf[General]\r\nNom=\xe9\xff\x80\r\nEnableReplayApi=1\r\n");
        assert_eq!(patched(b"[\0G\0"), None);
    }

    #[test]
    fn key_gives_game_and_time() {
        assert_eq!(parse("replay:7123456789:872000"), Some((7123456789, 872000)));
        assert_eq!(parse("replay:7123456789"), None);
        assert_eq!(parse("replay-api-on"), None);
        assert_eq!(text::mmss(start_at(872_000)), "14:17");
        assert_eq!(start_at(9_000), 0.0);
    }

    #[test]
    fn state_leads_to_the_next_step() {
        assert_eq!(step("checking", 0, None), Ok(Step::Wait));
        assert_eq!(step("found", 6, None), Ok(Step::Download));
        assert_eq!(step("download", 0, None), Ok(Step::Download));
        assert_eq!(step("retryDownload", 0, None), Ok(Step::Download));
        assert_eq!(step("download", 9, Some(9)), Ok(Step::Wait));
        assert_eq!(step("retryDownload", 9, Some(1)), Ok(Step::Wait));
        assert_eq!(step("retryDownload", 9, Some(9)), Err(DOWNLOAD_FAILED.get()));
        assert_eq!(step("downloading", 9, Some(9)), Ok(Step::Wait));
        assert_eq!(step("watch", 9, Some(9)), Ok(Step::Watch));
        assert!(step("missingOrExpired", 0, None).unwrap_err().contains("expiré"));
    }

    #[test]
    fn arrival_ignores_a_running_seek() {
        assert!(arrived(&json!({"time": 858.2, "seeking": false}), 857.0));
        assert!(!arrived(&json!({"time": 858.2, "seeking": true}), 857.0));
        assert!(!arrived(&json!({"time": 12.0, "seeking": false}), 857.0));
    }
}
