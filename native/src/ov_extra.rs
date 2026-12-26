use crate::lang::Tr;
use crate::history::{cs, kda, n, win, Game};
use crate::lol::{img_champ, img_emblem, img_loading, img_role, summoner, tier_color, tier_index, title_tier, Queue, DD};
use crate::opgg::call;
use crate::page_builds::{player_info, player_tags, PlayerInfo};
use crate::store::settings;
use crate::{ms, spawn, ss, OvAug, OvAugs, OvPart, OvPlayer, OvRunes, OvScout, OvStat};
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

pub const BOXES: [(&str, f32, f32); 10] = [("valo", 0.988, 0.84), ("top", 0.5, 0.006), ("perf", 0.996, 0.112), ("buy", 0.996, 0.545), ("jungle", 0.045, 0.33), ("goal", 0.045, 0.12), ("duel", 0.045, 0.56), ("aram", 0.045, 0.2), ("runes", 0.012, 0.18), ("draft", 0.988, 0.18)];

pub const LOAD_STATS: [(&str, Tr); 8] = [("wr", Tr("Winrate classé", "Ranked win rate")), ("form", Tr("20 dernières", "Last 20")), ("champ", Tr("Sur ce champion", "On this champion")), ("mastery", Tr("Maîtrise", "Mastery")), ("kda", Tr("KDA", "KDA")), ("csm", Tr("CS/min", "CS/min")), ("dpm", Tr("Dégâts/min", "Damage/min")), ("vis", Tr("Vision/min", "Vision/min"))];
pub const LOAD_MAX: usize = 4;
pub const NO_NAME: Tr = Tr("Nom non affiché", "Name not shown");

static LOBBY: Mutex<Option<Lobby>> = Mutex::new(None);
pub static OPEN: AtomicBool = AtomicBool::new(false);

type Places = HashMap<String, (f32, f32)>;

fn places() -> Places {
    crate::store::load("rw-ov-place").unwrap_or_default()
}

fn keep_places(new: &Places) {
    crate::store::save("rw-ov-undo", &places());
    crate::store::save("rw-ov-place", new);
}

pub fn pos(key: &str) -> (f32, f32) {
    let def = BOXES.iter().find(|b| b.0 == key).map(|b| (b.1, b.2)).unwrap_or((0.5, 0.5));
    places().get(key).copied().unwrap_or(def)
}

pub fn snap(v: f32) -> f32 {
    [0.0, 0.5, 1.0].into_iter().find(|e| (v - e).abs() < 0.015).unwrap_or(v)
}

pub fn set_pos(key: &str, x: f32, y: f32) {
    let mut p = places();
    let f = |v: f32| if settings().ov_snap { snap(v.clamp(0.0, 1.0)) } else { v.clamp(0.0, 1.0) };
    p.insert(key.to_string(), (f(x), f(y)));
    keep_places(&p);
}

pub fn moved(key: &str) -> bool {
    places().contains_key(key)
}

pub fn reset_pos(key: &str) {
    let mut p = places();
    p.remove(key);
    keep_places(&p);
}

pub fn can_undo() -> bool {
    crate::store::load::<Places>("rw-ov-undo").is_some()
}

pub fn undo_pos() {
    if let Some(old) = crate::store::load::<Places>("rw-ov-undo") {
        crate::store::save("rw-ov-place", &old);
        crate::store::remove(&["rw-ov-undo".to_string()]);
    }
}

pub fn reset_all() {
    crate::store::remove(&["rw-ov-place".to_string(), "rw-ov-undo".to_string()]);
}

pub fn move_up(list: &mut [String], key: &str) {
    if let Some(i) = list.iter().position(|k| k == key).filter(|i| *i > 0) {
        list.swap(i, i - 1);
    }
}

