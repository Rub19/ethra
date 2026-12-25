use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::sync::{Mutex, OnceLock};

#[derive(Clone)]
struct Lcu {
    port: String,
    token: String,
}

#[derive(Clone)]
struct Valo {
    port: String,
    password: String,
    region: String,
    shard: String,
    version: String,
}

pub struct Net {
    pub http: reqwest::Client,
    pub web: reqwest::Client,
    lcu: Mutex<Option<Lcu>>,
    valo: Mutex<Option<Valo>>,
}

const VALO_PLATFORM: &str = "ew0KCSJwbGF0Zm9ybVR5cGUiOiAiUEMiLA0KCSJwbGF0Zm9ybU9TIjogIldpbmRvd3MiLA0KCSJwbGF0Zm9ybU9TVmVyc2lvbiI6ICIxMC4wLjE5MDQyLjEuMjU2LjY0Yml0IiwNCgkicGxhdGZvcm1DaGlwc2V0IjogIlVua25vd24iDQp9";
const NO_WINDOW: u32 = 0x0800_0000;

pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(|| Net {
        http: reqwest::Client::builder().danger_accept_invalid_certs(true).user_agent("Kairo").connect_timeout(std::time::Duration::from_secs(6)).read_timeout(std::time::Duration::from_secs(20)).build().unwrap(),
        web: reqwest::Client::builder().user_agent("Kairo").connect_timeout(std::time::Duration::from_secs(6)).timeout(std::time::Duration::from_secs(20)).build().unwrap(),
        lcu: Mutex::new(None),
        valo: Mutex::new(None),
    })
}

pub fn readonly() -> bool {
    std::env::var("KAIRO_READONLY").is_ok()
}

fn find_process(hit: impl Fn(&str, u32) -> bool) -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            if hit(&name, e.th32ProcessID) {
                found = Some(name);
                break;
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        found
    }
}

pub fn process_names() -> Vec<String> {
    let list = std::cell::RefCell::new(vec![]);
    find_process(|n, _| {
        list.borrow_mut().push(n.to_string());
        false
    });
    list.into_inner()
}

pub fn process_running(name: &str) -> bool {
    find_process(|n, _| n.eq_ignore_ascii_case(name)).is_some()
}

pub fn process_name(pid: u32) -> Option<String> {
    find_process(|_, p| p == pid)
}

fn find_lcu() -> Option<Lcu> {
    if !process_running("LeagueClientUx.exe") {
        return None;
    }
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_Process -Filter \"name='LeagueClientUx.exe'\").CommandLine"])
        .creation_flags(NO_WINDOW)
        .output()
        .ok()?;
    let cmd = String::from_utf8_lossy(&out.stdout).to_string();
    let arg = |k: &str| {
        cmd.split(&format!("--{k}="))
            .nth(1)
            .map(|r| r.split(['"', ' ']).next().unwrap_or("").to_string())
            .filter(|s| !s.is_empty())
    };
    Some(Lcu { port: arg("app-port")?, token: arg("remoting-auth-token")? })
}

fn find_valo_files() -> Option<(String, String, String, String)> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    let lock = std::fs::read_to_string(format!("{base}\\Riot Games\\Riot Client\\Config\\lockfile")).ok()?;
    let p: Vec<&str> = lock.trim().split(':').collect();
    let log = String::from_utf8_lossy(&std::fs::read(format!("{base}\\VALORANT\\Saved\\Logs\\ShooterGame.log")).ok()?).into_owned();
    let glz = log.split("https://glz-").nth(1)?;
    let region = glz.split('-').next()?.to_string();
    let shard = glz.split('.').nth(1)?.to_string();
    Some((p.get(2)?.to_string(), p.get(3)?.to_string(), region, shard))
}

async fn read(res: reqwest::Response) -> Result<Value, String> {
    let status = res.status();
    let text = res.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("{status} {text}"));
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn fake(key: &str) -> Option<Result<Value, String>> {
    let path = std::env::var("KAIRO_FAKE").ok()?;
    static DATA: OnceLock<Value> = OnceLock::new();
    let d = DATA.get_or_init(|| std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null));
    Some(d.get(key).cloned().ok_or_else(|| format!("404 {key}")))
}

