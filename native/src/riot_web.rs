use crate::store::data_dir;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const AUTHORIZE: &str = "https://auth.riotgames.com/authorize?redirect_uri=https%3A%2F%2Fplayvalorant.com%2Fopt_in&client_id=play-valorant-web-prod&response_type=token%20id_token&nonce=1&scope=account%20openid";
const FLAG: &str = "--riot-login";
const RETRY: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Account {
    pub puuid: String,
    pub name: String,
    pub tag: String,
    pub region: String,
}

#[derive(Clone)]
pub struct Session {
    pub access: String,
    pub entitlements: String,
    pub account: Account,
    until: Instant,
}

#[derive(Debug, PartialEq)]
struct Tokens {
    access: String,
    id: String,
    lasts: u64,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static FAILED: Mutex<Option<Instant>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
static CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);

fn file() -> PathBuf {
    data_dir().join("riot-account.json")
}

fn web_dir() -> PathBuf {
    data_dir().join("riot-web")
}

pub fn account() -> Option<Account> {
    serde_json::from_slice(&std::fs::read(file()).ok()?).ok()
}

pub fn shard_of(region: &str) -> &str {
    match region {
        "latam" | "br" => "na",
        r => r,
    }
}

fn tokens_of(url: &str) -> Option<Tokens> {
    let url: reqwest::Url = url.parse().ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https" || (host != "playvalorant.com" && !host.ends_with(".playvalorant.com")) {
        return None;
    }
    let get = |k: &str| url.fragment()?.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1.to_string());
    Some(Tokens { access: get("access_token")?, id: get("id_token")?, lasts: get("expires_in").and_then(|x| x.parse().ok()).unwrap_or(3600) })
}

async fn ask(req: reqwest::RequestBuilder) -> Result<Value, String> {
    let res = req.send().await.map_err(|e| e.without_url().to_string())?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("{status}"));
    }
    res.json().await.map_err(|_| tr!("réponse illisible", "unreadable response").to_string())
}

async fn complete(t: Tokens) -> Result<Session, String> {
    let http = &crate::net::net().web;
    let ent = ask(http.post("https://entitlements.auth.riotgames.com/api/token/v1").bearer_auth(&t.access).json(&json!({}))).await?;
    let info = ask(http.get("https://auth.riotgames.com/userinfo").bearer_auth(&t.access)).await?;
    let geo = ask(http.put("https://riot-geo.pas.si.riotgames.com/pas/v1/product/valorant").bearer_auth(&t.access).json(&json!({"id_token": t.id}))).await?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let account = Account { puuid: text(&info["sub"]), name: text(&info["acct"]["game_name"]), tag: text(&info["acct"]["tag_line"]), region: text(&geo["affinities"]["live"]) };
    let entitlements = text(&ent["entitlements_token"]);
    if account.puuid.is_empty() || account.region.is_empty() || entitlements.is_empty() {
        return Err(tr!("Riot n'a pas renvoyé ton compte", "Riot didn't return your account").into());
    }
    crate::net::write_json(&file(), &serde_json::to_value(&account).unwrap_or_default());
    let s = Session { access: t.access, entitlements, account, until: Instant::now() + Duration::from_secs(t.lasts.saturating_sub(60)) };
    *SESSION.lock().unwrap() = Some(s.clone());
    *FAILED.lock().unwrap() = None;
    Ok(s)
}

fn window(visible: bool) -> Result<Tokens, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new(exe)
        .arg(FLAG)
        .arg(web_dir())
        .arg(if visible { "1" } else { "0" })
        .stdout(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| e.to_string())?;
    let out = child.stdout.take().ok_or(tr!("fenêtre fermée", "window closed"))?;
    *CHILD.lock().unwrap() = Some(child);
    let found = std::io::BufReader::new(out).lines().map_while(Result::ok).find_map(|l| tokens_of(&l));
    stop();
    found.ok_or_else(|| "CONNEXION_ANNULEE".to_string())
}

