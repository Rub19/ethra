use crate::lang::Tr;
use crate::page_profile::copy_text;
use crate::{ms, opt, ss, store, App};
use crate::{SensiAim, SensiData, SensiGame};
use serde::{Deserialize, Serialize};

const SENS: &str = "rw-valo-sensi";
const CROSS: &str = "rw-valo-viseurs";
const GAMES: [(&str, &str, f64); 3] = [("valo", "VALORANT", 0.07), ("cs2", "CS2", 0.022), ("apex", "Apex Legends", 0.022)];
const MAX_CODE: usize = 600;
const MAX_NAME: usize = 40;
const HOW: Tr = Tr("Dans VALORANT, le code se copie et se colle depuis Paramètres, puis Viseur.", "In VALORANT, copy and paste the code from Settings, then Crosshair.");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Sensi {
    pub game: String,
    pub sens: String,
    pub dpi: String,
}

impl Default for Sensi {
    fn default() -> Self {
        Sensi { game: "valo".into(), sens: String::new(), dpi: String::new() }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Crosshair {
    pub name: String,
    pub code: String,
}

pub fn yaw(game: &str) -> f64 {
    GAMES.iter().find(|g| g.0 == game).unwrap_or(&GAMES[0]).2
}

pub fn convert(sens: f64, from: &str, to: &str) -> f64 {
    sens * yaw(from) / yaw(to)
}

pub fn cm360(sens: f64, dpi: f64, game: &str) -> f64 {
    360.0 / (dpi * sens * yaw(game)) * 2.54
}

pub fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0 && *x <= 100_000.0)
}

pub fn short(x: f64, digits: usize) -> String {
    let t = format!("{x:.digits$}");
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
}

pub fn clean_code(raw: &str) -> Option<String> {
    let code: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let code = code.trim_end_matches(';');
    let fine = code.starts_with("0;") && code.len() <= MAX_CODE && code.split(';').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'));
    fine.then(|| code.to_string())
}

#[derive(Debug, PartialEq)]
pub enum Refus {
    Code,
    Double(String),
}

pub fn add(list: &mut Vec<Crosshair>, name: &str, raw: &str) -> Result<String, Refus> {
    let code = clean_code(raw).ok_or(Refus::Code)?;
    if let Some(x) = list.iter().find(|x| x.code == code) {
        return Err(Refus::Double(x.name.clone()));
    }
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    let name = if name.is_empty() { (1..).map(|n| tf!("Viseur {n}", "Crosshair {n}")).find(|n| list.iter().all(|x| x.name != *n)).unwrap_or_default() } else { name };
    list.insert(0, Crosshair { name: name.clone(), code });
    Ok(name)
}

fn mine() -> Sensi {
    store::load(SENS).unwrap_or_default()
}

fn aims() -> Vec<Crosshair> {
    store::load(CROSS).unwrap_or_default()
}

pub fn open(a: &mut App) {
    let s = mine();
    let d = a.data();
    d.set_sensi_sens(ss(&s.sens));
    d.set_sensi_dpi(ss(&s.dpi));
    a.sensi_drop = None;
    render(a);
}

pub fn render(a: &App) {
    let s = mine();
    let (sens, dpi) = (number(&s.sens), number(&s.dpi));
    let shown = |x: f64, n: usize| crate::lang::dec(short(x, n));
    let games = GAMES
        .iter()
        .map(|g| {
            let v = sens.map(|x| convert(x, &s.game, g.0));
            SensiGame {
                name: ss(g.1),
                value: ss(v.map(|x| shown(x, 3)).unwrap_or_else(|| "–".into())),
                sub: ss(v.zip(dpi).map(|(x, d)| format!("eDPI {}", shown(x * d, 1))).unwrap_or_default()),
                key: ss(if v.is_some() { format!("sensi-copy:{}", g.0) } else { String::new() }),
                on: g.0 == s.game,
            }
        })
        .collect();
    let cm = sens.zip(dpi).map(|(x, d)| cm360(x, d, &s.game));
    let wrong = |text: &str, n: Option<f64>| !text.trim().is_empty() && n.is_none();
    a.data().set_sensi(SensiData {
        from: ms(GAMES.iter().map(|g| opt(format!("sensi-game:{}", g.0), g.1, g.0 == s.game)).collect()),
        games: ms(games),
        cm: ss(cm.map(|x| format!("{} cm", shown(x, 1))).unwrap_or_else(|| "–".into())),
        inch: ss(cm.map(|x| tf!("{} pouces", "{} inches", shown(x / 2.54, 1))).unwrap_or_default()),
        note: ss(if wrong(&s.sens, sens) || wrong(&s.dpi, dpi) {
            tr!("Écris un nombre plus grand que zéro, par exemple 0,35.", "Type a number above zero, for example 0.35.")
        } else if sens.is_none() {
            tr!("Écris ta sensibilité pour voir les autres.", "Type your sensitivity to see the others.")
        } else if dpi.is_none() {
            tr!("Ajoute le DPI de ta souris pour voir l'eDPI et la distance.", "Add your mouse DPI to see the eDPI and the distance.")
        } else {
            ""
        }),
        aims: ms(aims()
            .iter()
            .enumerate()
            .map(|(i, x)| SensiAim { name: ss(&x.name), code: ss(&x.code), copy: ss(format!("viseur-copy:{i}")), drop: ss(format!("viseur-drop:{i}")), armed: a.sensi_drop == Some(i) })
            .collect()),
        how: ss(HOW),
    });
}