pub async fn lcu(method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    if method != "GET" && readonly() {
        return Err("LECTURE_SEULE".into());
    }
    if let Some(r) = fake(&format!("lcu:{path}")) {
        return r;
    }
    let n = net();
    let cached = n.lcu.lock().unwrap().clone();
    let l = match cached {
        Some(l) => l,
        None => {
            let l = tokio::task::spawn_blocking(find_lcu).await.ok().flatten().ok_or("LCU_CLOSED")?;
            *n.lcu.lock().unwrap() = Some(l.clone());
            l
        }
    };
    let m = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
    let mut req = n.http.request(m, format!("https://127.0.0.1:{}{}", l.port, path)).basic_auth("riot", Some(&l.token));
    if let Some(b) = body {
        req = req.json(&b);
    }
    match req.send().await {
        Ok(res) => read(res).await,
        Err(e) => {
            *n.lcu.lock().unwrap() = None;
            Err(e.to_string())
        }
    }
}

const KEEP_LCU: [&str; 9] = ["/lol-inventory/v2/inventory/", "/lol-catalog/v1/items/", "/lol-summoner/v1/current-summoner", "/lol-summoner/v2/summoners/puuid/", "/lol-ranked/v1/ranked-stats/", "/lol-match-history/v1/", "/lol-champion-mastery/v1/", "/lol-game-queues/v1/queues", "/lol-champions/v1/inventories/"];
const KEEP_VALO: [&str; 7] = ["pd:/store/v1/entitlements/", "session:", "pd:/match-history/", "pd:/mmr/", "pd:/match-details/", "pd:/name-service/", "shared:/content-service/"];

pub async fn get(path: &str) -> Result<Value, String> {
    let r = lcu("GET", path, None).await;
    if KEEP_LCU.iter().any(|k| path.starts_with(k)) {
        if r.is_err() && !faked() {
            if let Some(v) = crate::public::lol(path).await {
                return Ok(v);
            }
        }
        return last_known(format!("lcu:{path}"), r).await;
    }
    r
}

pub fn faked() -> bool {
    std::env::var("KAIRO_FAKE").is_ok()
}

pub fn known_json(key: &str) -> Option<Value> {
    if faked() {
        return None;
    }
    disk_json(key)
}

pub fn disk_json(key: &str) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(crate::images::disk(key)).ok()?).ok()
}

async fn last_known(key: String, r: Result<Value, String>) -> Result<Value, String> {
    if faked() {
        return r;
    }
    let path = crate::images::disk(&key);
    match r {
        Ok(v) => {
            let copy = v.clone();
            tokio::task::spawn_blocking(move || write_json(&path, &copy));
            Ok(v)
        }
        Err(e) if !e.starts_with(|c: char| c.is_ascii_digit()) => tokio::task::spawn_blocking(move || std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok())).await.ok().flatten().ok_or(e),
        Err(e) => Err(e),
    }
}

pub fn write_json(path: &std::path::Path, v: &Value) {
    let _ = path.parent().map(std::fs::create_dir_all);
    let id: String = format!("{:?}", std::thread::current().id()).chars().filter(|c| c.is_ascii_digit()).collect();
    let tmp = path.with_extension(format!("tmp{id}"));
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

pub async fn live(path: &str) -> Result<Value, String> {
    let res = net().http.get(format!("https://127.0.0.1:2999/liveclientdata/{path}")).send().await.map_err(|e| e.to_string())?;
    read(res).await
}

pub async fn opgg(tool: &str, args: &Value) -> Result<String, String> {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}});
    let res = net()
        .http
        .post("https://mcp-api.op.gg/mcp")
        .header("Accept", "application/json, text/event-stream")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v = read(res).await?;
    let text = v["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
    if v.get("error").is_some() || v["result"]["isError"] == true || text.is_empty() {
        return Err(format!("OPGG {}", if text.is_empty() { v.to_string() } else { text }));
    }
    Ok(text)
}

pub async fn json_now(url: String) -> Result<Value, String> {
    read(net().http.get(url).send().await.map_err(|e| e.to_string())?).await
}

pub async fn json_url(url: &str) -> Result<Value, String> {
    if url.ends_with("/v1/version") || url.contains("cdragon/tft") {
        return json_now(url.to_string()).await;
    }
    cached(&format!("json:{url}"), json_now(url.to_string())).await
}

const FRESH: u64 = 6 * 3600;
const STALE: u64 = 14 * 86400;

