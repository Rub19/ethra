use crate::history::{cs, kda, n, win, Game};
use crate::lol::{img_champ, img_emblem, img_loading, img_role, summoner, tier_color, tier_index, title_tier, Queue, DD};
use crate::opgg::call;
use crate::page_builds::{player_info, player_tags, PlayerInfo};
use crate::store::settings;
use crate::{ms, spawn, ss, OvAug, OvAugs, OvPlayer, OvStat};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Pl {
    pub puuid: String,
    pub name: String,
    pub champ: i64,
    pub ally: bool,
    pub me: bool,
    pub pos: String,
    pub info: Option<PlayerInfo>,
    pub done: bool,
}

#[derive(Clone, Default)]
pub struct Lobby {
    pub key: String,
    pub list: Vec<Pl>,
    pub rev: u64,
}

pub const BOXES: [(&str, &str, f32, f32, f32, f32); 5] = [
    ("top", "Objectifs", 0.5, 0.006, 400.0, 44.0),
    ("perf", "Performances", 0.996, 0.112, 176.0, 130.0),
    ("buy", "Prochain achat", 0.996, 0.575, 270.0, 128.0),
    ("jungle", "Jungle", 0.045, 0.33, 210.0, 210.0),
    ("aram", "Augments", 0.045, 0.2, 270.0, 460.0),
];

pub const LOAD_STATS: [(&str, &str); 8] = [("wr", "Winrate classé"), ("form", "20 dernières"), ("champ", "Sur ce champion"), ("mastery", "Maîtrise"), ("kda", "KDA"), ("csm", "CS/min"), ("dpm", "Dégâts/min"), ("vis", "Vision/min")];
pub const LOAD_MAX: usize = 4;

static LOBBY: Mutex<Option<Lobby>> = Mutex::new(None);
pub static OPEN: AtomicBool = AtomicBool::new(false);

pub fn pos(key: &str) -> (f32, f32) {
    let saved: HashMap<String, (f32, f32)> = crate::store::load("rw-ov-place").unwrap_or_default();
    let def = BOXES.iter().find(|b| b.0 == key).map(|b| (b.2, b.3)).unwrap_or((0.5, 0.5));
    saved.get(key).copied().unwrap_or(def)
}

