use crate::{on_ui, ss, App, ClipsData};
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

const PORT: u16 = 47_811;

fn exe() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("EthoneStudio").join("apps").join("clip").join("clip.exe");
    p.exists().then_some(p)
}

fn running() -> bool {
    TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)), Duration::from_millis(250)).is_ok()
}

fn agent() -> Option<serde_json::Value> {
    let mut t = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)), Duration::from_millis(250)).ok()?;
    t.set_read_timeout(Some(Duration::from_millis(600))).ok()?;
    t.write_all(b"STATUS\n").ok()?;
    let mut line = String::new();
    BufReader::new(t).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

pub fn last_clip(v: &serde_json::Value) -> String {
    v["last_clip"].as_str().and_then(|p| std::path::Path::new(p).file_stem()).map(|x| x.to_string_lossy().into_owned()).unwrap_or_default()
}

fn sentence(installed: bool, on: bool, mode: &str) -> &'static str {
    match (installed, on, mode) {
        (_, true, "erreur") => tr!("Ethone Clip est lancé, mais son enregistreur est en erreur : ouvre-le pour voir pourquoi.", "Ethone Clip is running, but its recorder has an error: open it to see why."),
        (_, true, "pause") => tr!("Ethone Clip est en pause : rien n'est enregistré pour l'instant.", "Ethone Clip is paused: nothing is being recorded right now."),
        (_, true, _) => tr!("Ethone Clip est lancé : tes parties sont enregistrées.", "Ethone Clip is running: your games are recorded."),
        (true, false, _) => tr!("Ethone Clip est installé mais fermé : rien n'est enregistré pour l'instant.", "Ethone Clip is installed but closed: nothing is being recorded right now."),
        _ => tr!("Ethone Clip n'est pas installé sur ce PC.", "Ethone Clip isn't installed on this PC."),
    }
}

pub fn status() -> (bool, bool) {
    (exe().is_some(), running())
}

pub fn open(a: &mut App) {
    a.data().set_clips(ClipsData { loading: true, ..Default::default() });
    let gen = a.gen;
    std::thread::spawn(move || {
        let (installed, st) = (exe().is_some(), agent());
        let on = st.is_some() || running();
        let mode = st.as_ref().and_then(|v| v["state"].as_str()).unwrap_or_default().to_string();
        let last = st.as_ref().map(last_clip).unwrap_or_default();
        let session = st.as_ref().and_then(|v| v["clips_session"].as_i64()).unwrap_or(0) as i32;
        on_ui(move |a| {
            if a.gen == gen {
                a.data().set_clips(ClipsData {
                    loading: false,
                    installed,
                    running: on,
                    last: ss(last),
                    session,
                    state: ss(sentence(installed, on, &mode)),
                    alert: ["erreur", "pause"].contains(&mode.as_str()),
                });
            }
        });
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some(page) = key.strip_prefix("clip-open").map(|p| p.strip_prefix(':').unwrap_or("clips")) else {
        return false;
    };
    if std::env::var("KAIRO_READONLY").is_ok() {
        a.toast(tr!("Mode lecture seule : Ethone Clip n'est pas lancé", "Read-only mode: Ethone Clip was not started"));
        return true;
    }
    match exe() {
        Some(p) => match std::process::Command::new(p).args(["--page", page]).spawn() {
            Ok(_) => {
                a.toast(tr!("Ethone Clip s'ouvre", "Ethone Clip is opening"));
                let gen = a.gen;
                slint::Timer::single_shot(Duration::from_secs(3), move || {
                    crate::with_app(|a| {
                        if a.gen == gen {
                            open(a);
                        }
                    });
                });
            }
            Err(e) => a.toast(tf!("Impossible d'ouvrir Ethone Clip : {e}", "Can't open Ethone Clip: {e}")),
        },
        None => a.toast(tr!("Ethone Clip n'est pas installé sur ce PC", "Ethone Clip isn't installed on this PC")),
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn last_clip_is_the_file_name() {
        let v = serde_json::json!({ "last_clip": "C:\\Videos\\Ethone Clip\\Ranked 2026-12-20 Kill.mp4" });
        assert_eq!(super::last_clip(&v), "Ranked 2026-12-20 Kill");
        assert_eq!(super::last_clip(&serde_json::json!({ "last_clip": null })), "");
        assert!(super::sentence(true, true, "erreur").contains("en erreur"));
        assert!(super::sentence(true, true, "veille").contains("sont enregistrées"));
    }
}