pub fn parse_key(s: &str) -> Option<(Vec<i32>, i32)> {
    let mut parts: Vec<&str> = s.split('+').collect();
    let last = parts.pop()?;
    let c = last.chars().next().filter(|c| last.len() == 1 && c.is_ascii_alphanumeric())?;
    let mods = parts.iter().map(|m| match *m { "Ctrl" => Some(0x11), "Alt" => Some(0x12), "Maj" => Some(0x10), _ => None }).collect::<Option<Vec<i32>>>()?;
    (!mods.is_empty()).then_some((mods, c.to_ascii_uppercase() as i32))
}

pub static SCOUT: AtomicBool = AtomicBool::new(false);

pub fn scout(d: &DD, g: &Value, list: &[Pl]) -> OvScout {
    let me = list.iter().find(|p| p.me);
    let Some(p) = list.iter().find(|p| !p.ally && me.is_some_and(|m| !m.pos.is_empty() && m.pos == p.pos)).or_else(|| list.iter().find(|p| !p.ally)) else { return OvScout::default() };
    let my = g["allPlayers"].as_array().into_iter().flatten().find(|x| x["riotId"] == g["activePlayer"]["riotId"]).map(|x| x["team"].clone()).unwrap_or_default();
    let live = g["allPlayers"].as_array().into_iter().flatten().find(|x| x["team"] != my && crate::opgg::champ_id(d, x["championName"].as_str().unwrap_or_default()) == p.champ);
    let at = |a: &str| live.map(|l| l["runes"][a]["id"].as_i64().unwrap_or(0)).filter(|i| *i > 0).map(|i| ss(crate::lol::img_rune(d, i)));
    let spell = |a: &str| {
        let raw = live?["summonerSpells"][a]["rawDisplayName"].as_str()?;
        d.spells.iter().filter(|(_, s)| raw.contains(&s.0)).max_by_key(|(_, s)| s.0.len()).map(|(id, _)| ss(crate::lol::img_spell(d, *id)))
    };
    let items = live.and_then(|l| l["items"].as_array()).into_iter().flatten().filter_map(|i| i["itemID"].as_i64()).filter(|i| d.items.get(i).is_some_and(|x| x.total >= 900)).take(6).map(|i| ss(crate::lol::img_item(d, i))).collect();
    let q = p.info.as_ref().and_then(ranked_q);
    let mut tops: Vec<(i64, usize, usize)> = vec![];
    for g in p.info.iter().flat_map(|i| &i.games) {
        let (c, w) = (g.me().champion_id, usize::from(win(g.me())));
        match tops.iter_mut().find(|t| t.0 == c) {
            Some(t) => {
                t.1 += w;
                t.2 += 1;
            }
            None => tops.push((c, w, 1)),
        }
    }
    tops.sort_by_key(|t| std::cmp::Reverse(t.2));
    let champ = d.champs.get(&p.champ).map(|c| c.name.clone()).unwrap_or_default();
    OvScout {
        show: true,
        name: ss(if p.name.is_empty() { NO_NAME.get() } else { &p.name }),
        champ: ss(&champ),
        art: ss(img_champ(d, p.champ)),
        sub: ss(if me.is_some_and(|m| !m.pos.is_empty() && m.pos == p.pos) { tf!("{champ}, ta lane", "{champ}, your lane") } else { champ.clone() }),
        role: ss(if p.pos.is_empty() { String::new() } else { img_role(&p.pos) }),
        runes: ms(["keystone", "secondaryRuneTree"].iter().filter_map(|k| at(k)).collect()),
        spells: ms(["summonerSpellOne", "summonerSpellTwo"].iter().filter_map(|k| spell(k)).collect()),
        items: ms(items),
        emblem: ss(q.map(|q| q.tier.as_str()).or(p.info.as_ref().map(|_| "unranked")).map(img_emblem).unwrap_or_default()),
        rank: ss(match (q, &p.info) {
            (Some(q), _) => rank_text(q),
            (None, Some(_)) => tr!("Non classé", "Unranked").into(),
            _ if p.done => tr!("Profil masqué", "Hidden profile").into(),
            _ => tr!("Lecture du profil…", "Reading profile…").into(),
        }),
        color: q.map(|q| tier_color(&q.tier)).unwrap_or(slint::Color::from_rgb_u8(0xb5, 0xad, 0xa6)),
        stats: ms(p.info.as_ref().map(|i| ["wr", "form", "champ", "kda", "csm", "mastery"].iter().map(|k| load_stat(i, p.champ, k)).collect()).unwrap_or_default()),
        tags: ms(p.info.as_ref().map(|i| player_tags(i, p.champ).iter().take(1).map(ss).collect()).unwrap_or_default()),
        tops: ms(tops.iter().take(3).map(|(c, w, n)| OvPart { icon: ss(img_champ(d, *c)), text: ss(tf!("{:.0} %", "{:.0}%", *w as f64 / *n as f64 * 100.0)), state: if *n >= 3 { rate_tone(*w as f64 / *n as f64 * 100.0) } else { 0 } }).collect()),
    }
}

