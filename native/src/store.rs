use crate::history::{merge_games, Game};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static FROZEN: AtomicBool = AtomicBool::new(false);
static LATE: AtomicBool = AtomicBool::new(false);
static DISK: Mutex<()> = Mutex::new(());
static STORE: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new();

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("KAIRO_DATA_DIR") {
        return PathBuf::from(d);
    }
    Path::new(&std::env::var("LOCALAPPDATA").unwrap_or_default()).join("dev.ethone.ethra")
}

fn file() -> PathBuf {
    data_dir().join("store.json")
}

fn map() -> &'static Mutex<BTreeMap<String, String>> {
    STORE.get_or_init(|| {
        let mut m = read_or(&file(), || {
            let src = std::env::var("KAIRO_MIGRATE_FROM").map(PathBuf::from).unwrap_or_else(|_| Path::new(&std::env::var("LOCALAPPDATA").unwrap_or_default()).join("dev.ethone.ethra").join("EBWebView").join("Default").join("Local Storage").join("leveldb"));
            let m = migrate(&src).unwrap_or_default();
            write(&m);
            m
        });
        split(&data_dir(), &mut m);
        Mutex::new(m)
    })
}

const GAMES: &str = "rw-games-";

fn games_file(dir: &Path, key: &str) -> Option<PathBuf> {
    let id = key.strip_prefix(GAMES).filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))?;
    Some(dir.join("games").join(format!("{id}.json")))
}

fn put(path: &Path, text: &str) -> bool {
    let _ = path.parent().map(std::fs::create_dir_all);
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let done = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    done.is_ok() && std::fs::rename(&tmp, path).is_ok()
}

fn split(dir: &Path, m: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir.join("games")).into_iter().flatten().flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|x| x.to_str()) else { continue };
        let key = format!("{GAMES}{id}");
        let Ok(bytes) = read_retry(&path) else {
            FROZEN.store(true, Ordering::SeqCst);
            continue;
        };
        let (Ok(games), Ok(text)) = (serde_json::from_slice::<Vec<Game>>(&bytes), String::from_utf8(bytes)) else {
            if std::fs::rename(&path, bad_path(&path)).is_err() {
                FROZEN.store(true, Ordering::SeqCst);
            }
            continue;
        };
        let old: Option<Vec<Game>> = m.get(&key).and_then(|t| serde_json::from_str(t).ok());
        let text = match old {
            Some(old) => {
                let both = merge_games(games, old, crate::page_profile::KEPT_GAMES);
                let Ok(t) = serde_json::to_string(&both) else { continue };
                if !put(&path, &t) {
                    FROZEN.store(true, Ordering::SeqCst);
                }
                t
            }
            None => text,
        };
        m.insert(key, text);
    }
    if FROZEN.load(Ordering::SeqCst) {
        return;
    }
    for (k, v) in m.iter() {
        if let Some(f) = games_file(dir, k).filter(|f| !f.exists()) {
            put(&f, v);
        }
    }
}

fn gone(r: &std::io::Result<Vec<u8>>) -> bool {
    r.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

fn read_retry(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut read = std::fs::read(path);
    for _ in 0..10 {
        if read.is_ok() || gone(&read) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        read = std::fs::read(path);
    }
    read
}

fn bad_path(path: &Path) -> PathBuf {
    (0..).map(|i| path.with_extension(if i == 0 { "json.bad".to_string() } else { format!("json.{i}.bad") })).find(|p| !p.exists()).unwrap_or_default()
}

fn read_or(path: &Path, fresh: impl FnOnce() -> BTreeMap<String, String>) -> BTreeMap<String, String> {
    let read = read_retry(path);
    if gone(&read) {
        return fresh();
    }
    let Ok(bytes) = read else {
        FROZEN.store(true, Ordering::SeqCst);
        return BTreeMap::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let bad = bad_path(path);
        if std::fs::copy(path, &bad).is_err() && std::fs::rename(path, &bad).is_err() {
            FROZEN.store(true, Ordering::SeqCst);
        }
        BTreeMap::new()
    })
}

