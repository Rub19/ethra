use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use windows::core::HSTRING;
use windows::Win32::Media::Speech::{ISpVoice, SpVoice};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

static SAID: Mutex<Vec<(String, i64)>> = Mutex::new(vec![]);

fn speaker() -> &'static Sender<String> {
    static TALK: OnceLock<Sender<String>> = OnceLock::new();
    TALK.get_or_init(|| {
        let (tx, rx) = channel::<String>();
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(voice) = CoCreateInstance::<_, ISpVoice>(&SpVoice, None, CLSCTX_ALL) else { return };
            while let Ok(text) = rx.recv() {
                let _ = voice.Speak(&HSTRING::from(text), 0, None);
            }
        });
        tx
    })
}

fn due(said: &mut Vec<(String, i64)>, timers: &[(String, f64)], t: f64, before: f64) -> Vec<String> {
    said.retain(|x| x.1 as f64 > t - 60.0 && (x.1 as f64) < t + 600.0);
    let mut out = vec![];
    for (name, at) in timers {
        let left = at - t;
        if left <= 0.0 || left > before || name.starts_with("Inhib") || said.iter().any(|x| x.0 == *name && (x.1 as f64 - at).abs() < 20.0) {
            continue;
        }
        said.push((name.clone(), *at as i64));
        out.push(tf!("{name} dans {} secondes", "{name} in {} seconds", left.ceil()));
    }
    out
}

pub fn objectives(timers: &[(String, f64)], t: f64, before: f64) {
    let list = due(&mut SAID.lock().unwrap(), timers, t, before);
    if std::env::var("KAIRO_OFFSCREEN").is_ok() {
        return;
    }
    list.into_iter().for_each(|x| {
        let _ = speaker().send(x);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_objective_is_said_once() {
        let mut said = vec![];
        let timers = [("Dragon".to_string(), 300.0), ("Nashor".to_string(), 1200.0), ("Inhib top bleu".to_string(), 290.0)];
        assert!(due(&mut said, &timers, 200.0, 30.0).is_empty());
        assert_eq!(due(&mut said, &timers, 270.5, 30.0), ["Dragon dans 30 secondes"]);
        assert!(due(&mut said, &timers, 271.5, 30.0).is_empty());
        assert_eq!(due(&mut said, &[("Dragon".to_string(), 700.0)], 680.0, 30.0), ["Dragon dans 20 secondes"]);
        assert_eq!(due(&mut vec![], &timers, 280.0, 30.0).len(), 1);
    }
}