pub fn set_pos(key: &str, x: f32, y: f32) {
    let mut saved: HashMap<String, (f32, f32)> = crate::store::load("rw-ov-place").unwrap_or_default();
    saved.insert(key.to_string(), (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
    crate::store::save("rw-ov-place", &saved);
}

pub fn reset_pos() {
    crate::store::remove(&["rw-ov-place".to_string()]);
}

pub fn pick(list: &mut Vec<String>, key: &str, max: usize) {
    if let Some(i) = list.iter().position(|k| k == key) {
        if list.len() > 1 {
            list.remove(i);
        }
        return;
    }
    if list.len() >= max {
        list.remove(0);
    }
    list.push(key.to_string());
}

fn role_rank(p: &str) -> usize {
    ["top", "jungle", "middle", "bottom", "utility"].iter().position(|r| *r == p).unwrap_or(9)
}

pub fn parse_lobby(s: &Value, my: &str) -> (String, Vec<Pl>) {
    let team = |k: &str| s["gameData"][k].as_array().cloned().unwrap_or_default();
    let (one, two) = (team("teamOne"), team("teamTwo"));
    let mine_two = two.iter().any(|p| !my.is_empty() && p["puuid"].as_str() == Some(my));
    let mut list: Vec<Pl> = vec![];
    for (arr, ally) in [(&one, !mine_two), (&two, mine_two)] {
        for p in arr.iter() {
            let t = |k: &str| p[k].as_str().unwrap_or_default().trim().to_string();
            let puuid = t("puuid");
            let name = [t("gameName"), t("summonerName")].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
            list.push(Pl { me: puuid == my && !puuid.is_empty(), done: puuid.is_empty(), puuid, name, champ: p["championId"].as_i64().unwrap_or(0), ally, pos: t("selectedPosition").to_lowercase(), info: None });
        }
    }
    for ally in [true, false] {
        if list.iter().filter(|p| p.ally == ally).all(|p| role_rank(&p.pos) < 9) {
            let mut idx: Vec<Pl> = list.iter().filter(|p| p.ally == ally).cloned().collect();
            idx.sort_by_key(|p| role_rank(&p.pos));
            list.retain(|p| p.ally != ally);
            list.extend(idx);
        }
    }
    let key = format!("{}-{}", s["gameData"]["gameId"], list.iter().map(|p| format!("{}{}", p.puuid, p.champ)).collect::<String>());
    (key, list)
}

fn update(key: &str, puuid: &str, f: impl FnOnce(&mut Pl)) {
    if let Some(l) = LOBBY.lock().unwrap().as_mut().filter(|l| l.key == key) {
        if let Some(p) = l.list.iter_mut().find(|p| p.puuid == puuid) {
            f(p);
            l.rev += 1;
        }
    }
}

pub fn lobby() -> Lobby {
    LOBBY.lock().unwrap().clone().unwrap_or_default()
}

pub async fn refresh_lobby() {
    let Ok(s) = crate::net::get("/lol-gameflow/v1/session").await else { return };
    let my = crate::net::get("/lol-summoner/v1/current-summoner").await.ok().and_then(|m| m["puuid"].as_str().map(String::from)).unwrap_or_default();
    let (key, mut list) = parse_lobby(&s, &my);
    let old = lobby();
    if list.is_empty() || old.key == key {
        return;
    }
    for p in list.iter_mut().filter(|p| !p.puuid.is_empty()) {
        if let Some(o) = old.list.iter().find(|o| o.puuid == p.puuid) {
            p.info = o.info.clone();
            p.done = o.info.is_some();
            if p.name.is_empty() {
                p.name = o.name.clone();
            }
        }
    }
    let ask: Vec<Pl> = list.iter().filter(|p| !p.done).cloned().collect();
    *LOBBY.lock().unwrap() = Some(Lobby { key: key.clone(), list, rev: old.rev + 1 });
    for p in ask {
        let key = key.clone();
        spawn(async move {
            for wait in [0, 2, 5] {
                tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                let named = async {
                    if p.name.is_empty() {
                        if let Ok(s) = summoner(&p.puuid).await {
                            update(&key, &p.puuid, |x| x.name = s.game_name);
                        }
                    }
                };
                let (_, info) = tokio::join!(named, player_info(&p.puuid));
                if let Some(i) = info {
                    update(&key, &p.puuid, |x| {
                        if x.name.is_empty() {
                            x.name = i.name.clone();
                        }
                        x.info = Some(i);
                    });
                    break;
                }
            }
            update(&key, &p.puuid, |x| x.done = true);
        });
    }
}

pub fn live_names(g: &Value, d: &DD) {
    let mut lock = LOBBY.lock().unwrap();
    let Some(l) = lock.as_mut() else { return };
    let players = g["allPlayers"].as_array().cloned().unwrap_or_default();
    let my_team = players.iter().find(|p| p["riotId"] == g["activePlayer"]["riotId"]).and_then(|p| p["team"].as_str()).unwrap_or_default().to_string();
    let mut changed = false;
    for p in l.list.iter_mut().filter(|p| p.name.is_empty()) {
        let hit = players.iter().find(|x| (x["team"].as_str() == Some(my_team.as_str())) == p.ally && crate::opgg::champ_id(d, x["championName"].as_str().unwrap_or_default()) == p.champ);
        if let Some(name) = hit.and_then(|x| x["riotIdGameName"].as_str()).filter(|x| !x.is_empty()) {
            p.name = name.to_string();
            changed = true;
        }
    }
    if changed {
        l.rev += 1;
    }
}

fn stat(value: String, label: &str, tone: i32) -> OvStat {
    OvStat { label: ss(label), value: ss(value.replace('.', ",")), goal: ss(""), tone }
}

fn mean(games: &[Game], f: impl Fn(&Game) -> f64) -> Option<f64> {
    let v: Vec<f64> = games.iter().filter(|g| g.game_duration >= 300).map(f).collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

pub fn mins(g: &Game) -> f64 {
    (g.game_duration as f64 / 60.0).max(1.0)
}

pub fn avg(games: &[Game], key: &str) -> Option<f64> {
    match key {
        "kda" => mean(games, |g| kda(&g.me().stats)),
        "csm" => mean(games, |g| cs(&g.me().stats) / mins(g)),
        "gpm" => mean(games, |g| n(&g.me().stats, "goldEarned") / mins(g)),
        "dpm" => mean(games, |g| n(&g.me().stats, "totalDamageDealtToChampions") / mins(g)),
        "vis" => mean(games, |g| n(&g.me().stats, "visionScore") / mins(g)),
        _ => None,
    }
}

fn rate_tone(p: f64) -> i32 {
    if p >= 53.0 {
        1
    } else if p < 47.0 {
        2
    } else {
        0
    }
}

pub fn load_stat(i: &PlayerInfo, champ: i64, key: &str) -> OvStat {
    let label = LOAD_STATS.iter().find(|x| x.0 == key).map(|x| x.1).unwrap_or(key);
    let rate = |w: usize, t: usize| w as f64 / t.max(1) as f64 * 100.0;
    let none = || stat("–".into(), label, 0);
    match key {
        "wr" => match i.q.as_ref().filter(|q| q.wins + q.losses > 0) {
            Some(q) => {
                let (w, t) = (q.wins as usize, (q.wins + q.losses) as usize);
                stat(format!("{:.0} %", rate(w, t)), &format!("{label}, {t} p."), if t >= 10 { rate_tone(rate(w, t)) } else { 0 })
            }
            None => none(),
        },
        "form" if !i.games.is_empty() => {
            let w = i.games.iter().filter(|g| win(g.me())).count();
            stat(format!("{w}V {}D", i.games.len() - w), label, rate_tone(rate(w, i.games.len())))
        }
        "champ" if !i.games.is_empty() => {
            let on: Vec<&Game> = i.games.iter().filter(|g| g.me().champion_id == champ).collect();
            let w = on.iter().filter(|g| win(g.me())).count();
            if on.is_empty() {
                stat("0 partie".into(), "Champion, récent", 2)
            } else {
                stat(format!("{:.0} %", rate(w, on.len())), &format!("Champion, {} p.", on.len()), if on.len() >= 3 { rate_tone(rate(w, on.len())) } else { 0 })
            }
        }
        "mastery" => match i.mastered.as_ref().map(|m| m.get(&champ).copied().unwrap_or(0)) {
            Some(p) if p >= 1000 => stat(format!("{} k", p / 1000), label, if p >= 100_000 { 1 } else { 0 }),
            Some(p) => stat(p.to_string(), label, 2),
            None => none(),
        },
        "kda" => avg(&i.games, key).map(|v| stat(format!("{v:.1}"), "KDA moyen", if v >= 3.0 { 1 } else if v < 2.0 { 2 } else { 0 })).unwrap_or_else(none),
        "csm" => avg(&i.games, key).map(|v| stat(format!("{v:.1}"), label, 0)).unwrap_or_else(none),
        "vis" => avg(&i.games, key).map(|v| stat(format!("{v:.2}"), label, 0)).unwrap_or_else(none),
        "dpm" => avg(&i.games, key).map(|v| stat(format!("{v:.0}"), label, 0)).unwrap_or_else(none),
        _ => none(),
    }
}

fn ranked_q(i: &PlayerInfo) -> Option<&Queue> {
    i.q.as_ref().filter(|q| !q.tier.is_empty() && q.tier != "NONE")
}

pub fn rank_text(q: &Queue) -> String {
    if tier_index(&q.tier) >= 7 {
        format!("{} {} LP", title_tier(&q.tier), q.league_points)
    } else {
        format!("{} {}, {} LP", title_tier(&q.tier), q.division, q.league_points)
    }
}

pub fn team_rank(list: &[Pl], ally: bool) -> String {
    let v: Vec<usize> = list.iter().filter(|p| p.ally == ally).filter_map(|p| p.info.as_ref().and_then(ranked_q)).map(|q| tier_index(&q.tier).max(0) as usize * 4 + ["IV", "III", "II", "I"].iter().position(|d| *d == q.division).unwrap_or(0)).collect();
    if v.is_empty() {
        return String::new();
    }
    let m = (v.iter().sum::<usize>() as f64 / v.len() as f64).round() as usize;
    let tier = crate::lol::TIERS[(m / 4).min(crate::lol::TIERS.len() - 1)];
    if m / 4 >= 7 {
        title_tier(tier)
    } else {
        format!("{} {}", title_tier(tier), ["IV", "III", "II", "I"][m % 4])
    }
}

pub fn to_ov(d: Option<&DD>, list: &[Pl], ally: bool) -> Vec<OvPlayer> {
    let keys = settings().ov_load_stats;
    list.iter()
        .filter(|p| p.ally == ally)
        .map(|p| {
            let c = d.and_then(|d| d.champs.get(&p.champ));
            let q = p.info.as_ref().and_then(ranked_q);
            OvPlayer {
                name: ss(match (p.name.is_empty(), p.done) {
                    (false, _) => p.name.as_str(),
                    (true, false) => "Recherche du nom…",
                    _ => "Nom masqué",
                }),
                named: !p.name.is_empty(),
                champ: ss(d.map(|d| img_champ(d, p.champ)).unwrap_or_default()),
                champ_name: ss(c.map(|c| c.name.clone()).unwrap_or_default()),
                art: ss(c.map(|c| img_loading(&c.id)).unwrap_or_default()),
                role: ss(if p.pos.is_empty() { String::new() } else { img_role(&p.pos) }),
                rank: ss(match (&p.info, q) {
                    (_, Some(q)) => rank_text(q),
                    (Some(_), None) => "Non classé".into(),
                    (None, _) if p.done => "Profil masqué".into(),
                    _ => String::new(),
                }),
                division: ss(q.map(|q| rank_text(q).split(',').next().unwrap_or_default().to_string()).unwrap_or_else(|| if p.info.is_some() { "Non classé".into() } else if p.done { "Profil masqué".into() } else { String::new() })),
                emblem: ss(q.map(|q| img_emblem(&q.tier)).unwrap_or_default()),
                stats: ms(p.info.as_ref().map(|i| keys.iter().map(|k| load_stat(i, p.champ, k)).collect()).unwrap_or_default()),
                tags: ms(p.info.as_ref().map(|i| player_tags(i, p.champ).iter().take(2).map(ss).collect()).unwrap_or_default()),
                me: p.me,
                ready: p.done || p.info.is_some(),
                color: q.map(|q| tier_color(&q.tier)).unwrap_or(slint::Color::from_rgb_u8(0xb5, 0xad, 0xa6)),
            }
        })
        .collect()
}

pub fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
pub struct Aug {
    pub id: i64,
    pub name: String,
    pub tier: i64,
    pub perf: f64,
}

pub type AugArt = HashMap<i64, (String, String)>;

pub fn aug_letter(tier: i64) -> (&'static str, i32) {
    match tier {
        ..=3 => ("S", 1),
        4 => ("A", 2),
        _ => ("B", 3),
    }
}

pub fn best_augments(v: &Value) -> Vec<Aug> {
    let mut list: Vec<Aug> = v["data"]["augments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["popular"].as_f64().unwrap_or(0.0) >= 0.05)
        .map(|a| Aug { id: a["id"].as_i64().unwrap_or(0), name: strip(a["name"].as_str().unwrap_or_default()), tier: a["tier"].as_i64().unwrap_or(9), perf: a["performance"].as_f64().unwrap_or(0.0) })
        .filter(|a| !a.name.is_empty())
        .collect();
    list.sort_by(|a, b| a.tier.cmp(&b.tier).then(b.perf.total_cmp(&a.perf)));
    list
}

pub fn parse_aug_art(v: &Value) -> AugArt {
    v.as_array().into_iter().flatten().filter_map(|x| Some((x["id"].as_i64()?, (crate::lol::cd_asset(x["augmentSmallIconPath"].as_str()?), x["rarity"].as_str()?.to_string())))).collect()
}

static ART: Mutex<Option<std::sync::Arc<AugArt>>> = Mutex::new(None);

pub fn aug_art_now() -> std::sync::Arc<AugArt> {
    ART.lock().unwrap().clone().unwrap_or_default()
}

pub async fn aug_art() -> std::sync::Arc<AugArt> {
    if let Some(a) = ART.lock().unwrap().clone() {
        return a;
    }
    let v = crate::net::json_url("https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/fr_fr/v1/cherry-augments.json").await.unwrap_or(Value::Null);
    let art = std::sync::Arc::new(parse_aug_art(&v));
    if !art.is_empty() {
        *ART.lock().unwrap() = Some(art.clone());
    }
    art
}

pub async fn augments(champ: i64) -> Vec<Aug> {
    let args = json!({"champion_id": champ, "lang": "fr_FR", "desired_output_fields": ["data.augments[].{desc,id,name,performance,popular,tier}"]});
    best_augments(&call("lol_list_aram_augments", args).await.unwrap_or(Value::Null))
}

pub const RARITIES: [(&str, &str, u32); 3] = [("kPrismatic", "Prismatique", 0xd9a6ff), ("kGold", "Or", 0xffc861), ("kSilver", "Argent", 0xc9d3e0)];

pub fn aug_groups(list: &[Aug], art: &AugArt, max: usize) -> Vec<OvAugs> {
    RARITIES
        .iter()
        .filter_map(|(key, label, color)| {
            let rows: Vec<OvAug> = list
                .iter()
                .filter_map(|a| art.get(&a.id).filter(|x| x.1 == *key).map(|x| (a, x)))
                .take(max)
                .map(|(a, x)| {
                    let (letter, tone) = aug_letter(a.tier);
                    OvAug { icon: ss(&x.0), name: ss(&a.name), letter: ss(letter), tone }
                })
                .collect();
            (!rows.is_empty()).then(|| OvAugs { title: ss(label), color: slint::Color::from_argb_encoded(0xff00_0000 | color), rows: ms(rows) })
        })
        .collect()
}

pub fn choosing(t: f64, dead: bool, level: i64) -> bool {
    t < 90.0 || (dead && level >= 7)
}

pub fn game_front() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId};
    if crate::offscreen() || std::env::var("KAIRO_FAKE_LIVE").is_ok() {
        return true;
    }
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() {
            return false;
        }
        let mut buf = [0u16; 64];
        let len = GetClassNameW(h, buf.as_mut_ptr(), 64).max(0) as usize;
        if String::from_utf16_lossy(&buf[..len]) == "RiotWindowClass" {
            return true;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        crate::net::process_name(pid).is_some_and(|n| n.eq_ignore_ascii_case("League of Legends.exe"))
    }
}

pub fn watch_keys() {
    std::thread::spawn(|| {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_TAB};
        let (mut last, mut front, mut n) = (false, None, 0u32);
        loop {
            let open = OPEN.load(Ordering::SeqCst);
            let down = unsafe { GetAsyncKeyState(VK_TAB as i32) } as u16 & 0x8000 != 0;
            if down != last {
                last = down;
                let _ = slint::invoke_from_event_loop(move || crate::overlay::set_tab(down));
            }
            n += 1;
            if !open {
                front = None;
            } else if n % 6 == 0 || front.is_none() {
                let now = game_front();
                if front != Some(now) {
                    front = Some(now);
                    let _ = slint::invoke_from_event_loop(move || crate::overlay::set_front(now));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(if open { 40 } else { 500 }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn augments_order() {
        let v = json!({"data": {"augments": [
            {"name": "Rare", "tier": 5, "performance": 170.0, "popular": 0.0},
            {"name": "Moyen", "tier": 4, "performance": 93.5, "popular": 0.1},
            {"name": "Bon", "tier": 3, "performance": 80.0, "popular": 0.2},
            {"name": "Top", "tier": 3, "performance": 93.4, "popular": 0.16}
        ]}});
        let names: Vec<String> = best_augments(&v).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["Top", "Bon", "Moyen"]);
        assert_eq!(strip("<b>À plein</b> gaz"), "À plein gaz");
    }

    #[test]
    fn augments_follow_rarity_and_moment() {
        let art = parse_aug_art(&json!([{"id": 1, "augmentSmallIconPath": "/lol-game-data/assets/ASSETS/A.png", "rarity": "kGold"}, {"id": 2, "augmentSmallIconPath": "/x", "rarity": "kPrismatic"}]));
        let l = [Aug { id: 1, name: "a".into(), tier: 4, perf: 1.0 }, Aug { id: 2, name: "b".into(), tier: 3, perf: 1.0 }, Aug { id: 9, name: "c".into(), tier: 3, perf: 1.0 }];
        let g = aug_groups(&l, &art, 4);
        assert_eq!(g.iter().map(|x| x.title.to_string()).collect::<Vec<_>>(), vec!["Prismatique", "Or"]);
        assert_eq!(aug_letter(4).0, "A");
        assert!(choosing(20.0, false, 3) && choosing(500.0, true, 8) && !choosing(500.0, false, 8) && !choosing(200.0, true, 5));
    }

    #[test]
    fn lobby_is_sorted_by_role_and_keeps_missing_names() {
        let s = json!({"gameData": {"gameId": 5, "teamOne": [
            {"puuid": "x", "championId": 1, "summonerName": "", "selectedPosition": "UTILITY"},
            {"puuid": "y", "championId": 2, "summonerName": "Yo", "selectedPosition": "TOP"}
        ], "teamTwo": [{"puuid": "me", "championId": 3, "gameName": "Moi", "selectedPosition": ""}]}});
        let (_, l) = parse_lobby(&s, "me");
        assert!(l.iter().find(|p| p.puuid == "me").unwrap().ally);
        let foes: Vec<(&str, &str)> = l.iter().filter(|p| !p.ally).map(|p| (p.puuid.as_str(), p.name.as_str())).collect();
        assert_eq!(foes, [("y", "Yo"), ("x", "")]);
    }

    #[test]
    fn stats_can_be_picked() {
        let mut l: Vec<String> = ["a", "b"].map(String::from).to_vec();
        pick(&mut l, "c", 2);
        assert_eq!(l, ["b", "c"]);
        pick(&mut l, "b", 2);
        pick(&mut l, "c", 2);
        assert_eq!(l, ["c"]);
        assert_eq!(load_stat(&PlayerInfo::default(), 1, "wr").value.as_str(), "–");
    }
}