fn small_text(m: &BTreeMap<String, String>) -> Option<String> {
    if FROZEN.load(Ordering::SeqCst) {
        return None;
    }
    let dir = data_dir();
    let small: BTreeMap<&String, &String> = m.iter().filter(|(k, _)| !games_file(&dir, k).is_some_and(|f| f.exists())).collect();
    serde_json::to_string(&small).ok()
}

fn write(m: &BTreeMap<String, String>) {
    if let Some(text) = small_text(m) {
        put(&file(), &text);
    }
}

pub fn flush() {
    let _turn = DISK.lock().unwrap();
    let text = small_text(&map().lock().unwrap());
    if let Some(text) = text {
        put(&file(), &text);
    }
}

pub fn set_later(key: &str, value: String) {
    if map().lock().unwrap().insert(key.to_string(), value.clone()) == Some(value) {
        return;
    }
    if !LATE.swap(true, Ordering::SeqCst) {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(400));
            LATE.store(false, Ordering::SeqCst);
            flush();
        });
    }
}

pub fn get(key: &str) -> Option<String> {
    map().lock().unwrap().get(key).cloned()
}

pub fn set(key: &str, value: String) {
    let mut m = map().lock().unwrap();
    if let Some(f) = games_file(&data_dir(), key) {
        if m.get(key) == Some(&value) {
            return;
        }
        let done = FROZEN.load(Ordering::SeqCst) || put(&f, &value);
        if !done && f.exists() {
            return;
        }
        m.insert(key.to_string(), value);
        if done {
            return;
        }
    } else {
        m.insert(key.to_string(), value);
    }
    drop(m);
    flush();
}

pub fn remove(keys: &[String]) {
    let mut m = map().lock().unwrap();
    for k in keys {
        if let Some(f) = games_file(&data_dir(), k).filter(|_| !FROZEN.load(Ordering::SeqCst)) {
            let _ = std::fs::remove_file(f);
        }
        m.remove(k);
    }
    drop(m);
    flush();
}

fn portable(key: &str) -> bool {
    key.starts_with("rw-") && !key.starts_with("rw-cle-") && !["rw-window", "rw-tabs", "rw-version", "rw-tft"].iter().any(|k| key.starts_with(k))
}

pub fn pack() -> String {
    let m = map().lock().unwrap();
    let kept: BTreeMap<&String, &String> = m.iter().filter(|(k, _)| portable(k)).collect();
    serde_json::json!({"kairo": 1, "donnees": kept}).to_string()
}

fn unpack(text: &str) -> Option<BTreeMap<String, String>> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if v["kairo"] != 1 {
        return None;
    }
    let all: BTreeMap<String, String> = serde_json::from_value(v["donnees"].clone()).ok()?;
    let all: BTreeMap<_, _> = all.into_iter().filter(|(k, _)| portable(k)).collect();
    (!all.is_empty()).then_some(all)
}

pub fn restore(text: &str) -> Result<usize, String> {
    let all = unpack(text).ok_or_else(|| tr!("ce fichier ne vient pas de Kairo", "this file isn't from Kairo").to_string())?;
    let before = data_dir().join("avant-restauration.json");
    std::fs::write(&before, pack()).map_err(|e| e.to_string())?;
    let n = all.len();
    for (k, v) in all {
        set(&k, v);
    }
    Ok(n)
}

pub fn keys_with(prefix: &str) -> Vec<String> {
    map().lock().unwrap().keys().filter(|k| k.starts_with(prefix)).cloned().collect()
}

pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&get(key)?).ok()
}

pub fn save<T: Serialize>(key: &str, value: &T) {
    if let Ok(t) = serde_json::to_string(value) {
        set(key, t);
    }
}

