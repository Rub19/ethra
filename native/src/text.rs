use crate::lang::Tr;
use chrono::{Datelike, Local, TimeZone, Timelike};

pub fn last_games(n: usize) -> String {
    match n {
        0 => tr!("Aucune partie", "No games").into(),
        1 => tr!("Dernière partie", "Last game").into(),
        _ => tf!("{n} dernières parties", "Last {n} games"),
    }
}

pub fn friendly_error(raw: &str) -> String {
    let raw = raw.trim();
    let lower = raw.to_lowercase();
    let code = raw.split_whitespace().next().and_then(|word| word.parse::<u16>().ok());
    let message = if raw.starts_with("VALO_CLOSED") {
        tr!("Ouvre VALORANT une première fois. Kairo garde ensuite ton profil et tes parties, même jeu fermé.", "Open VALORANT once. Kairo then keeps your profile and your games, even with the game closed.")
    } else if raw.starts_with("LCU_CLOSED") {
        tr!("Ouvre League of Legends une première fois. Kairo garde ensuite ton profil et tes parties, même client fermé.", "Open League of Legends once. Kairo then keeps your profile and your games, even with the client closed.")
    } else if raw == "LECTURE_SEULE" {
        tr!("Mode lecture seule : cette action est désactivée.", "Read-only mode: this action is disabled.")
    } else if raw.starts_with("OPGG") {
        tr!("OP.GG ne répond pas pour l'instant.", "OP.GG isn't responding right now.")
    } else {
        match code {
            Some(401 | 403) => tr!("Session Riot expirée : relance le client ou le jeu.", "Riot session expired: restart the client or the game."),
            Some(404) => tr!("Riot n'a pas ces données pour ce compte ou cette file.", "Riot doesn't have this data for this account or queue."),
            Some(429) => tr!("Riot limite les requêtes : attends quelques secondes.", "Riot is limiting requests: wait a few seconds."),
            Some(500..=599) => tr!("Les serveurs Riot ont un souci, réessaie plus tard.", "Riot's servers are having issues, try again later."),
            _ if ["error sending request", "connect", "timed out", "dns", "connexion"].iter().any(|word| lower.contains(word)) => tr!("Pas de réseau ou serveur injoignable.", "No network or server unreachable."),
            _ => return raw.to_string(),
        }
    };
    match code {
        Some(code) => tf!("{message} (erreur {code})", "{message} (error {code})"),
        None => message.to_string(),
    }
}

pub fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub fn fr(v: i64) -> String {
    let s = v.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(if crate::lang::en() { ',' } else { '\u{202f}' });
        }
        out.push(c);
    }
    if v < 0 {
        out.insert(0, '-');
    }
    out
}

pub fn d1(x: f64) -> String {
    crate::lang::dec(format!("{x:.1}"))
}

pub fn d2(x: f64) -> String {
    crate::lang::dec(format!("{x:.2}"))
}

pub fn pct1(x: f64) -> String {
    format!("{}%", d1(x * 100.0))
}

pub fn pct0(x: f64) -> String {
    format!("{}%", (x * 100.0).round() as i64)
}

pub fn signed(v: i64) -> String {
    if v >= 0 {
        format!("+{v}")
    } else {
        v.to_string()
    }
}

pub fn mmss(sec: f64) -> String {
    let s = sec.max(0.0);
    format!("{}:{:02}", (s / 60.0).floor() as i64, (s % 60.0).floor() as i64)
}

pub fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

pub fn ago(t: i64) -> String {
    let m = ((now_ms() - t) as f64 / 60000.0).round() as i64;
    if m < 1 {
        tr!("à l'instant", "just now").into()
    } else if m < 60 {
        tf!("il y a {m} min", "{m} min ago")
    } else if m < 1440 {
        tf!("il y a {} h", "{}h ago", (m as f64 / 60.0).round() as i64)
    } else {
        tf!("il y a {} j", "{}d ago", (m as f64 / 1440.0).round() as i64)
    }
}

pub fn midnight_ms() -> i64 {
    Local::now().date_naive().and_hms_opt(0, 0, 0).and_then(|d| Local.from_local_datetime(&d).earliest()).map(|d| d.timestamp_millis()).unwrap_or(0)
}