fn edit(a: &App, f: impl FnOnce(&mut Sensi)) {
    let mut s = mine();
    f(&mut s);
    if let Ok(text) = serde_json::to_string(&s) {
        store::set_later(SENS, text);
    }
    render(a);
}

fn keep(a: &mut App) {
    let d = a.data();
    let (name, code) = (d.get_viseur_name(), d.get_viseur_code());
    let mut list = aims();
    match add(&mut list, &name, &code) {
        Ok(name) => {
            store::save(CROSS, &list);
            d.set_viseur_name(ss(""));
            d.set_viseur_code(ss(""));
            a.sensi_drop = None;
            a.toast(tf!("{name} gardé", "{name} saved"));
        }
        Err(Refus::Code) => a.toast(tr!("Ce texte ne ressemble pas à un code de viseur. Il commence par 0;", "This doesn't look like a crosshair code. It starts with 0;")),
        Err(Refus::Double(name)) => a.toast(tf!("Tu as déjà ce viseur : {name}", "You already have this crosshair: {name}")),
    }
    render(a);
}

fn discard(a: &mut App, i: usize) {
    if a.sensi_drop != Some(i) {
        a.sensi_drop = Some(i);
    } else {
        a.sensi_drop = None;
        let mut list = aims();
        if i < list.len() {
            let gone = list.remove(i);
            store::save(CROSS, &list);
            a.toast(tf!("{} supprimé", "{} deleted", gone.name));
        }
    }
    render(a);
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(g) = key.strip_prefix("sensi-game:") {
        edit(a, |s| s.game = g.into());
    } else if let Some(t) = key.strip_prefix("sensi-sens:") {
        edit(a, |s| s.sens = t.into());
    } else if let Some(t) = key.strip_prefix("sensi-dpi:") {
        edit(a, |s| s.dpi = t.into());
    } else if let Some(g) = key.strip_prefix("sensi-copy:") {
        let s = mine();
        if let Some(x) = number(&s.sens) {
            copy_text(a, &short(convert(x, &s.game, g), 3), tr!("Nombre", "Number"));
        }
    } else if key == "viseur-add" {
        keep(a);
    } else if let Some(i) = key.strip_prefix("viseur-copy:") {
        if let Some(x) = i.parse::<usize>().ok().and_then(|i| aims().into_iter().nth(i)) {
            copy_text(a, &x.code, tr!("Code", "Code"));
        }
    } else if let Some(i) = key.strip_prefix("viseur-drop:") {
        if let Ok(i) = i.parse() {
            discard(a, i);
        }
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn same_turn_in_every_game() {
        assert!(near(convert(1.0, "valo", "cs2"), 0.07 / 0.022));
        assert!(near(convert(1.0, "cs2", "apex"), 1.0));
        assert_eq!(short(convert(0.4, "valo", "cs2"), 3), "1.273");
        assert_eq!(short(convert(2.0, "cs2", "valo"), 3), "0.629");
        for (from, _, _) in GAMES {
            for (to, _, _) in GAMES {
                let there = convert(0.35, from, to);
                assert!(near(convert(there, to, from), 0.35));
                assert!(near(cm360(there, 800.0, to), cm360(0.35, 800.0, from)));
            }
        }
    }

    #[test]
    fn distance_for_a_full_turn() {
        assert!((cm360(3.09, 400.0, "cs2") - 33.627).abs() < 0.001);
        assert!((cm360(0.35, 800.0, "valo") - 46.653).abs() < 0.001);
        assert!(near(cm360(0.35, 1600.0, "valo") * 2.0, cm360(0.35, 800.0, "valo")));
    }

    #[test]
    fn numbers_typed_by_hand() {
        assert_eq!((number("0,35"), number(" 1.5 "), number("800")), (Some(0.35), Some(1.5), Some(800.0)));
        for t in ["", "0", "-1", "abc", "inf", "NaN", "1e99"] {
            assert_eq!(number(t), None);
        }
        assert_eq!((short(800.0, 1), short(0.35, 3), short(280.0, 0), short(0.0004, 3)), ("800".into(), "0.35".into(), "280".into(), "0".into()));
    }

    #[test]
    fn crosshair_codes() {
        let code = "0;P;o;1;d;1;0b;0;1b;0";
        assert_eq!(clean_code(&format!("  {code}\n")).as_deref(), Some(code));
        assert_eq!(clean_code("0;s;1;P;c;5;u;FF00AAFF;h;0;0t;1.5").as_deref(), Some("0;s;1;P;c;5;u;FF00AAFF;h;0;0t;1.5"));
        for t in ["", "0", "0;", "P;c;5", "0;P;;c", "0;P;<x>", "https://exemple.fr"] {
            assert_eq!(clean_code(t), None);
        }
        assert_eq!(clean_code(&format!("0;{}", "a".repeat(MAX_CODE))), None);
        let mut l = vec![];
        assert_eq!(add(&mut l, " Point ", code), Ok("Point".into()));
        assert_eq!(add(&mut l, "Autre", code), Err(Refus::Double("Point".into())));
        assert_eq!(add(&mut l, "", "bonjour"), Err(Refus::Code));
        assert!(add(&mut l, "", "0;P;c;1").is_ok() && add(&mut l, "", "0;P;c;2").is_ok());
        assert_eq!((l.len(), l[2].name.as_str()), (3, "Point"));
        assert_ne!(l[0].name, l[1].name);
    }
}