pub async fn cached<F>(key: &str, fetch: F) -> Result<Value, String>
where
    F: std::future::Future<Output = Result<Value, String>> + Send + 'static,
{
    let path = crate::images::disk(key);
    let read = {
        let path = path.clone();
        move || {
            let age = std::fs::metadata(&path).ok()?.modified().ok()?.elapsed().unwrap_or_default().as_secs();
            Some((age, serde_json::from_slice::<Value>(&std::fs::read(&path).ok()?).ok()?))
        }
    };
    let old = tokio::task::spawn_blocking(read).await.ok().flatten();
    let load = async move {
        let v = fetch.await?;
        if !v.is_null() {
            write_json(&path, &v);
        }
        Ok(v)
    };
    match old {
        Some((age, v)) if age < FRESH => Ok(v),
        Some((age, v)) if age < STALE => {
            tokio::spawn(load);
            Ok(v)
        }
        Some((_, v)) => load.await.or(Ok(v)),
        None => load.await,
    }
}

static VALO_DOWN: Mutex<Option<std::time::Instant>> = Mutex::new(None);

async fn valo_conn() -> Result<Valo, String> {
    let n = net();
    if let Some(v) = n.valo.lock().unwrap().clone() {
        return Ok(v);
    }
    let (port, password, region, shard) = tokio::task::spawn_blocking(find_valo_files).await.ok().flatten().ok_or("VALO_CLOSED")?;
    let version = valo_version().await?;
    let v = Valo { port, password, region, shard, version };
    *n.valo.lock().unwrap() = Some(v.clone());
    Ok(v)
}

pub async fn valo(host: &str, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let key = format!("{host}:{path}");
    if !KEEP_VALO.iter().any(|k| key.starts_with(k)) {
        return valo_now(host, method, path, body).await;
    }
    let key = format!("valo:{key}:{}", body.as_ref().map(Value::to_string).unwrap_or_default());
    let r = valo_now(host, method, path, body.clone()).await;
    if r.is_err() && !faked() {
        if let Some(v) = crate::public::valo(host, path, body.as_ref()).await {
            return Ok(v);
        }
    }
    last_known(key, r).await
}

async fn valo_now(host: &str, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    if method != "GET" && !path.starts_with("/name-service/") && !path.starts_with("/store/v3/storefront/") && readonly() {
        return Err("LECTURE_SEULE".into());
    }
    if let Some(r) = fake(&format!("valo:{host}:{path}")) {
        return r;
    }
    let n = net();
    let m = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
    let (v, ent) = match valo_local().await {
        Ok((v, _)) if host == "local" => {
            let mut req = n.http.request(m, format!("https://127.0.0.1:{}{path}", v.port)).basic_auth("riot", Some(&v.password));
            if let Some(b) = body {
                req = req.json(&b);
            }
            return read(req.send().await.map_err(|e| e.to_string())?).await;
        }
        Ok(x) => x,
        Err(e) if host == "local" => return Err(e),
        Err(_) => {
            let s = crate::riot_web::session().await?;
            let version = valo_version().await?;
            let v = Valo { port: String::new(), password: String::new(), shard: crate::riot_web::shard_of(&s.account.region).into(), region: s.account.region, version };
            (v, json!({"accessToken": s.access, "token": s.entitlements, "subject": s.account.puuid}))
        }
    };
    if host == "session" {
        return Ok(json!({"puuid": ent["subject"], "region": v.region, "shard": v.shard}));
    }
    let base = match host {
        "pd" => format!("https://pd.{}.a.pvp.net", v.shard),
        "glz" => format!("https://glz-{}-1.{}.a.pvp.net", v.region, v.shard),
        "shared" => format!("https://shared.{}.a.pvp.net", v.shard),
        h => return Err(format!("host inconnu {h}")),
    };
    let mut req = n
        .web
        .request(m, format!("{base}{path}"))
        .bearer_auth(ent["accessToken"].as_str().unwrap_or_default())
        .header("X-Riot-Entitlements-JWT", ent["token"].as_str().unwrap_or_default())
        .header("X-Riot-ClientVersion", &v.version)
        .header("X-Riot-ClientPlatform", VALO_PLATFORM);
    if let Some(b) = body {
        req = req.json(&b);
    }
    let r = read(req.send().await.map_err(|e| e.to_string())?).await;
    if v.port.is_empty() && r.as_ref().is_err_and(|e| e.starts_with("401") || e.contains("BAD_CLAIMS")) {
        crate::riot_web::expire();
    }
    r
}