pub fn migrate(src: &Path) -> Option<BTreeMap<String, String>> {
    if !src.is_dir() {
        return None;
    }
    let tmp = std::env::temp_dir().join(format!("kairo-ls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).ok()?;
    for e in std::fs::read_dir(src).ok()?.flatten() {
        if e.file_name() != "LOCK" {
            let _ = std::fs::copy(e.path(), tmp.join(e.file_name()));
        }
    }
    let out = read_leveldb(&tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    out
}

fn decode(v: &[u8]) -> Option<String> {
    match v.first()? {
        0 => {
            let u: Vec<u16> = v[1..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Some(String::from_utf16_lossy(&u))
        }
        1 => Some(v[1..].iter().map(|b| *b as char).collect()),
        _ => None,
    }
}

fn read_leveldb(dir: &Path) -> Option<BTreeMap<String, String>> {
    use rusty_leveldb::LdbIterator;
    let opts = rusty_leveldb::Options { create_if_missing: false, ..Default::default() };
    let mut db = rusty_leveldb::DB::open(dir, opts).ok()?;
    let mut it = db.new_iter().ok()?;
    let mut out = BTreeMap::new();
    it.seek_to_first();
    while let Some((k, v)) = it.next() {
        let Some(pos) = k.windows(2).position(|w| w == [0, 1]) else { continue };
        if !k.starts_with(b"_") || !k[..pos].ends_with(b"tauri.localhost") {
            continue;
        }
        let key: String = k[pos + 2..].iter().map(|b| *b as char).collect();
        if key.starts_with("rw-") {
            if let Some(text) = decode(&v) {
                out.insert(key, text);
            }
        }
    }
    Some(out)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub auto_runes: bool,
    pub auto_spells: bool,
    pub auto_items: bool,
    pub auto_accept: bool,
    pub source: String,
    pub ov_timers: bool,
    pub ov_enabled: bool,
    pub ov_alerts: bool,
    pub ov_bench: bool,
    pub ov_skill: bool,
    pub ov_deaths: bool,
    pub ov_item: bool,
    pub ov_fixed: bool,
    pub ov_target: bool,
    pub ov_duel: bool,
    pub ov_duel_long: bool,
    pub ov_jungle: bool,
    pub ov_loading: bool,
    pub ov_tab: bool,
    pub ov_aram: bool,
    pub ov_aram_list: bool,
    #[serde(default = "i64::default")]
    pub ov_rev: i64,
    pub ov_relics: bool,
    pub ov_aram_only: bool,
    pub ov_cards_back: bool,
    pub ov_clock_back: bool,
    pub ov_worth: bool,
    pub ov_alert_sec: i64,
    pub ov_minimap: bool,
    pub ov_map_epic: bool,
    pub ov_scout: bool,
    pub ov_runes: bool,
    pub ov_draft: bool,
    pub ov_valo: bool,
    pub ov_soon: bool,
    pub ov_next_first: bool,
    pub ov_real_sides: bool,
    pub ov_arrows: bool,
    pub ov_head: bool,
    pub ov_strips: bool,
    pub ov_snap: bool,
    pub ov_yield: bool,
    pub ov_bg: i64,
    pub ov_skill_color: String,
    pub ov_show: HashMap<String, String>,
    pub ov_size: HashMap<String, i64>,
    pub ov_hide_key: String,
    pub ov_scout_key: String,
    pub ov_show_key: String,
    pub flash_left: bool,
    pub focus_lock: bool,
    pub auto_update: bool,
    pub ov_load_stats: Vec<String>,
    pub ov_perf: Vec<String>,
    pub ov_goal: String,
    pub rank_filter: String,
    pub jungle_route: String,
    pub auto_open_live: bool,
    pub follow_game: bool,
    pub auto_open_recap: bool,
    pub close_to_tray: bool,
    pub tilt_advice: bool,
    pub session_goal: i64,
    pub theme: String,
    pub lang: String,
    pub ui_scale: i64,
    pub reduced_motion: bool,
    pub color_safe: bool,
    pub compact: bool,
    pub accent: String,
    pub logo: String,
    pub home_news: bool,
    pub home_goal: bool,
    pub home_time: bool,
    pub home_perf: bool,
    pub home_champs: bool,
    pub voice: bool,
    pub play_limit: i64,
    pub discord_rpc: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            auto_runes: false,
            auto_spells: false,
            auto_items: false,
            auto_accept: true,
            source: "auto".into(),
            ov_timers: true,
            ov_enabled: true,
            ov_alerts: true,
            ov_bench: true,
            ov_skill: false,
            ov_deaths: false,
            ov_item: true,
            ov_fixed: false,
            ov_target: false,
            ov_duel: false,
            ov_duel_long: false,
            ov_jungle: true,
            ov_loading: true,
            ov_tab: false,
            ov_aram: true,
            ov_aram_list: false,
            ov_rev: 3,
            ov_relics: true,
            ov_aram_only: true,
            ov_cards_back: false,
            ov_clock_back: false,
            ov_worth: true,
            ov_alert_sec: 60,
            ov_minimap: true,
            ov_map_epic: false,
            ov_scout: true,
            ov_runes: false,
            ov_draft: false,
            ov_valo: true,
            ov_soon: true,
            ov_next_first: false,
            ov_real_sides: false,
            ov_arrows: false,
            ov_head: true,
            ov_strips: false,
            ov_snap: true,
            ov_yield: true,
            ov_bg: 50,
            ov_skill_color: "braise".into(),
            ov_show: HashMap::new(),
            ov_size: HashMap::new(),
            ov_hide_key: "Alt+H".into(),
            ov_scout_key: "Alt+X".into(),
            ov_show_key: "Alt+C".into(),
            flash_left: false,
            focus_lock: true,
            auto_update: true,
            ov_load_stats: ["wr", "champ", "kda", "mastery"].map(String::from).to_vec(),
            ov_perf: ["csm", "gpm", "kda"].map(String::from).to_vec(),
            ov_goal: "lane".into(),
            rank_filter: "emerald_plus".into(),
            jungle_route: "red".into(),
            auto_open_live: true,
            follow_game: true,
            auto_open_recap: true,
            close_to_tray: false,
            tilt_advice: true,
            session_goal: 0,
            theme: "dark".into(),
            lang: "fr".into(),
            ui_scale: 100,
            reduced_motion: false,
            color_safe: false,
            compact: false,
            accent: String::new(),
            logo: String::new(),
            home_news: true,
            home_goal: true,
            home_time: true,
            home_perf: true,
            home_champs: true,
            voice: false,
            play_limit: 0,
            discord_rpc: false,
        }
    }
}

pub fn settings() -> Settings {
    load("rw-settings").unwrap_or_default()
}

pub fn lean(s: Settings) -> Settings {
    let d = Settings::default();
    if s.ov_rev >= d.ov_rev {
        return s;
    }
    let s = Settings { auto_accept: s.auto_accept || s.ov_rev < 2, ov_item: true, ..s };
    if s.ov_rev > 0 {
        return Settings { ov_rev: d.ov_rev, ..s };
    }
    Settings { ov_rev: d.ov_rev, ov_skill: d.ov_skill, ov_deaths: d.ov_deaths, ov_item: d.ov_item, ov_tab: d.ov_tab, ov_runes: d.ov_runes, ov_draft: d.ov_draft, ov_soon: d.ov_soon, ov_bg: d.ov_bg, ov_perf: d.ov_perf, ..s }
}

pub fn save_settings(s: &Settings) {
    save("rw-settings", s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_leave_keys_behind() {
        assert!(portable("rw-settings") && portable("rw-games-ab") && portable("rw-lp-ab"));
        assert!(!portable("rw-cle-steam") && !portable("rw-window") && !portable("autre"));
        let file = r#"{"kairo":1,"donnees":{"rw-settings":"{}","rw-cle-steam":"x","../a":"y"}}"#;
        assert_eq!(unpack(file).unwrap().into_keys().collect::<Vec<_>>(), ["rw-settings"]);
        assert!(unpack("{}").is_none() && unpack(r#"{"kairo":1,"donnees":{}}"#).is_none() && unpack("rien").is_none());
    }

    #[test]
    fn old_overlays_become_lean_once() {
        let old: Settings = serde_json::from_str(r#"{"ovItem":true,"ovSkill":true,"theme":"light"}"#).unwrap();
        let s = lean(old);
        assert!(s.ov_item && !s.ov_skill && s.ov_soon && s.theme == "light");
        assert!(s.auto_accept);
        assert!(!lean(Settings { auto_accept: false, ..s.clone() }).auto_accept);
        let kept = lean(Settings { ov_rev: 1, ov_item: false, auto_accept: false, ..s.clone() });
        assert!(kept.auto_accept && kept.ov_item && kept.ov_rev == 3);
        let kept = lean(Settings { ov_rev: 2, auto_accept: false, ov_item: false, ..s.clone() });
        assert!(!kept.auto_accept && kept.ov_item);
        assert!(!lean(Settings { ov_item: false, ..s }).ov_item);
    }

    #[test]
    fn games_live_in_their_own_file() {
        let dir = std::env::temp_dir().join(format!("kairo-split-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = |id: i64| format!(r#"{{"gameId":{id},"gameCreation":{id},"participants":[{{"championId":1}}]}}"#);
        let ids = |t: &str| serde_json::from_str::<Vec<Game>>(t).unwrap().iter().map(|g| g.game_id).collect::<Vec<_>>();
        let one = format!("[{}]", game(1));
        let mut m = BTreeMap::from([("rw-games-ab_1".to_string(), one.clone()), ("rw-game".to_string(), "lol".to_string())]);
        split(&dir, &mut m);
        assert_eq!(std::fs::read_to_string(dir.join("games/ab_1.json")).unwrap(), one);
        m.insert("rw-games-ab_1".into(), format!("[{}]", game(2)));
        split(&dir, &mut m);
        assert_eq!(ids(&m["rw-games-ab_1"]), [2, 1]);
        assert_eq!(ids(&std::fs::read_to_string(dir.join("games/ab_1.json")).unwrap()), [2, 1]);
        std::fs::write(dir.join("games/ab_1.json"), "").unwrap();
        split(&dir, &mut m);
        assert_eq!(ids(&m["rw-games-ab_1"]), [2, 1]);
        assert!(dir.join("games/ab_1.json.bad").exists());
        assert_eq!(ids(&std::fs::read_to_string(dir.join("games/ab_1.json")).unwrap()), [2, 1]);
        assert_eq!(m.len(), 2);
        assert!(games_file(&dir, "rw-games-../x").is_none() && games_file(&dir, "rw-game").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_storage_values() {
        assert_eq!(decode(&[1, b'a', 0xe9]).as_deref(), Some("aé"));
        assert_eq!(decode(&[0, 0x41, 0, 0xe9, 0]).as_deref(), Some("Aé"));
        assert_eq!(decode(&[]), None);
    }

    #[test]
    fn settings_merge_defaults() {
        let s: Settings = serde_json::from_str(r#"{"autoAccept":true,"rankFilter":"all"}"#).unwrap();
        assert!(s.auto_accept && !s.auto_runes && !s.auto_spells && !s.auto_items);
        assert_eq!(s.rank_filter, "all");
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("kairo-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("store.json");
        let old = || BTreeMap::from([("a".to_string(), "ancien".to_string())]);
        assert_eq!(read_or(&path, old), old());
        std::fs::write(&path, r#"{"a":"neuf"}"#).unwrap();
        assert_eq!(read_or(&path, old)["a"], "neuf");
        assert!(!dir.join("store.json.bad").exists());
        std::fs::write(&path, r#"{"a":"ne"#).unwrap();
        assert!(read_or(&path, old).is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("store.json.bad")).unwrap(), r#"{"a":"ne"#);
        std::fs::write(&path, "x").unwrap();
        assert!(read_or(&path, old).is_empty() && std::fs::read_to_string(dir.join("store.json.1.bad")).unwrap() == "x");
        assert_eq!(std::fs::read_to_string(dir.join("store.json.bad")).unwrap(), r#"{"a":"ne"#);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod real {
    #[test]
    #[ignore]
    fn migrate_real_profile() {
        let src = std::path::Path::new(&std::env::var("LOCALAPPDATA").unwrap()).join("dev.ethone.ethra").join("EBWebView").join("Default").join("Local Storage").join("leveldb");
        let m = super::migrate(&src).expect("lecture leveldb");
        let keys: Vec<String> = m.iter().map(|(k, v)| format!("{k}={}o", v.len())).collect();
        println!("{}", keys.join("\n"));
        assert!(!m.is_empty());
    }
}