pub const MONTHS: [Tr; 12] = [Tr("janvier", "January"), Tr("février", "February"), Tr("mars", "March"), Tr("avril", "April"), Tr("mai", "May"), Tr("juin", "June"), Tr("juillet", "July"), Tr("août", "August"), Tr("septembre", "September"), Tr("octobre", "October"), Tr("novembre", "November"), Tr("décembre", "December")];
pub const SHORT: [Tr; 12] = [Tr("janv.", "Jan"), Tr("févr.", "Feb"), Tr("mars", "Mar"), Tr("avr.", "Apr"), Tr("mai", "May"), Tr("juin", "Jun"), Tr("juil.", "Jul"), Tr("août", "Aug"), Tr("sept.", "Sep"), Tr("oct.", "Oct"), Tr("nov.", "Nov"), Tr("déc.", "Dec")];

fn local(t: i64) -> Option<chrono::DateTime<Local>> {
    Local.timestamp_millis_opt(t).single()
}

pub fn date_long_time(t: i64) -> String {
    local(t).map(|d| tf!("{} {} à {:02}:{:02}", "{1} {0} at {2:02}:{3:02}", d.day(), MONTHS[d.month0() as usize], d.hour(), d.minute())).unwrap_or_default()
}

pub fn date_long(t: i64) -> String {
    local(t).map(|d| tf!("{} {}", "{1} {0}", d.day(), MONTHS[d.month0() as usize])).unwrap_or_default()
}

const DAYS: [Tr; 7] = [Tr("Lundi", "Monday"), Tr("Mardi", "Tuesday"), Tr("Mercredi", "Wednesday"), Tr("Jeudi", "Thursday"), Tr("Vendredi", "Friday"), Tr("Samedi", "Saturday"), Tr("Dimanche", "Sunday")];

pub fn day_title(t: i64) -> String {
    let Some(d) = local(t) else { return String::new() };
    match (Local::now().date_naive() - d.date_naive()).num_days() {
        0 => tr!("Aujourd'hui", "Today").into(),
        1 => tr!("Hier", "Yesterday").into(),
        _ => tf!("{} {}", "{}, {}", DAYS[d.weekday().num_days_from_monday() as usize], date_long(t)),
    }
}

pub fn date_short(t: i64) -> String {
    local(t).map(|d| tf!("{} {}", "{1} {0}", d.day(), SHORT[d.month0() as usize])).unwrap_or_default()
}

pub fn date_short_time(t: i64) -> String {
    local(t).map(|d| tf!("{} {}, {:02}:{:02}", "{1} {0}, {2:02}:{3:02}", d.day(), SHORT[d.month0() as usize], d.hour(), d.minute())).unwrap_or_default()
}

pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            x => x,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_letter_can_have_an_accent() {
        assert_eq!((upper("équilibre"), upper("contre"), upper("")), ("Équilibre".into(), "Contre".into(), String::new()));
    }

    #[test]
    fn numbers() {
        assert_eq!(fr(1234567), "1\u{202f}234\u{202f}567");
        assert_eq!(fr(-950), "-950");
        assert_eq!(pct1(0.5234), "52,3%");
        assert_eq!(pct0(0.5), "50%");
        assert_eq!(mmss(125.9), "2:05");
        assert_eq!(signed(3), "+3");
        assert_eq!(fold("Élise Çà"), "elise ca");
    }
}

#[cfg(test)]
mod friendly_error_tests {
    use super::friendly_error;

    #[test]
    fn riot_errors_become_sentences() {
        assert_eq!(friendly_error("404 valo:pd:/match-history/v1/history/vme"), "Riot n'a pas ces données pour ce compte ou cette file. (erreur 404)");
        assert_eq!(friendly_error("401 {\"error\":\"expired\"}"), "Session Riot expirée : relance le client ou le jeu. (erreur 401)");
        assert_eq!(friendly_error("VALO_CLOSED lockfile"), "Ouvre VALORANT une première fois. Kairo garde ensuite ton profil et tes parties, même jeu fermé.");
        assert_eq!(friendly_error("error sending request for url (https://pd.eu.a.pvp.net)"), "Pas de réseau ou serveur injoignable.");
        assert_eq!(friendly_error("OPGG {}"), "OP.GG ne répond pas pour l'instant.");
        assert_eq!(friendly_error("Joueur absent de cette partie."), "Joueur absent de cette partie.");
    }
}