pub fn skill_order(skills: &[i64]) -> Vec<&'static str> {
    let mut last: Vec<(usize, i64)> = [1, 2, 3].iter().filter_map(|k| skills.iter().enumerate().filter(|(_, s)| *s == k).nth(2).map(|(i, _)| (i, *k))).collect();
    last.sort();
    last.iter().map(|(_, k)| ["Q", "W", "E"][*k as usize - 1]).collect()
}

pub fn runes_card(d: &DD, champ: i64, role: &str, b: &crate::opgg::Build) -> OvRunes {
    let img = |l: &[i64]| ms(l.iter().map(|i| ss(crate::lol::img_rune(d, *i))).collect());
    let cut = |a: usize, z: usize| b.perks.get(a.min(b.perks.len())..z.min(b.perks.len())).unwrap_or(&[]);
    let mut items: Vec<i64> = b.start.iter().chain(&b.core).chain(&b.order).copied().collect();
    let mut seen = std::collections::HashSet::new();
    items.retain(|i| seen.insert(*i));
    let (left, right) = if b.spells.len() == 2 { crate::build_data::flash_side(&b.spells, settings().flash_left) } else { (0, 0) };
    OvRunes {
        champ: ss(d.champs.get(&champ).map(|c| c.name.clone()).unwrap_or_default()),
        art: ss(img_champ(d, champ)),
        role: ss(role),
        main: img(cut(0, 4)),
        second: img(cut(4, 6)),
        shards: img(cut(6, 9)),
        spells: ms([left, right].iter().filter(|s| **s > 0).map(|s| ss(crate::lol::img_spell(d, *s))).collect()),
        skills: ms(skill_order(&b.skills).iter().map(ss).collect()),
        items: ms(items.iter().take(7).map(|i| ss(crate::lol::img_item(d, *i))).collect()),
        note: ss(if settings().auto_runes { tr!("Runes placées dans le client", "Runes set in the client") } else { "" }),
    }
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

pub fn given_name(p: &Value) -> String {
    ["gameName", "summonerName"].iter().filter_map(|k| p[*k].as_str()).map(str::trim).find(|x| !x.is_empty()).unwrap_or_default().to_string()
}

pub fn name_shown(puuid: &str) -> String {
    LOBBY.lock().unwrap().iter().flat_map(|l| &l.list).find(|p| !puuid.is_empty() && p.puuid == puuid).map(|p| p.name.clone()).unwrap_or_default()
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
            let name = given_name(p);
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

fn same_game(a: &str, b: &str) -> bool {
    a.split('-').next() == b.split('-').next()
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
            if same_game(&old.key, &key) {
                p.info = o.info.clone();
                p.done = o.info.is_some();
                if p.name.is_empty() {
                    p.name = o.name.clone();
                }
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
                    if p.me && p.name.is_empty() {
                        if let Ok(s) = summoner(&p.puuid).await {
                            update(&key, &p.puuid, |x| x.name = s.game_name);
                        }
                    }
                };
                let (_, info) = tokio::join!(named, player_info(&p.puuid));
                if let Some(i) = info {
                    update(&key, &p.puuid, |x| x.info = Some(i));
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
        if let Some(name) = hit.filter(|x| x["riotIdGameName"] != x["championName"]).and_then(|x| x["riotIdGameName"].as_str()).filter(|x| !x.is_empty()) {
            p.name = name.to_string();
            changed = true;
        }
    }
    if changed {
        l.rev += 1;
    }
}

fn stat(value: String, label: &str, tone: i32) -> OvStat {
    OvStat { label: ss(label), value: ss(crate::lang::dec(value)), goal: ss(""), tone }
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
    let label = LOAD_STATS.iter().find(|x| x.0 == key).map(|x| x.1.get()).unwrap_or(key);
    let rate = |w: usize, t: usize| w as f64 / t.max(1) as f64 * 100.0;
    let none = || stat("–".into(), label, 0);
    match key {
        "wr" => match i.q.as_ref().filter(|q| q.wins + q.losses > 0) {
            Some(q) => {
                let (w, t) = (q.wins as usize, (q.wins + q.losses) as usize);
                stat(tf!("{:.0} %", "{:.0}%", rate(w, t)), &tf!("{label}, {t} p.", "{label}, {t} g."), if t >= 10 { rate_tone(rate(w, t)) } else { 0 })
            }
            None => none(),
        },
        "form" if !i.games.is_empty() => {
            let w = i.games.iter().filter(|g| win(g.me())).count();
            stat(tf!("{w}V {}D", "{w}W {}L", i.games.len() - w), label, rate_tone(rate(w, i.games.len())))
        }
        "champ" if !i.games.is_empty() => {
            let on: Vec<&Game> = i.games.iter().filter(|g| g.me().champion_id == champ).collect();
            let w = on.iter().filter(|g| win(g.me())).count();
            if on.is_empty() {
                stat(tr!("0 partie", "0 games").into(), tr!("Champion, récent", "Champion, recent"), 2)
            } else {
                stat(tf!("{:.0} %", "{:.0}%", rate(w, on.len())), &tf!("Champion, {} p.", "Champion, {} g.", on.len()), if on.len() >= 3 { rate_tone(rate(w, on.len())) } else { 0 })
            }
        }
        "mastery" => match i.mastered.as_ref().map(|m| m.get(&champ).copied().unwrap_or(0)) {
            Some(p) if p >= 1000 => stat(format!("{} k", p / 1000), label, if p >= 100_000 { 1 } else { 0 }),
            Some(p) => stat(p.to_string(), label, 2),
            None => none(),
        },
        "kda" => avg(&i.games, key).map(|v| stat(format!("{v:.1}"), tr!("KDA moyen", "Average KDA"), if v >= 3.0 { 1 } else if v < 2.0 { 2 } else { 0 })).unwrap_or_else(none),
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
    let team: Vec<(String, Vec<i64>)> = list.iter().filter(|p| p.ally == ally).map(|p| (p.puuid.clone(), p.info.as_ref().map(|i| i.games.iter().map(|g| g.game_id).collect()).unwrap_or_default())).collect();
    let me = list.iter().find(|p| p.me).map(|p| p.puuid.as_str()).unwrap_or_default();
    let marks = crate::history::party_marks(&crate::history::parties(&team, 0), me, ally);
    list.iter()
        .filter(|p| p.ally == ally)
        .map(|p| {
            let c = d.and_then(|d| d.champs.get(&p.champ));
            let q = p.info.as_ref().and_then(ranked_q);
            OvPlayer {
                party: crate::history::mark_label(marks.get(&p.puuid)),
                party_color: crate::history::mark_color(marks.get(&p.puuid)),
                name: ss(if p.name.is_empty() { NO_NAME.get() } else { p.name.as_str() }),
                named: !p.name.is_empty(),
                champ: ss(d.map(|d| img_champ(d, p.champ)).unwrap_or_default()),
                champ_name: ss(c.map(|c| c.name.clone()).unwrap_or_default()),
                art: ss(c.map(|c| img_loading(&c.id)).unwrap_or_default()),
                role: ss(if p.pos.is_empty() { String::new() } else { img_role(&p.pos) }),
                rank: ss(match (&p.info, q) {
                    (_, Some(q)) => rank_text(q),
                    (Some(_), None) => tr!("Non classé", "Unranked").into(),
                    (None, _) if p.done => tr!("Profil masqué", "Hidden profile").into(),
                    _ => String::new(),
                }),
                division: ss(q.map(|q| rank_text(q).split(',').next().unwrap_or_default().to_string()).unwrap_or_else(|| if p.info.is_some() { tr!("Non classé", "Unranked").into() } else if p.done { tr!("Profil masqué", "Hidden profile").into() } else { String::new() })),
                emblem: ss(q.map(|q| q.tier.as_str()).or(p.info.as_ref().map(|_| "unranked")).map(img_emblem).unwrap_or_default()),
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

pub fn forget() {
    *ART.lock().unwrap() = None;
}

pub fn aug_art_now() -> std::sync::Arc<AugArt> {
    ART.lock().unwrap().clone().unwrap_or_default()
}

pub async fn aug_art() -> std::sync::Arc<AugArt> {
    if let Some(a) = ART.lock().unwrap().clone() {
        return a;
    }
    let v = crate::net::json_url(&format!("https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/{}/v1/cherry-augments.json", crate::lang::cdragon())).await.unwrap_or(Value::Null);
    let art = std::sync::Arc::new(parse_aug_art(&v));
    if !art.is_empty() {
        *ART.lock().unwrap() = Some(art.clone());
    }
    art
}

pub async fn augments(champ: i64) -> Vec<Aug> {
    best_augments(&call("lol_list_aram_augments", aug_args(champ)).await.unwrap_or(Value::Null))
}

#[derive(Clone, Default)]
pub struct AugSet {
    pub champ: i64,
    pub best: Vec<Aug>,
    pub tiers: HashMap<i64, i64>,
    pub names: std::sync::Arc<AugNames>,
}

pub type AugNames = HashMap<String, Vec<i64>>;

pub fn aug_tiers(v: &Value) -> HashMap<i64, i64> {
    v["data"]["augments"].as_array().into_iter().flatten().filter_map(|a| Some((a["id"].as_i64()?, a["tier"].as_i64()?))).collect()
}

pub fn parse_names(list: &[Value]) -> AugNames {
    let mut out = AugNames::new();
    for a in list.iter().filter_map(Value::as_array).flatten() {
        if let (Some(id), Some(n)) = (a["id"].as_i64(), a["nameTRA"].as_str()) {
            let ids = out.entry(crate::screen::norm(&strip(n))).or_default();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    out.remove("");
    out
}

pub async fn aug_set(champ: i64) -> AugSet {
    let url = |l: &str| format!("https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/{l}/v1/cherry-augments.json");
    let (en, fr) = (url("default"), url("fr_fr"));
    let (v, en, fr) = tokio::join!(call("lol_list_aram_augments", aug_args(champ)), crate::net::json_url(&en), crate::net::json_url(&fr));
    let v = v.unwrap_or(Value::Null);
    AugSet { champ, best: best_augments(&v), tiers: aug_tiers(&v), names: std::sync::Arc::new(parse_names(&[en.unwrap_or(Value::Null), fr.unwrap_or(Value::Null)])) }
}

static GENERAL: Mutex<Option<HashMap<i64, i64>>> = Mutex::new(None);
static GENERAL_BUSY: AtomicBool = AtomicBool::new(false);

pub fn mean_tiers(all: &[HashMap<i64, i64>]) -> HashMap<i64, i64> {
    let mut sum: HashMap<i64, (i64, i64)> = HashMap::new();
    for (id, t) in all.iter().flatten() {
        let e = sum.entry(*id).or_default();
        *e = (e.0 + t, e.1 + 1);
    }
    sum.into_iter().map(|(id, (s, n))| (id, (s as f64 / n as f64).round() as i64)).collect()
}

pub fn warm_general(d: &DD) {
    if GENERAL.lock().unwrap().is_some() || GENERAL_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut ids: Vec<i64> = d.champs.keys().copied().collect();
    ids.sort_unstable();
    let step = (ids.len() / 30).max(1);
    crate::spawn(async move {
        let mut all = vec![];
        for few in ids.into_iter().step_by(step).collect::<Vec<_>>().chunks(5) {
            let mut set = tokio::task::JoinSet::new();
            for id in few {
                set.spawn(call("lol_list_aram_augments", aug_args(*id)));
            }
            while let Some(r) = set.join_next().await {
                all.extend(r.ok().and_then(Result::ok).map(|v| aug_tiers(&v)));
            }
        }
        if all.len() >= 10 {
            *GENERAL.lock().unwrap() = Some(mean_tiers(&all));
        }
        GENERAL_BUSY.store(false, Ordering::SeqCst);
    });
}

fn aug_args(champ: i64) -> Value {
    json!({"champion_id": champ, "lang": crate::lang::riot(), "desired_output_fields": ["data.augments[].{desc,id,name,performance,popular,tier}"]})
}

pub fn card_marks(cards: &[crate::screen::Card], set: &AugSet) -> Vec<crate::OvMark> {
    let general = GENERAL.lock().unwrap();
    cards
        .iter()
        .map(|c| {
            let best = |tiers: &HashMap<i64, i64>| set.names.get(&c.key).and_then(|ids| ids.iter().filter_map(|i| tiers.get(i)).min()).map(|t| aug_letter(*t));
            let (letter, tone) = best(&set.tiers).or_else(|| best(general.as_ref()?).map(|(l, t)| (l, -t))).unwrap_or(("", 0));
            crate::OvMark { x: c.x, y: c.y, text: ss(letter), tone }
        })
        .collect()
}

pub const RARITIES: [(&str, Tr, u32); 3] = [("kPrismatic", Tr("Prismatique", "Prismatic"), 0xd9a6ff), ("kGold", Tr("Or", "Gold"), 0xffc861), ("kSilver", Tr("Argent", "Silver"), 0xc9d3e0)];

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
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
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
        let class = String::from_utf16_lossy(&buf[..len]);
        if class == "RiotWindowClass" {
            return true;
        }
    }
    front_name().is_some_and(|n| ["League of Legends.exe", "VALORANT-Win64-Shipping.exe"].iter().any(|x| n.eq_ignore_ascii_case(x)))
}

fn front_name() -> Option<String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    static LAST: Mutex<(u32, String)> = Mutex::new((0, String::new()));
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    let mut last = LAST.lock().ok()?;
    if last.0 != pid || last.1.is_empty() {
        *last = (pid, crate::net::process_name(pid)?);
    }
    Some(last.1.clone())
}

fn client_front() -> bool {
    front_name().is_some_and(|n| n.eq_ignore_ascii_case("LeagueClientUx.exe"))
}

fn pointer_shown() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorInfo, CURSORINFO, CURSOR_SHOWING};
    unsafe {
        let mut c = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..std::mem::zeroed() };
        GetCursorInfo(&mut c) != 0 && c.flags & CURSOR_SHOWING != 0
    }
}

#[derive(Clone, Copy, Default)]
struct Hide {
    key: bool,
    card: bool,
}

impl Hide {
    fn on(self) -> bool {
        self.key || self.card
    }
    fn toggle(&mut self) {
        *self = Hide { key: !self.on(), card: false };
    }
}

pub fn watch_keys() {
    std::thread::spawn(|| {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_SPACE, VK_TAB};
        let (mut last, mut front, mut n) = (false, None, 0u32);
        let held = |k: i32| unsafe { GetAsyncKeyState(k) } as u16 & 0x8000 != 0;
        let mut keys: [Option<(Vec<i32>, i32)>; 3] = Default::default();
        let mut was = [false; 3];
        let (mut hidden, mut scout) = (Hide::default(), false);
        let (mut pressed, mut drag) = (false, false);
        let (mut choosing, mut cursor) = (false, (0, 0));
        loop {
            let open = OPEN.load(Ordering::SeqCst);
            let select = open && crate::overlay::SELECT.load(Ordering::SeqCst);
            let shut = select && !hidden.on() && ((front == Some(true) && held(VK_SPACE as i32)) || (crate::overlay::ON_CLOSE.load(Ordering::SeqCst) && held(VK_LBUTTON as i32)));
            if shut || (choosing && !select && hidden.card) {
                hidden.card = shut;
                let (h, s) = (hidden.on(), scout);
                let _ = slint::invoke_from_event_loop(move || crate::overlay::set_keys(h, false, s));
            }
            choosing = select;
            let press = open && held(VK_LBUTTON as i32);
            let grab = press && (drag || (!pressed && crate::overlay::ON_GRIP.load(Ordering::SeqCst)));
            pressed = press;
            if grab != drag {
                drag = grab;
                let _ = slint::invoke_from_event_loop(move || crate::overlay::grab(grab));
            }
            let caught = open && crate::overlay::CATCH.load(Ordering::SeqCst);
            let valo = open && crate::overlay::VALO.load(Ordering::SeqCst) && (last || crate::overlay::VALO_PICK.load(Ordering::SeqCst));
            if (front == Some(true) && (select || valo)) || caught {
                let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
                if (p.x, p.y) != cursor || caught {
                    cursor = (p.x, p.y);
                    let shown = pointer_shown();
                    let _ = slint::invoke_from_event_loop(move || crate::overlay::set_mouse(p.x, p.y, shown));
                }
            }
            if n % 25 == 0 {
                let s = settings();
                keys = [if s.ov_hide_key.is_empty() { None } else { parse_key(&s.ov_hide_key) }, parse_key(&s.ov_scout_key).filter(|_| s.ov_scout), parse_key(&s.ov_show_key)];
            }
            let now: [bool; 3] = std::array::from_fn(|i| open && front == Some(true) && keys[i].as_ref().is_some_and(|(m, k)| m.iter().all(|x| held(*x)) && held(*k)));
            if now != was || (!open && scout) {
                if now[0] && !was[0] {
                    hidden.toggle();
                }
                scout = open && (scout ^ (now[1] && !was[1]));
                was = now;
                SCOUT.store(scout, Ordering::SeqCst);
                let (h, s) = (hidden.on(), scout);
                let _ = slint::invoke_from_event_loop(move || crate::overlay::set_keys(h, now[2], s));
            }
            let down = held(VK_TAB as i32);
            if down != last {
                last = down;
                let _ = slint::invoke_from_event_loop(move || crate::overlay::set_tab(down));
            }
            n += 1;
            if !open {
                front = None;
            } else if n % 6 == 0 || front.is_none() {
                let now = game_front() || (crate::overlay::selecting() && client_front());
                if front != Some(now) {
                    front = Some(now);
                    let _ = slint::invoke_from_event_loop(move || crate::overlay::set_front(now));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(if drag { 10 } else if open { 40 } else { 500 }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_places() {
        assert_eq!(parse_key("Alt+X"), Some((vec![0x12], 'X' as i32)));
        assert_eq!(parse_key("Ctrl+Maj+4"), Some((vec![0x11, 0x10], '4' as i32)));
        assert!(parse_key("X").is_none() && parse_key("Alt+É").is_none() && parse_key("").is_none());
        assert_eq!((snap(0.49), snap(0.99), snap(0.3)), (0.5, 1.0, 0.3));
        let mut l = ["a", "b", "c"].map(String::from);
        move_up(&mut l, "c");
        move_up(&mut l, "a");
        assert_eq!(l, ["a", "c", "b"]);
        assert_eq!(skill_order(&[1, 3, 2, 1, 1, 4, 1, 3, 1, 3, 4, 3, 2, 2]), ["Q", "E", "W"]);
    }

    #[test]
    fn only_the_key_brings_a_hidden_overlay_back() {
        let mut h = Hide::default();
        h.toggle();
        h.card = false;
        assert!(h.on());
        h.toggle();
        assert!(!h.on());
        h.card = true;
        h.toggle();
        assert!(!h.on());
    }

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
        let set = AugSet { tiers: HashMap::from([(1020, 3)]), names: std::sync::Arc::new(parse_names(&[json!([{"id": 20, "nameTRA": "Tap Dancer"}, {"id": 1020, "nameTRA": "Tap Dancer"}, {"id": 5, "nameTRA": "Rare"}])])), ..Default::default() };
        let card = |k: &str| crate::screen::Card { key: k.into(), x: 0.5, y: 0.8, pitch: 0.2 };
        let m = card_marks(&[card("tapdancer"), card("rare")], &set);
        assert_eq!((m[0].text.as_str(), m[0].tone, m[1].tone), ("S", 1, 0));
        assert_eq!(mean_tiers(&[HashMap::from([(5, 3), (6, 5)]), HashMap::from([(5, 4), (6, 5)]), HashMap::from([(5, 4)])]), HashMap::from([(5, 4), (6, 5)]));
        assert!(choosing(20.0, false, 3) && choosing(500.0, true, 8) && !choosing(500.0, false, 8) && !choosing(200.0, true, 5));
    }

    #[test]
    fn lobby_is_sorted_by_role_and_keeps_missing_names() {
        let s = json!({"gameData": {"gameId": 5, "teamOne": [
            {"puuid": "x", "championId": 1, "summonerName": "", "selectedPosition": "UTILITY"},
            {"puuid": "y", "championId": 2, "summonerName": "Yo", "selectedPosition": "TOP"}
        ], "teamTwo": [{"puuid": "me", "championId": 3, "gameName": "Moi", "selectedPosition": ""}]}});
        let (key, l) = parse_lobby(&s, "me");
        let key_of = |id: i64, champ: i64| parse_lobby(&json!({"gameData": {"gameId": id, "teamOne": [{"puuid": "x-1", "championId": champ}]}}), "me").0;
        assert!(same_game(&key, &key_of(5, 9)) && !same_game(&key, &key_of(6, 1)) && !same_game("", &key));
        assert!(l.iter().find(|p| p.puuid == "me").unwrap().ally);
        let foes: Vec<(&str, &str)> = l.iter().filter(|p| !p.ally).map(|p| (p.puuid.as_str(), p.name.as_str())).collect();
        assert_eq!(foes, [("y", "Yo"), ("x", "")]);
    }

    #[test]
    fn only_names_the_game_shows_are_kept() {
        let mut d = DD::default();
        for (id, name) in [(1, "Ahri"), (2, "Zed"), (3, "Lux")] {
            d.champs.insert(id, crate::lol::Champ { id: name.into(), name: name.into(), ..Default::default() });
        }
        let pl = |puuid: &str, champ: i64, me: bool| Pl { me, ally: me, puuid: puuid.into(), champ, ..Default::default() };
        *LOBBY.lock().unwrap() = Some(Lobby { key: "9-x".into(), list: vec![pl("test-a", 1, true), pl("test-b", 2, false), pl("test-c", 3, false)], rev: 0 });
        let p = |name: &str, champ: &str, team: &str| json!({"riotId": format!("{name}#1"), "riotIdGameName": name, "championName": champ, "team": team});
        live_names(&json!({"activePlayer": {"riotId": "Moi#1"}, "allPlayers": [p("Moi", "Ahri", "ORDER"), p("Zed", "Zed", "CHAOS"), p("Lui", "Lux", "CHAOS")]}), &d);
        assert_eq!([name_shown("test-a"), name_shown("test-b"), name_shown("test-c"), name_shown("")], ["Moi", "", "Lui", ""]);
        let shown = to_ov(Some(&d), &lobby().list, false);
        assert_eq!((shown[0].name.as_str(), shown[0].named, shown[1].name.as_str()), (NO_NAME.get(), false, "Lui"));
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