fn stop() {
    if let Some(mut c) = CHILD.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

async fn open(visible: bool) -> Result<Session, String> {
    if OPEN.swap(true, Ordering::SeqCst) {
        return Err("CONNEXION_EN_COURS".into());
    }
    let wait = tokio::task::spawn_blocking(move || window(visible));
    let got = if visible {
        wait.await.map_err(|e| e.to_string()).and_then(|r| r)
    } else {
        tokio::select! {
            r = wait => r.map_err(|e| e.to_string()).and_then(|r| r),
            _ = tokio::time::sleep(Duration::from_secs(20)) => { stop(); Err("RIOT_EXPIRE".into()) }
        }
    };
    OPEN.store(false, Ordering::SeqCst);
    complete(got?).await
}

pub async fn login() -> Result<Account, String> {
    open(true).await.map(|s| s.account)
}

pub async fn session() -> Result<Session, String> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let fresh = || SESSION.lock().unwrap().clone().filter(|s| s.until > Instant::now());
    if let Some(s) = fresh() {
        return Ok(s);
    }
    if account().is_none() || crate::offscreen() {
        return Err("VALO_CLOSED".into());
    }
    let _turn = TURN.lock().await;
    if let Some(s) = fresh() {
        return Ok(s);
    }
    if FAILED.lock().unwrap().is_some_and(|t| t.elapsed() < RETRY) {
        return Err("RIOT_EXPIRE".into());
    }
    let r = open(false).await;
    if r.is_err() {
        *FAILED.lock().unwrap() = Some(Instant::now());
    }
    r
}

pub fn expire() {
    *SESSION.lock().unwrap() = None;
}

pub fn logout() -> Result<(), String> {
    stop();
    expire();
    let _ = std::fs::remove_file(file());
    match std::fs::remove_dir_all(web_dir()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub fn child() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some(FLAG) {
        return false;
    }
    run(args.get(2).cloned().unwrap_or_default().into(), args.get(3).map(String::as_str) != Some("0"));
    true
}

fn run(dir: PathBuf, visible: bool) {
    launch(tr!("Kairo, connexion à Riot", "Kairo, sign in to Riot"), (480.0, 740.0), dir, visible, None);
}

pub fn view(title: &str, size: (f64, f64), dir: PathBuf, html: String) {
    launch(title, size, dir, true, Some(html));
}

fn launch(title: &str, size: (f64, f64), dir: PathBuf, visible: bool, html: Option<String>) {
    use slint::winit_030::winit::application::ApplicationHandler;
    use slint::winit_030::winit::dpi::LogicalSize;
    use slint::winit_030::winit::event::WindowEvent;
    use slint::winit_030::winit::event_loop::{ActiveEventLoop, EventLoop};
    use slint::winit_030::winit::window::{Window, WindowId};

    struct Login {
        title: String,
        size: (f64, f64),
        html: Option<String>,
        visible: bool,
        web: wry::WebContext,
        view: Option<wry::WebView>,
        window: Option<Window>,
    }

    impl ApplicationHandler for Login {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            if self.window.is_some() {
                return;
            }
            let look = Window::default_attributes().with_title(self.title.clone()).with_inner_size(LogicalSize::new(self.size.0, self.size.1)).with_theme(Some(slint::winit_030::winit::window::Theme::Dark)).with_visible(self.visible);
            let Ok(window) = el.create_window(look) else { return el.exit() };
            let page = self.html.is_some();
            let view = wry::WebViewBuilder::new_with_web_context(&mut self.web);
            let view = match self.html.take() {
                Some(html) => view.with_html(html),
                None => view.with_url(AUTHORIZE),
            };
            let view = view
                .with_navigation_handler(move |url: String| {
                    if page {
                        return !url.starts_with("http");
                    }
                    if tokens_of(&url).is_some() {
                        let mut out = std::io::stdout();
                        let _ = writeln!(out, "{url}");
                        let _ = out.flush();
                        return false;
                    }
                    url.starts_with("https://")
                })
                .build(&window);
            match view {
                Ok(v) => {
                    self.view = Some(v);
                    self.window = Some(window);
                }
                Err(_) => el.exit(),
            }
        }

        fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
            match e {
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::Resized(s) => {
                    if let Some(v) = &self.view {
                        let _ = v.set_bounds(wry::Rect { position: wry::dpi::PhysicalPosition::new(0, 0).into(), size: wry::dpi::PhysicalSize::new(s.width, s.height).into() });
                    }
                }
                _ => {}
            }
        }
    }

    let Ok(el) = EventLoop::new() else { return };
    let _ = el.run_app(&mut Login { title: title.to_string(), size, html, visible, web: wry::WebContext::new(Some(dir)), view: None, window: None });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_riot_can_hand_tokens() {
        let good = "https://playvalorant.com/opt_in#access_token=a&id_token=b&expires_in=60";
        assert_eq!(tokens_of(good), Some(Tokens { access: "a".into(), id: "b".into(), lasts: 60 }));
        assert!(tokens_of("https://playvalorant.com.exemple.fr/#access_token=a&id_token=b").is_none());
        assert!(tokens_of("http://playvalorant.com/#access_token=a&id_token=b").is_none());
        assert!(tokens_of("https://playvalorant.com/#error=x").is_none());
        assert_eq!((shard_of("br"), shard_of("eu")), ("na", "eu"));
    }
}
