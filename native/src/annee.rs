use crate::text::now_ms;
use crate::{store, App};
use chrono::{Datelike, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};

const MOST: usize = 4000;
pub const GAMES: [(&str, &str); 12] = [("lol", "League of Legends"), ("tft", "Teamfight Tactics"), ("valo", "VALORANT"), ("cs2", "Counter-Strike 2"), ("deadlock", "Deadlock"), ("dota", "Dota 2"), ("rivals", "Marvel Rivals"), ("fortnite", "Fortnite"), ("apex", "Apex Legends"), ("rocket", "Rocket League"), ("echecs", "Échecs"), ("tetrio", "TETR.IO")];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Past {
    pub at: i64,
    pub win: i64,
    pub name: String,
    pub k: i64,
    pub d: i64,
    pub a: i64,
    pub secs: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Year {
    pub games: Vec<Past>,
    pub icons: BTreeMap<String, String>,
    pub first: Option<[i64; 2]>,
    pub last: Option<[i64; 2]>,
}

impl Year {
    pub fn played(&self) -> i64 {
        let counted = self.first.zip(self.last).map_or(0, |(a, b)| (b[0] - a[0]).max(0));
        counted.max(self.games.len() as i64)
    }

    pub fn results(&self) -> (i64, i64) {
        let of = |r: i64| self.games.iter().filter(|g| g.win == r).count() as i64;
        match self.first.zip(self.last) {
            Some((a, b)) if self.games.is_empty() => {
                let (n, w) = ((b[0] - a[0]).max(0), (b[1] - a[1]).max(0));
                (w.min(n), (n - w).max(0))
            }
            _ => (of(1), of(2)),
        }
    }
}

pub fn label(game: &str) -> &'static str {
    match game {
        "echecs" => tr!("Échecs", "Chess"),
        g => GAMES.iter().find(|x| x.0 == g).map_or("", |x| x.1),
    }
}

pub fn year_of(at: i64) -> i32 {
    chrono::Local.timestamp_millis_opt(at).single().map_or(0, |t| t.year())
}

fn key(year: i32, game: &str, who: &str) -> String {
    format!("rw-annee-{year}-{game}-{who}")
}

fn merge(y: &mut Year, list: Vec<(Past, String)>) -> bool {
    let mut spot: HashMap<i64, usize> = y.games.iter().enumerate().map(|(i, g)| (g.at, i)).collect();
    let mut new = false;
    for (p, icon) in list {
        if !icon.is_empty() && !p.name.is_empty() && y.icons.get(&p.name) != Some(&icon) {
            y.icons.insert(p.name.clone(), icon);
            new = true;
        }
        match spot.get(&p.at) {
            Some(i) if y.games[*i] == p => {}
            Some(i) => {
                y.games[*i] = p;
                new = true;
            }
            None => {
                spot.insert(p.at, y.games.len());
                y.games.push(p);
                new = true;
            }
        }
    }
    if new {
        y.games.sort_by_key(|g| g.at);
        let extra = y.games.len().saturating_sub(MOST);
        y.games.drain(..extra);
    }
    new
}

pub fn learn(game: &str, who: &str, list: Vec<(Past, String)>) {
    if who.is_empty() {
        return;
    }
    let oldest = year_of(now_ms()) - 1;
    let mut by: BTreeMap<i32, Vec<(Past, String)>> = BTreeMap::new();
    for x in list {
        let y = year_of(x.0.at);
        if y >= oldest {
            by.entry(y).or_default().push(x);
        }
    }
    for (y, l) in by {
        let k = key(y, game, who);
        let mut all: Year = store::load(&k).unwrap_or_default();
        if merge(&mut all, l) {
            store::save(&k, &all);
        }
    }
}

pub fn totals(game: &str, who: &str, now: [i64; 2]) {
    if who.is_empty() || now[0] < 1 {
        return;
    }
    let k = key(year_of(now_ms()), game, who);
    let mut y: Year = store::load(&k).unwrap_or_default();
    if y.last == Some(now) {
        return;
    }
    if y.first.is_none_or(|f| f[0] > now[0]) {
        y.first = Some(now);
    }
    y.last = Some(now);
    store::save(&k, &y);
}

pub fn known(year: i32, game: &str) -> bool {
    game == "lol" || !store::keys_with(&key(year, game, "")).is_empty() || crate::temps::year(year).contains_key(game)
}

pub fn accounts(game: &str) -> bool {
    let now = year_of(now_ms());
    (now - 1..=now).any(|y| !store::keys_with(&key(y, game, "")).is_empty())
}