async fn valo_version() -> Result<String, String> {
    let ver = json_url("https://valorant-api.com/v1/version").await?;
    Ok(ver["data"]["riotClientVersion"].as_str().unwrap_or_default().to_string())
}

async fn valo_local() -> Result<(Valo, Value), String> {
    if VALO_DOWN.lock().unwrap().is_some_and(|t| t.elapsed().as_secs() < 5) {
        return Err("VALO_CLOSED".into());
    }
    let n = net();
    let v = valo_conn().await?;
    match n.http.get(format!("https://127.0.0.1:{}/entitlements/v1/token", v.port)).basic_auth("riot", Some(&v.password)).send().await {
        Ok(r) => Ok((v, read(r).await?)),
        Err(e) => {
            *n.valo.lock().unwrap() = None;
            *VALO_DOWN.lock().unwrap() = Some(std::time::Instant::now());
            Err(format!("VALO_CLOSED {e}"))
        }
    }
}

pub fn game_icon(game: &str) -> Option<Vec<u8>> {
    let id = match game {
        "lol" => "league_of_legends",
        "tft" => "teamfighttactics",
        _ => return None,
    };
    let base = std::env::var("PROGRAMDATA").unwrap_or_else(|_| "C:/ProgramData".into());
    std::fs::read(std::path::Path::new(&base).join("Riot Games").join("Metadata").join(format!("{id}.live")).join(format!("{id}.live.ico"))).ok()
}

fn allowed(url: &str) -> bool {
    ["https://github.com/Rub19/kairo", "https://www.gamerpower.com/", "https://store.steampowered.com/news/", "https://steamcommunity.com/dev/apikey", "https://dash.fortnite-api.com/account", "https://apexlegendsapi.com/auth"].iter().any(|p| url.starts_with(p)) && url.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~:/?=#".contains(&b)) && !url.contains("..")
}

pub fn open_url(url: &str) -> Result<(), String> {
    if !allowed(url) {
        return Err(tr!("lien refusé", "link refused").into());
    }
    std::process::Command::new("cmd").args(["/C", "start", "", url]).creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| e.to_string())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_and_plain_links_open() {
        assert!(allowed("https://github.com/Rub19/kairo/releases/latest"));
        assert!(allowed("https://store.steampowered.com/news/app/730/view/123456"));
        assert!(!allowed("https://github.com/Rub19/kairo&calc"));
        assert!(!allowed("https://store.steampowered.com/news/app/730|calc"));
        assert!(!allowed("https://github.com/Rub19/kairo/%PATH%") && !allowed("https://github.com/Rub19/kairo/ \"x\""));
        assert!(allowed("https://dash.fortnite-api.com/account") && !allowed("https://steamcommunity.com/id/x"));
        assert!(!allowed("https://exemple.fr/") && !allowed("https://github.com/Rub19/kairo/../../x/y"));
    }

    #[test]
    fn cache_answers_without_network() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let key = format!("test:{}", std::process::id());
            let p = crate::images::disk(&key);
            assert!(cached(&key, async { Err("hors ligne".into()) }).await.is_err());
            assert_eq!(cached(&key, async { Ok(json!(1)) }).await, Ok(json!(1)));
            assert_eq!(cached(&key, async { Err("hors ligne".into()) }).await, Ok(json!(1)));
            let old = std::time::SystemTime::now() - std::time::Duration::from_secs(STALE + 60);
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(old).unwrap();
            assert_eq!(cached(&key, async { Err("hors ligne".into()) }).await, Ok(json!(1)));
            assert_eq!(cached(&key, async { Ok(json!(2)) }).await, Ok(json!(2)));
            let _ = std::fs::remove_file(p);
            let k = format!("{key}:connu");
            assert_eq!(last_known(k.clone(), Ok(json!(7))).await, Ok(json!(7)));
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            assert_eq!(last_known(k.clone(), Err("LCU_CLOSED".into())).await, Ok(json!(7)));
            assert!(last_known(k.clone(), Err("404 absent".into())).await.is_err());
            let _ = std::fs::remove_file(crate::images::disk(&k));
        });
    }
}
