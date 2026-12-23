use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static FROZEN: AtomicBool = AtomicBool::new(false);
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
        Mutex::new(read_or(&file(), || {
            let src = std::env::var("KAIRO_MIGRATE_FROM").map(PathBuf::from).unwrap_or_else(|_| Path::new(&std::env::var("LOCALAPPDATA").unwrap_or_default()).join("dev.ethone.ethra").join("EBWebView").join("Default").join("Local Storage").join("leveldb"));
            let m = migrate(&src).unwrap_or_default();
            write(&m);
            m
        }))
    })
}

fn read_or(path: &Path, fresh: impl FnOnce() -> BTreeMap<String, String>) -> BTreeMap<String, String> {
    let gone = |r: &std::io::Result<Vec<u8>>| r.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    let mut read = std::fs::read(path);
    for _ in 0..10 {
        if read.is_ok() || gone(&read) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        read = std::fs::read(path);
    }
    if gone(&read) {
        return fresh();
    }
    let Ok(bytes) = read else {
        FROZEN.store(true, Ordering::SeqCst);
        return BTreeMap::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let bad = (0..).map(|i| path.with_extension(if i == 0 { "json.bad".to_string() } else { format!("json.{i}.bad") })).find(|p| !p.exists()).unwrap_or_default();
        if std::fs::copy(path, &bad).is_err() && std::fs::rename(path, &bad).is_err() {
            FROZEN.store(true, Ordering::SeqCst);
        }
        BTreeMap::new()
    })
}

fn write(m: &BTreeMap<String, String>) {
    if FROZEN.load(Ordering::SeqCst) {
        return;
    }
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join("store.json.tmp");
    if let Ok(text) = serde_json::to_string(m) {
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, file());
        }
    }
}

pub fn get(key: &str) -> Option<String> {
    map().lock().unwrap().get(key).cloned()
}

pub fn set(key: &str, value: String) {
    let mut m = map().lock().unwrap();
    m.insert(key.to_string(), value);
    write(&m);
}

pub fn remove(keys: &[String]) {
    let mut m = map().lock().unwrap();
    for k in keys {
        m.remove(k);
    }
    write(&m);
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
    pub ov_jungle: bool,
    pub ov_loading: bool,
    pub ov_tab: bool,
    pub ov_aram: bool,
    pub ov_relics: bool,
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
    pub auto_open_recap: bool,
    pub close_to_tray: bool,
    pub tilt_advice: bool,
    pub session_goal: i64,
    pub theme: String,
    pub ui_scale: i64,
    pub reduced_motion: bool,
    pub discord_rpc: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            auto_runes: false,
            auto_spells: false,
            auto_items: false,
            auto_accept: false,
            source: "auto".into(),
            ov_timers: true,
            ov_enabled: true,
            ov_alerts: true,
            ov_bench: true,
            ov_skill: true,
            ov_deaths: true,
            ov_item: true,
            ov_jungle: true,
            ov_loading: true,
            ov_tab: true,
            ov_aram: true,
            ov_relics: true,
            ov_worth: true,
            ov_alert_sec: 60,
            ov_minimap: true,
            ov_map_epic: false,
            ov_scout: true,
            ov_runes: false,
            ov_draft: false,
            ov_valo: true,
            ov_soon: false,
            ov_next_first: false,
            ov_real_sides: false,
            ov_arrows: false,
            ov_head: true,
            ov_strips: false,
            ov_snap: true,
            ov_yield: true,
            ov_bg: 85,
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
            ov_perf: ["csm", "cs", "gpm", "kp", "kda", "lvl"].map(String::from).to_vec(),
            ov_goal: "lane".into(),
            rank_filter: "emerald_plus".into(),
            jungle_route: "red".into(),
            auto_open_live: true,
            auto_open_recap: true,
            close_to_tray: false,
            tilt_advice: true,
            session_goal: 0,
            theme: "dark".into(),
            ui_scale: 100,
            reduced_motion: false,
            discord_rpc: false,
        }
    }
}

pub fn settings() -> Settings {
    load("rw-settings").unwrap_or_default()
}

pub fn save_settings(s: &Settings) {
    save("rw-settings", s);
}

#[cfg(test)]
mod tests {
    use super::*;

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
