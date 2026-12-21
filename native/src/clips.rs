use crate::{on_ui, ss, App, ClipsData};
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

pub fn status() -> (bool, bool) {
    (exe().is_some(), running())
}

pub fn open(a: &mut App) {
    a.data().set_clips(ClipsData { loading: true, ..Default::default() });
    let gen = a.gen;
    std::thread::spawn(move || {
        let (installed, on) = (exe().is_some(), running());
        on_ui(move |a| {
            if a.gen == gen {
                a.data().set_clips(ClipsData {
                    loading: false,
                    installed,
                    running: on,
                    state: ss(match (installed, on) {
                        (_, true) => "Ethone Clip est lancé : tes parties sont enregistrées.",
                        (true, false) => "Ethone Clip est installé mais fermé : rien n'est enregistré pour l'instant.",
                        _ => "Ethone Clip n'est pas installé sur ce PC.",
                    }),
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
        a.toast("Mode lecture seule : Ethone Clip n'est pas lancé");
        return true;
    }
    match exe() {
        Some(p) => match std::process::Command::new(p).args(["--page", page]).spawn() {
            Ok(_) => {
                a.toast("Ethone Clip s'ouvre");
                let gen = a.gen;
                slint::Timer::single_shot(Duration::from_secs(3), move || {
                    crate::with_app(|a| {
                        if a.gen == gen {
                            open(a);
                        }
                    });
                });
            }
            Err(e) => a.toast(format!("Impossible d'ouvrir Ethone Clip : {e}")),
        },
        None => a.toast("Ethone Clip n'est pas installé sur ce PC"),
    }
    true
}