pub fn of(a: &App, year: i32, game: &str) -> Year {
    if game == "lol" {
        return league(a, year);
    }
    let me = match game {
        "valo" => a.vself.clone(),
        "tft" => a.self_.as_ref().map(|s| s.puuid.clone()),
        "rocket" => Some(crate::rocket::mine()),
        g => crate::jeux_stats::owner(g),
    };
    me.and_then(|w| store::load(&key(year, game, &w)))
        .or_else(|| store::keys_with(&key(year, game, "")).iter().filter_map(|k| store::load::<Year>(k)).max_by_key(Year::played))
        .unwrap_or_default()
}

fn league(a: &App, year: i32) -> Year {
    use crate::history::{is_remake, n, win, Game};
    let read = |k: &str| store::load::<Vec<Game>>(k).unwrap_or_default();
    let games = match &a.self_ {
        Some(s) => read(&format!("rw-games-{}", s.puuid)),
        None => store::keys_with("rw-games-").iter().map(|k| read(k)).max_by_key(Vec::len).unwrap_or_default(),
    };
    let games = games
        .iter()
        .filter(|g| year_of(g.game_creation) == year && !is_remake(g) && !g.participants.is_empty())
        .map(|g| {
            let p = g.me();
            let of = |k: &str| n(&p.stats, k) as i64;
            Past { at: g.game_creation, win: if win(p) { 1 } else { 2 }, name: String::new(), k: of("kills"), d: of("deaths"), a: of("assists"), secs: g.game_duration as i64 }
        })
        .collect();
    Year { games, ..Default::default() }
}

pub fn valorant(a: &App) {
    use crate::valo_api::{v_draw, v_team_won};
    static SEEN: AtomicUsize = AtomicUsize::new(0);
    let (Some(d), Some(me)) = (a.valo.d.as_ref(), a.vself.as_ref()) else { return };
    let count = a.valo.by_id.len();
    if count == 0 || SEEN.swap(count, Ordering::SeqCst) == count {
        return;
    }
    let list = a.valo.by_id.values().filter_map(|m| {
        let p = m.players.iter().find(|x| &x.subject == me)?;
        let s = p.stats.as_ref()?;
        let agent = d.agents.get(&p.character_id.to_lowercase());
        let win = if v_draw(m) { 0 } else if v_team_won(m, &p.team_id) { 1 } else { 2 };
        Some((
            Past { at: m.match_info.game_start_millis, win, name: agent.map(|x| x.name.clone()).unwrap_or_default(), k: s.kills as i64, d: s.deaths as i64, a: s.assists as i64, secs: m.match_info.game_length_millis.unwrap_or(0) / 1000 },
            agent.map(|x| x.icon.clone()).unwrap_or_default(),
        ))
    });
    learn("valo", me, list.collect());
}

pub fn tactics(puuid: &str, games: &[crate::history::TftGame]) {
    learn("tft", puuid, games.iter().map(|g| (Past { at: g.at, win: if g.placement <= 4 { 1 } else { 2 }, secs: g.seconds as i64, ..Default::default() }, String::new())).collect());
}

pub fn sweep() {
    let mut by: HashMap<String, Vec<(Past, String)>> = HashMap::new();
    for p in crate::cs2::games() {
        let end = crate::jeux_stats::outcome(&p) as i64;
        by.entry(p.who.clone()).or_default().push((Past { at: p.start, win: end, name: crate::cs2::place(&p.map), k: p.kills, d: p.deaths, a: p.assists, secs: (p.end - p.start) / 1000 }, String::new()));
    }
    by.into_iter().for_each(|(who, l)| learn("cs2", &who, l));
    learn("rocket", &crate::rocket::mine(), crate::rocket::past());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_of_the_year_are_kept_once() {
        let p = |at: i64, win: i64, name: &str| (Past { at, win, name: name.into(), ..Default::default() }, format!("{name}.png"));
        let mut y = Year::default();
        assert!(merge(&mut y, vec![p(2, 1, "Axe"), p(1, 2, "Lina")]));
        assert!(!merge(&mut y, vec![p(2, 1, "Axe")]));
        assert!(merge(&mut y, vec![p(2, 0, "Axe")]));
        assert_eq!((y.played(), y.results(), y.games[0].at, y.icons.len()), (2, (0, 1), 1, 2));
        merge(&mut y, (0..MOST as i64 + 50).map(|i| p(i, 1, "Axe")).collect());
        assert_eq!((y.games.len(), y.games[0].at), (MOST, 50));
        let t = Year { first: Some([100, 40]), last: Some([130, 52]), ..Default::default() };
        assert_eq!((t.played(), t.results()), (30, (12, 18)));
        assert_eq!(label("dota"), "Dota 2");
    }
}
