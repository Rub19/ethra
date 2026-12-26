use crate::lang::Tr;
use crate::jungle::route;
use crate::lol::{ddragon, img_champ, img_item, DD};
use crate::net::live;
use crate::opgg::{champ_id, opgg_build};
use crate::store::{settings, Settings};
use crate::text::{fr, mmss};
use crate::{ms, spawn, ss, OvAugs, OvBuy, OvDuel, OvG, OvGoal, OvMark, OvObj, OvPart, OvPos, OvRunes, OvScout, OvStat, OverlayWindow};
use serde_json::Value;
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

const DRAGON_FIRST: f64 = 300.0;
const DRAGON_RESPAWN: f64 = 300.0;
const ELDER_RESPAWN: f64 = 360.0;
const BARON_FIRST: f64 = 1200.0;
const GRUBS: (f64, f64) = (360.0, 885.0);
const HERALD: (f64, f64) = (900.0, 1185.0);
const BARON_RESPAWN: f64 = 360.0;
const INHIB_RESPAWN: f64 = 300.0;
const KEYS: [&str; 4] = ["Q", "W", "E", "R"];
const CD: &str = "https://raw.communitydragon.org/latest/";

thread_local! {
    static WIN: RefCell<Option<OverlayWindow>> = const { RefCell::new(None) };
    static GRAB: Cell<Option<(f32, f32, OvPos)>> = const { Cell::new(None) };
}

#[derive(Clone, Default)]
pub struct Skills {
    pub key: String,
    pub order: Vec<i64>,
    pub items: Vec<i64>,
    pub pool: Vec<i64>,
    pub tries: u32,
    pub again: u32,
}

#[derive(Clone, Default)]
pub struct Now {
    pub items: Vec<(i64, String)>,
    pub note: String,
    pub score: String,
}

static NOW: std::sync::Mutex<Option<Now>> = std::sync::Mutex::new(None);

pub fn now() -> Option<Now> {
    NOW.lock().unwrap().clone()
}

pub fn now_of(g: &Value, d: &DD, k: &Skills) -> Option<Now> {
    let me = g["allPlayers"].as_array()?.iter().find(|p| p["riotId"] == g["activePlayer"]["riotId"])?;
    let owned: Vec<i64> = me["items"].as_array().into_iter().flatten().filter_map(|i| i["itemID"].as_i64()).collect();
    let mut items: Vec<(i64, String)> = k.items.iter().map(|id| (*id, if has(d, *id, &owned) { tr!("Déjà acheté", "Already bought") } else { tr!("Dans le build le plus joué", "In the most played build") }.to_string())).collect();
    items.extend(crate::build_live::tips(g, d, &k.items, &k.pool, &owned).into_iter().map(|t| (t.item, t.text)));
    let s = |x: &str| me["scores"][x].as_i64().unwrap_or(0);
    Some(Now { items, note: crate::build_live::words(&crate::build_live::threat(g, d)), score: format!("{}/{}/{}", s("kills"), s("deaths"), s("assists")) })
}

pub fn icon_dragon() -> String {
    format!("{CD}game/assets/ux/minimap/icons/dragon.png")
}
pub fn icon_baron() -> String {
    format!("{CD}game/assets/ux/minimap/icons/baron.png")
}
pub fn icon_inhib() -> String {
    format!("{CD}plugins/rcp-fe-lol-match-history/global/default/inhibitor-100.png")
}

fn obj_icon(l: &str) -> String {
    if l.starts_with("Dragon") {
        icon_dragon()
    } else if l.starts_with(tr!("Nashor", "Baron")) {
        icon_baron()
    } else if l == tr!("Larves", "Grubs") {
        format!("{CD}game/assets/ux/minimap/icons/grub.png")
    } else if l == tr!("Héraut", "Herald") {
        format!("{CD}game/assets/ux/minimap/icons/riftherald.png")
    } else {
        icon_inhib()
    }
}

fn period(l: &str) -> f64 {
    if l.starts_with("Dragon") {
        DRAGON_RESPAWN
    } else if l.starts_with(tr!("Nashor", "Baron")) {
        BARON_RESPAWN
    } else {
        INHIB_RESPAWN
    }
}

pub const PERF_STATS: [(&str, Tr); 9] = [("csm", Tr("CS/min", "CS/min")), ("cs", Tr("CS", "CS")), ("gpm", Tr("Or/min", "Gold/min")), ("worth", Tr("Objets", "Items")), ("kp", Tr("Particip.", "KP")), ("kda", Tr("KDA", "KDA")), ("lvl", Tr("Niveau", "Level")), ("vis", Tr("Vision", "Vision")), ("diff", Tr("Écart équipe", "Team gap"))];
pub const PERF_MAX: usize = 9;

#[derive(Default)]
pub struct Frame {
    pub objs: Vec<OvObj>,
    pub dead: Vec<OvPart>,
    pub perf_title: String,
    pub perf: Vec<OvStat>,
    pub jungle_title: String,
    pub jungle: Vec<OvStat>,
    pub skill: i32,
    pub buy: Option<OvBuy>,
    pub t: f64,
    pub raw: Vec<f64>,
    pub drakes: [Vec<String>; 2],
    pub camps: Vec<OvMark>,
    pub blue: bool,
    pub goal: Option<OvGoal>,
    pub duel: Option<OvDuel>,
}

pub fn drakes(g: &Value, team: &str) -> Vec<String> {
    let players = g["allPlayers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let side = |killer: &Value| players.iter().find(|p| !killer.is_null() && (p["riotIdGameName"] == *killer || p["summonerName"] == *killer)).and_then(|p| p["team"].as_str());
    g["events"]["Events"].as_array().into_iter().flatten().filter(|e| e["EventName"] == "DragonKill" && side(&e["KillerName"]) == Some(team)).map(|e| e["DragonType"].as_str().unwrap_or_default().to_string()).filter(|k| k != "Elder").collect()
}

fn drake_icon(kind: &str) -> String {
    let k = match kind {
        "Fire" => "_infernal",
        "Water" => "_ocean",
        "Earth" => "_mountain",
        "Air" => "_cloud",
        "Hextech" => "_hextech",
        "Chemtech" => "_chemtech",
        _ => "",
    };
    format!("{CD}game/assets/ux/minimap/icons/dragon{k}.png")
}

fn soul(g: &Value) -> bool {
    ["ORDER", "CHAOS"].iter().any(|t| drakes(g, t).len() >= 4)
}

pub fn objectives(g: &Value, t: f64) -> (Vec<(String, f64)>, Vec<(String, f64)>) {
    let sr = g["gameData"]["mapNumber"].as_i64() == Some(11);
    let events: &[Value] = g["events"]["Events"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let last = |name: &str| events.iter().filter(|e| e["EventName"] == name).filter_map(|e| e["EventTime"].as_f64()).next_back();
    let mut timers = vec![];
    if sr {
        let wait = if soul(g) { ELDER_RESPAWN } else { DRAGON_RESPAWN };
        timers.push(("Dragon".to_string(), last("DragonKill").map(|x| x + wait).unwrap_or(DRAGON_FIRST)));
        let count = |name: &str| events.iter().filter(|e| e["EventName"] == name).count();
        if t < GRUBS.1 && count("HordeKill") < 3 {
            timers.push((tr!("Larves", "Grubs").to_string(), GRUBS.0));
        }
        if (GRUBS.0..HERALD.1).contains(&t) && count("HeraldKill") == 0 {
            timers.push((tr!("Héraut", "Herald").to_string(), HERALD.0));
        }
        if t >= HERALD.0 {
            timers.push((tr!("Nashor", "Baron").to_string(), last("BaronKill").map(|x| x + BARON_RESPAWN).unwrap_or(BARON_FIRST)));
        }
    }
    let inhibs = events
        .iter()
        .filter(|e| e["EventName"] == "InhibKilled" && e["EventTime"].as_f64().unwrap_or(0.0) + INHIB_RESPAWN > t)
        .map(|e| {
            let name = e["InhibKilled"].as_str().unwrap_or_default();
            let lane = if name.contains("_L") {
                "top "
            } else if name.contains("_C") {
                "mid "
            } else if name.contains("_R") {
                "bot "
            } else {
                ""
            };
            (format!("Inhib {lane}{}", if name.contains("_T1_") { tr!("bleu", "blue") } else { tr!("rouge", "red") }), e["EventTime"].as_f64().unwrap_or(0.0) + INHIB_RESPAWN)
        })
        .collect();
    (timers, inhibs)
}

fn my_champ(g: &Value) -> Option<String> {
    let id = g["activePlayer"]["riotId"].as_str()?;
    g["allPlayers"].as_array()?.iter().find(|p| p["riotId"] == id)?["championName"].as_str().map(String::from)
}

pub fn wants_of(g: &Value) -> Option<(String, String, i64)> {
    let players = g["allPlayers"].as_array()?;
    let me = players.iter().find(|p| !g["activePlayer"]["riotId"].is_null() && p["riotId"] == g["activePlayer"]["riotId"])?;
    let champ = me["championName"].as_str().unwrap_or_default().to_string();
    let map = g["gameData"]["mapNumber"].as_i64().unwrap_or(0);
    Some((format!("{champ}-{}-{map}", me["position"].as_str().unwrap_or_default()), champ, map))
}

fn worth(d: &DD, p: &Value) -> f64 {
    p["items"].as_array().into_iter().flatten().map(|it| d.items.get(&it["itemID"].as_i64().unwrap_or(0)).map(|x| x.total).unwrap_or(0) as f64 * it["count"].as_f64().filter(|c| *c > 0.0).unwrap_or(1.0)).fold(0.0, |a, b| a + b)
}

pub fn left_to_pay(d: &DD, id: i64, bag: &mut Vec<i64>) -> i64 {
    if let Some(i) = bag.iter().position(|x| *x == id) {
        bag.remove(i);
        return 0;
    }
    let Some(it) = d.items.get(&id) else { return 0 };
    let parts: i64 = it.from.iter().map(|x| d.items.get(x).map(|y| y.total).unwrap_or(0)).sum();
    it.total - parts + it.from.iter().map(|x| left_to_pay(d, *x, bag)).sum::<i64>()
}

fn has(d: &DD, id: i64, owned: &[i64]) -> bool {
    let boots = |id: &i64| d.items.get(id).is_some_and(|x| x.tags.iter().any(|t| t == "Boots") && x.total > 300);
    owned.contains(&id) || (boots(&id) && owned.iter().any(boots))
}

pub fn buy_view(d: &DD, path: &[i64], owned: &[i64], gold: i64) -> Option<OvBuy> {
    let has = |id: &i64| has(d, *id, owned);
    let next = *path.iter().find(|id| !has(id))?;
    let it = d.items.get(&next)?;
    let left = left_to_pay(d, next, &mut owned.to_vec());
    let mut bag = owned.to_vec();
    let mut purse = gold;
    let mut total = 0;
    let parts = it
        .from
        .iter()
        .map(|id| {
            let cost = left_to_pay(d, *id, &mut bag);
            let can = cost > 0 && cost <= purse;
            if can {
                purse -= cost;
                total += cost;
            }
            OvPart { icon: ss(img_item(d, *id)), text: ss(if cost == 0 { String::new() } else { fr(cost) }), state: if cost == 0 { 2 } else { i32::from(can) } }
        })
        .collect();
    Some(OvBuy {
        icon: ss(img_item(d, next)),
        name: ss(&it.name),
        why: ss(""),
        tips: Default::default(),
        note: ss(if left <= gold { tr!("Tu peux l'acheter", "You can buy it").to_string() } else { tf!("encore {} or", "{} gold to go", fr(left - gold)) }),
        ready: left <= gold,
        bar: if left > 0 { (gold as f32 / left as f32).min(1.0) } else { 1.0 },
        total: ss(if total > 0 { fr(if left <= gold { left } else { total }) } else { String::new() }),
        parts: ms(parts),
        path: ms(path.iter().take(7).map(|id| OvPart { icon: ss(img_item(d, *id)), text: ss(""), state: if has(id) { 2 } else if *id == next { 1 } else { 0 } }).collect()),
    })
}

struct Side<'a> {
    p: &'a Value,
    kills: f64,
    t: f64,
}

fn live_value(d: &DD, s: &Side, key: &str) -> Option<f64> {
    let x = |k: &str| s.p["scores"][k].as_f64().unwrap_or(0.0);
    match key {
        "csm" => Some(x("creepScore") / (s.t / 60.0).max(1.0)),
        "cs" => Some(x("creepScore")),
        "worth" => Some(worth(d, s.p)),
        "kp" => Some(if s.kills > 0.0 { (x("kills") + x("assists")) / s.kills * 100.0 } else { 0.0 }),
        "kda" => Some((x("kills") + x("assists")) / x("deaths").max(1.0)),
        "lvl" => s.p["level"].as_f64(),
        "vis" => Some(x("wardScore")),
        _ => None,
    }
}

fn perf_text(key: &str, v: f64) -> String {
    match key {
        "csm" | "kda" => crate::lang::dec(format!("{v:.1}")),
        "worth" => crate::lang::dec(format!("{:.1}k", v / 1000.0)),
        "kp" => format!("{v:.0}%"),
        _ => format!("{v:.0}"),
    }
}

pub fn in_map(s: Settings, map: i64) -> Settings {
    if map != 12 || !s.ov_aram_only {
        return s;
    }
    Settings { ov_timers: false, ov_deaths: false, ov_item: false, ov_bench: false, ov_skill: false, ov_jungle: false, ov_minimap: false, ..s }
}

pub fn build_frame(g: &Value, d: Option<&DD>, skills: Option<&Skills>, mine: &[crate::history::Game], cfg: &Settings) -> Option<Frame> {
    let players: &[Value] = g["allPlayers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let me = players.iter().find(|p| !g["activePlayer"]["riotId"].is_null() && p["riotId"] == g["activePlayer"]["riotId"])?;
    if !cfg.ov_enabled {
        return None;
    }
    let mut out = Frame::default();
    let t = g["gameData"]["gameTime"].as_f64().unwrap_or(0.0);
    let sr = g["gameData"]["mapNumber"].as_i64() == Some(11);
    let position = me["position"].as_str().unwrap_or_default();
    let my_team = me["team"].as_str().unwrap_or_default();
    let enemy_team = if my_team == "ORDER" { "CHAOS" } else { "ORDER" };
    let gold = g["activePlayer"]["currentGold"].as_f64().unwrap_or(0.0).floor() as i64;
    let (mut timers, inhibs) = objectives(g, t);
    out.t = t;
    out.blue = my_team != "CHAOS";
    if cfg.ov_minimap && sr {
        out.camps = map_marks(&timers, &inhibs, t, cfg.ov_map_epic, &crate::screen::minimap(&CFG.lock().unwrap(), crate::screen::aspect()));
    }
    if cfg.voice && cfg.ov_timers {
        crate::voix::objectives(&timers, t, cfg.ov_alert_sec as f64);
    }
    if cfg.ov_timers {
        out.drakes = [my_team, enemy_team].map(|x| drakes(g, x).iter().map(|k| drake_icon(k)).collect());
        if cfg.ov_next_first {
            timers.sort_by(|a, b| a.1.total_cmp(&b.1));
        }
        out.objs = timers
            .iter()
            .filter(|x| !cfg.ov_soon || (-15.0..=cfg.ov_alert_sec as f64).contains(&(x.1 - t)))
            .map(|x| {
                let left = x.1 - t;
                let soon = cfg.ov_alerts && left > 0.0 && left <= cfg.ov_alert_sec as f64 && !x.0.starts_with("Inhib");
                OvObj { icon: ss(obj_icon(&x.0)), name: ss(&x.0), time: ss(if left <= 0.0 { tr!("EN VIE", "ALIVE").to_string() } else { mmss(left) }), state: if left <= 0.0 { 3 } else if soon { 1 } else { 0 }, bar: (1.0 - left / period(&x.0)).clamp(0.0, 1.0) as f32 }
            })
            .collect();
    }
    let spent: i64 = KEYS.iter().map(|k| g["activePlayer"]["abilities"][k]["abilityLevel"].as_i64().unwrap_or(0)).sum();
    let level = g["activePlayer"]["level"].as_i64().unwrap_or(0);
    if cfg.ov_skill && spent < level {
        out.skill = skills.and_then(|k| k.order.get(spent as usize)).copied().filter(|s| (1..=4).contains(s)).unwrap_or(0) as i32;
    }
    if cfg.ov_jungle && sr && position == "JUNGLE" && t < 240.0 {
        let r = route(if my_team == "CHAOS" { "red" } else { "blue" }, if cfg.jungle_route == "blue" { "blue" } else { "red" });
        let last = r.steps.len() - 1;
        out.jungle_title = tf!("Jungle, fin côté {}", "Jungle, ends {} side", r.side);
        out.jungle = r
            .steps
            .iter()
            .enumerate()
            .map(|(i, x)| OvStat { label: ss(x.0), value: ss(if i < last { String::new() } else if t < 210.0 { mmss(210.0 - t) } else { tr!("EN VIE", "ALIVE").into() }), goal: ss(if i < last { (i + 1).to_string() } else { "C".into() }), tone: if i == last && t >= 210.0 { 1 } else { 0 } })
            .collect();
    }
    let Some(d) = d else { return Some(out) };
    if cfg.ov_deaths {
        let mut dead: Vec<&Value> = players.iter().filter(|p| p["team"] == enemy_team && p["isDead"] == true && p["respawnTimer"].as_f64().unwrap_or(0.0) > 0.0).collect();
        dead.sort_by(|x, y| x["respawnTimer"].as_f64().unwrap_or(0.0).total_cmp(&y["respawnTimer"].as_f64().unwrap_or(0.0)));
        out.dead = dead.iter().map(|p| OvPart { icon: ss(img_champ(d, champ_id(d, p["championName"].as_str().unwrap_or_default()))), text: ss(format!("{:.0}", p["respawnTimer"].as_f64().unwrap_or(0.0).ceil())), state: 0 }).collect();
    }
    if cfg.ov_item {
        let owned: Vec<i64> = me["items"].as_array().into_iter().flatten().filter_map(|i| i["itemID"].as_i64()).collect();
        out.buy = skills.and_then(|k| {
            let more: Vec<i64> = k.items.iter().chain(k.pool.iter().filter(|x| !k.items.contains(x))).copied().collect();
            let mut b = buy_view(d, &k.items, &owned, gold).or_else(|| buy_view(d, &more, &owned, gold))?;
            if !cfg.ov_fixed {
                b.tips = ms(crate::build_live::tips(g, d, &k.items, &k.pool, &owned).iter().filter_map(|t| Some(crate::OvAug { icon: ss(img_item(d, t.item)), name: ss(&d.items.get(&t.item)?.name), letter: ss(&t.text), tone: 0 })).collect());
            }
            if let Some(q) = crate::otp::quest(&owned, d) {
                b.why = ss(q);
            }
            Some(b)
        });
    }
    if cfg.ov_bench {
        let kills = |team: &str| players.iter().filter(|p| p["team"] == team).map(|p| p["scores"]["kills"].as_f64().unwrap_or(0.0)).sum::<f64>();
        let a = Side { p: me, kills: kills(my_team), t };
        let foe = (cfg.ov_goal == "lane" && !position.is_empty()).then(|| players.iter().find(|p| p["team"] == enemy_team && p["position"] == position)).flatten();
        let b = foe.map(|p| Side { p, kills: kills(enemy_team), t });
        let foe_name = foe.and_then(|o| d.champs.get(&champ_id(d, o["championName"].as_str().unwrap_or_default()))).map(|c| c.name.clone());
        out.perf_title = foe_name.map(|n| tf!("contre {n}", "vs {n}")).unwrap_or_else(|| tr!("ta moyenne", "your average").into());
        let mut raw = vec![];
        out.perf = cfg
            .ov_perf
            .iter()
            .filter_map(|k| {
                let label = PERF_STATS.iter().find(|x| x.0 == k)?.1;
                if k == "diff" {
                    let team = |t: &str| players.iter().filter(|p| p["team"] == t).map(|p| worth(d, p)).sum::<f64>();
                    let v = team(my_team) - team(enemy_team);
                    raw.push(v);
                    return Some(OvStat { label: ss(label), value: ss(format!("{}{}", if v >= 0.0 { "+" } else { "" }, perf_text("worth", v))), goal: ss(""), tone: if v >= 0.0 { 1 } else { 2 } });
                }
                let v = if k == "gpm" { (gold as f64 + worth(d, me)) / (t / 60.0).max(1.0) } else { live_value(d, &a, k)? };
                let own = crate::ov_extra::avg(mine, k).map(|x| if k == "vis" { x * t / 60.0 } else { x }).or_else(|| (k == "cs").then(|| crate::ov_extra::avg(mine, "csm").map(|x| x * t / 60.0)).flatten());
                raw.push(v);
                let goal = b.as_ref().and_then(|b| live_value(d, b, k)).or(own.filter(|_| b.is_none()));
                Some(OvStat { label: ss(label), value: ss(perf_text(k, v)), goal: ss(goal.map(|x| perf_text(k, x)).unwrap_or_default()), tone: goal.map(|x| if v >= x { 1 } else { 2 }).unwrap_or(0) })
            })
            .collect();
        out.raw = raw;
    }
    Some(out)
}

const PITS: [(Tr, f32, f32); 8] = [(Tr("Dragon", "Dragon"), 0.6634, 0.7053), (Tr("Nashor", "Baron"), 0.3367, 0.3010), (Tr("Inhib top bleu", "Inhib top blue"), 0.0788, 0.7616), (Tr("Inhib mid bleu", "Inhib mid blue"), 0.2154, 0.7858), (Tr("Inhib bot bleu", "Inhib bot blue"), 0.2321, 0.9175), (Tr("Inhib top rouge", "Inhib top red"), 0.7573, 0.0870), (Tr("Inhib mid rouge", "Inhib mid red"), 0.7800, 0.2212), (Tr("Inhib bot rouge", "Inhib bot red"), 0.9149, 0.2446)];

pub fn map_marks(timers: &[(String, f64)], inhibs: &[(String, f64)], t: f64, epic: bool, area: &crate::screen::Area) -> Vec<OvMark> {
    timers
        .iter()
        .filter(|_| epic)
        .chain(inhibs)
        .filter(|x| x.1 > t)
        .filter_map(|(name, at)| {
            let p = PITS.iter().find(|p| p.0.get() == name)?;
            Some(OvMark { x: area.x + p.1 * area.w, y: area.y + p.2 * area.h, text: ss(mmss(at - t)), tone: i32::from(at - t <= 30.0) })
        })
        .collect()
}

type Seen = (f64, f64, std::collections::HashMap<String, Vec<f64>>);
static TREND: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);

pub fn trends(f: &Frame) -> Vec<slint::SharedString> {
    let mut lock = TREND.lock().unwrap();
    let s = lock.get_or_insert_with(Default::default);
    if f.t < s.0 {
        *s = Default::default();
    }
    s.0 = f.t;
    let add = s.2.is_empty() || f.t - s.1 >= 20.0;
    if add {
        s.1 = f.t;
    }
    f.perf
        .iter()
        .zip(&f.raw)
        .map(|(p, v)| {
            let l = s.2.entry(p.label.to_string()).or_default();
            if add {
                l.push(*v);
                if l.len() > 12 {
                    l.remove(0);
                }
            }
            ss(crate::page_profile::spark(l, 34.0, 14.0))
        })
        .collect()
}

pub fn sync<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    match old.as_any().downcast_ref::<VecModel<T>>() {
        Some(m) if m.row_count() == new.len() => {
            for (i, x) in new.into_iter().enumerate() {
                if m.row_data(i).as_ref() != Some(&x) {
                    m.set_row_data(i, x);
                }
            }
        }
        _ => set(ms(new)),
    }
}

pub fn fill(o: &OvG, f: Frame) {
    sync(o.get_objs(), f.objs, |m| o.set_objs(m));
    sync(o.get_dead(), f.dead, |m| o.set_dead(m));
    sync(o.get_perf(), f.perf, |m| o.set_perf(m));
    sync(o.get_jungle(), f.jungle, |m| o.set_jungle(m));
    o.set_perf_title(ss(f.perf_title));
    o.set_jungle_title(ss(f.jungle_title));
    let (a, b) = (slint::Color::from_rgb_u8(0x5b, 0x9d, 0xff), slint::Color::from_rgb_u8(0xff, 0x7a, 0x7f));
    let flip = settings().ov_real_sides && !f.blue;
    o.set_side_a(if flip { b } else { a });
    o.set_side_b(if flip { a } else { b });
    let [mine, foes] = f.drakes;
    sync(o.get_drakes_a(), mine.iter().map(ss).collect(), |m| o.set_drakes_a(m));
    sync(o.get_drakes_b(), foes.iter().map(ss).collect(), |m| o.set_drakes_b(m));
    sync(o.get_camps(), f.camps, |m| o.set_camps(m));
    o.set_skill(f.skill);
    o.set_goal_show(f.goal.is_some());
    o.set_goal(f.goal.unwrap_or_default());
    o.set_duel_show(f.duel.is_some());
    o.set_duel(f.duel.unwrap_or_default());
    o.set_buy_show(f.buy.is_some());
    if let Some(b) = f.buy {
        let old = o.get_buy();
        sync(old.parts.clone(), b.parts.iter().collect(), |_| {});
        sync(old.path.clone(), b.path.iter().collect(), |_| {});
        sync(old.tips.clone(), b.tips.iter().collect(), |_| {});
        let tips = if old.tips.row_count() == b.tips.row_count() { old.tips.clone() } else { b.tips.clone() };
        let b = OvBuy { tips, ..b };
        let keep = old.parts.row_count() == b.parts.row_count() && old.path.row_count() == b.path.row_count();
        o.set_buy(if keep { OvBuy { parts: old.parts, path: old.path, ..b } } else { b });
    }
}

pub fn fill_players(o: &OvG, d: Option<&DD>, list: &[crate::ov_extra::Pl]) {
    use crate::ov_extra::{team_rank, to_ov};
    sync(o.get_a(), to_ov(d, list, true), |m| o.set_a(m));
    sync(o.get_b(), to_ov(d, list, false), |m| o.set_b(m));
    o.set_rank_a(ss(team_rank(list, true)));
    o.set_rank_b(ss(team_rank(list, false)));
}

pub fn tab_worth(d: &DD, g: &Value, list: &[crate::ov_extra::Pl]) -> (Vec<OvMark>, f64, f64) {
    let players: &[Value] = g["allPlayers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let bag: std::collections::HashMap<i64, f64> = players.iter().map(|p| (champ_id(d, p["championName"].as_str().unwrap_or_default()), worth(d, p))).collect();
    let side = |ally: bool| list.iter().filter(move |p| p.ally == ally).map(|p| bag.get(&p.champ).copied());
    let my = players.iter().find(|p| p["riotId"] == g["activePlayer"]["riotId"]).and_then(|p| p["team"].as_str()).unwrap_or_default();
    let total = |mine: bool| players.iter().filter(|p| (p["team"].as_str() == Some(my)) == mine).map(|p| worth(d, p)).sum::<f64>();
    let rows = side(true).zip(side(false)).map(|(a, b)| a.zip(b).map(|(a, b)| gold_mark(a - b)).unwrap_or_default()).collect();
    (rows, total(true), total(false))
}

pub fn gold_mark(v: f64) -> OvMark {
    OvMark { text: ss(fr(v.abs().round() as i64)), tone: if v >= 0.0 { 1 } else { 2 }, ..Default::default() }
}

pub fn set_gold(o: &OvG, gold: Option<(Vec<OvMark>, f64, f64)>) {
    let (rows, a, b) = gold.unwrap_or_default();
    o.set_gold_a(ss(fr(a as i64)));
    o.set_gold_b(ss(fr(b as i64)));
    o.set_gold_gap(gold_mark(a - b));
    sync(o.get_gaps(), rows, |m| o.set_gaps(m));
}

pub fn hud_scale(cfg: &str) -> f32 {
    let g = cfg.lines().find_map(|l| l.trim().strip_prefix("GlobalScale=")).and_then(|x| x.trim().parse::<f32>().ok()).unwrap_or(0.5);
    1.0 + (g.clamp(0.0, 1.0) - 1.0) * 0.336
}

static SCALE: AtomicU32 = AtomicU32::new(0);

pub fn scale() -> f32 {
    match SCALE.load(Ordering::SeqCst) {
        0 => {
            let k = hud_scale(&std::fs::read_to_string("C:/Riot Games/League of Legends/Config/game.cfg").unwrap_or_default());
            SCALE.store(k.to_bits(), Ordering::SeqCst);
            k
        }
        b => f32::from_bits(b),
    }
}

static CFG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

async fn read_scale() {
    let Ok(dir) = crate::net::get("/data-store/v1/install-dir").await else { return };
    if let Some(cfg) = dir.as_str().and_then(|d| std::fs::read_to_string(format!("{d}/Config/game.cfg")).ok()) {
        SCALE.store(hud_scale(&cfg).to_bits(), Ordering::SeqCst);
        *CFG.lock().unwrap() = cfg;
    }
}

type Place = (i32, i32, u32, u32);
static PLACE: std::sync::Mutex<Option<Place>> = std::sync::Mutex::new(None);

fn game_screen() -> Option<Place> {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic};
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    [("RiotWindowClass", None), ("VALORANTUnrealWindow", None), ("RCLIENT", Some("League of Legends"))].into_iter().find_map(|(class, title)| unsafe {
        let (class, title) = (wide(class), title.map(wide));
        let h = FindWindowW(class.as_ptr(), title.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()));
        if h.is_null() || IsIconic(h) != 0 {
            return None;
        }
        let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        let r = (GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut m) != 0).then_some(m.rcMonitor)?;
        Some((r.left, r.top, (r.right - r.left) as u32, (r.bottom - r.top) as u32))
    })
}

fn put(win: &OverlayWindow, p: Place) {
    win.window().with_winit_window(|w: &winit::window::Window| {
        w.set_outer_position(winit::dpi::PhysicalPosition::new(p.0, p.1));
        let _ = w.request_inner_size(winit::dpi::PhysicalSize::new(p.2, p.3));
    });
}

fn follow_game(win: &OverlayWindow) {
    let Some(p) = game_screen().filter(|_| !crate::offscreen()) else { return };
    if PLACE.lock().unwrap().replace(p) == Some(p) {
        return;
    }
    put(win, p);
    let weak = win.as_weak();
    slint::Timer::single_shot(Duration::from_millis(75), move || {
        let p = *PLACE.lock().unwrap();
        if let (Some(win), Some(p)) = (weak.upgrade(), p) {
            put(&win, p);
        }
    });
    let weak = win.as_weak();
    slint::Timer::single_shot(Duration::from_millis(150), move || {
        if let Some(win) = weak.upgrade() {
            fit(&win);
        }
    });
}

fn ensure_window() {
    WIN.with(|w| {
        if let Some(win) = w.borrow().as_ref() {
            follow_game(win);
            return;
        }
        *PLACE.lock().unwrap() = None;
        crate::OVERLAY_NEXT.store(true, Ordering::SeqCst);
        let Ok(win) = OverlayWindow::new() else { return };
        win.global::<crate::Api>().on_img(|u, _| crate::load_img(&u));
        win.global::<OvG>().set_hidden(HIDDEN.load(Ordering::SeqCst));
        let _ = win.show();
        crate::OVERLAY_NEXT.store(false, Ordering::SeqCst);
        let weak = win.as_weak();
        slint::Timer::single_shot(Duration::from_millis(30), move || {
            let Some(win) = weak.upgrade() else { return };
            win.window().with_winit_window(|w: &winit::window::Window| {
                if crate::offscreen() {
                    w.set_outer_position(winit::dpi::PhysicalPosition::new(-20000, -20000));
                    let _ = w.request_inner_size(winit::dpi::PhysicalSize::new(1600, 900));
                } else if let Some(m) = w.primary_monitor() {
                    w.set_outer_position(m.position());
                    let _ = w.request_inner_size(m.size());
                }
                let _ = w.set_cursor_hittest(false);
            });
            fit(&win);
            let weak = win.as_weak();
            slint::Timer::single_shot(Duration::from_millis(150), move || {
                if let Some(win) = weak.upgrade() {
                    fit(&win);
                }
            });
            make_click_through(&win);
            *PLACE.lock().unwrap() = None;
            follow_game(&win);
        });
        *w.borrow_mut() = Some(win);
        crate::ov_extra::OPEN.store(true, Ordering::SeqCst);
    });
}

fn fit(win: &OverlayWindow) {
    use slint::platform::WindowEvent;
    let w = win.window();
    let size = w.size();
    let scale_factor = size.height as f32 / 1080.0;
    if scale_factor < 0.3 {
        return;
    }
    w.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });
    w.dispatch_event(WindowEvent::Resized { size: slint::LogicalSize::new(size.width as f32 / scale_factor, 1080.0) });
}

fn make_click_through(win: &OverlayWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT};
    let _ = win;
    let title: Vec<u16> = "Kairo overlay\0".encode_utf16().collect();
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if !h.is_null() {
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            SetWindowLongW(h, GWL_EXSTYLE, (ex | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as i32);
        }
    }
}

fn catch_clicks(on: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_TRANSPARENT};
    let title: Vec<u16> = "Kairo overlay\0".encode_utf16().collect();
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if !h.is_null() {
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            SetWindowLongW(h, GWL_EXSTYLE, (if on { ex & !WS_EX_TRANSPARENT } else { ex | WS_EX_TRANSPARENT }) as i32);
        }
    }
}

pub fn overlay_styles() -> Option<u32> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowLongW, GWL_EXSTYLE};
    let title: Vec<u16> = "Kairo overlay\0".encode_utf16().collect();
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if h.is_null() {
            None
        } else {
            Some(GetWindowLongW(h, GWL_EXSTYLE) as u32)
        }
    }
}

pub fn snapshot_overlay(path: &str) {
    WIN.with(|w| {
        if let Some(win) = w.borrow().as_ref() {
            if let Ok(s) = win.window().take_snapshot() {
                let _ = image::save_buffer(path, s.as_bytes(), s.width(), s.height(), image::ColorType::Rgba8);
            }
        }
    });
}

pub fn set_augs(o: &OvG, augs: Vec<OvAugs>) {
    let old = o.get_augs();
    let sig = |g: &OvAugs| g.rows.iter().map(|r| r.name).collect::<Vec<_>>();
    if old.iter().map(|g| sig(&g)).ne(augs.iter().map(sig)) {
        o.set_augs(ms(augs));
    }
}

fn with_win(f: impl FnOnce(&OverlayWindow, &OvG)) {
    WIN.with(|w| {
        if let Some(win) = w.borrow().as_ref() {
            f(win, &win.global::<OvG>());
        }
    });
}

pub static SELECT: AtomicBool = AtomicBool::new(false);
pub static VALO: AtomicBool = AtomicBool::new(false);
pub static VALO_PICK: AtomicBool = AtomicBool::new(false);
pub static ON_CLOSE: AtomicBool = AtomicBool::new(false);
pub static ON_GRIP: AtomicBool = AtomicBool::new(false);
pub static CATCH: AtomicBool = AtomicBool::new(false);
pub static HIDDEN: AtomicBool = AtomicBool::new(false);

fn set_mode(o: &OvG, mode: &str) {
    SELECT.store(mode == "select", Ordering::SeqCst);
    VALO.store(mode == "valo", Ordering::SeqCst);
    o.set_mode(ss(mode));
}

pub fn drag_to(from: f32, by: f32, free: f32) -> f32 {
    if free < 1.0 {
        return from;
    }
    (from + by / free).clamp(0.0, 1.0)
}

pub fn grab(on: bool) {
    with_win(|_, o| {
        if on {
            GRAB.set(Some((o.get_mx(), o.get_my(), o.get_pos_valo())));
        } else if let Some((_, _, old)) = GRAB.take() {
            let p = o.get_pos_valo();
            if (p.x, p.y) != (old.x, old.y) {
                crate::ov_extra::set_pos("valo", p.x, p.y);
                apply_pos(o);
            }
        }
        o.set_grab(on);
    });
    if !on {
        crate::with_app(|a| {
            if a.page() == "v-overlays" {
                crate::page_misc::render_overlays(a);
            }
        });
    }
}

pub fn set_mouse(x: i32, y: i32, pointer: bool) {
    WIN.with(|w| {
        if let Some(win) = w.borrow().as_ref() {
            let (at, k) = (win.window().position(), win.window().scale_factor());
            let o = win.global::<OvG>();
            o.set_mx((x - at.x) as f32 / k);
            o.set_my((y - at.y) as f32 / k);
            o.set_pointer(pointer);
            let held = GRAB.with(|g| {
                let now = g.take();
                g.set(now.clone());
                now
            });
            if let Some((mx, my, p)) = &held {
                let x = drag_to(p.x, o.get_mx() - mx, win.get_free_w());
                let y = drag_to(p.y, o.get_my() - my, win.get_free_h());
                o.set_pos_valo(OvPos { x, y, ..p.clone() });
            }
            let close = win.get_close_over();
            let grip = held.is_some() || win.get_grip_over();
            ON_CLOSE.store(close, Ordering::SeqCst);
            ON_GRIP.store(grip, Ordering::SeqCst);
            if CATCH.swap(close || grip, Ordering::SeqCst) != (close || grip) {
                catch_clicks(close || grip);
            }
        }
    });
}

#[cfg(feature = "e2e")]
pub fn drag_check(dx: i32, dy: i32) -> Result<String, String> {
    let mut place = None;
    let mut before = (0.0, 0.0);
    with_win(|win, o| {
        let (at, k, p) = (win.window().position(), win.window().scale_factor(), o.get_pos_valo());
        o.set_front(true);
        before = (p.x, p.y);
        place = Some((at.x + ((win.get_free_w() * p.x + 60.0) * k) as i32, at.y + ((win.get_free_h() * p.y + 14.0) * k) as i32));
    });
    let (x, y) = place.ok_or("panneau absent")?;
    set_mouse(x, y, true);
    if !ON_GRIP.load(Ordering::SeqCst) {
        return Err("la poignée ne répond pas".into());
    }
    grab(true);
    set_mouse(x + dx, y + dy, true);
    grab(false);
    let after = crate::ov_extra::pos("valo");
    set_mouse(0, 0, false);
    if after == before { Err("le panneau n'a pas bougé".into()) } else { Ok(format!("{before:?} vers {after:?}")) }
}

pub fn set_tab(down: bool) {
    with_win(|_, o| o.set_tab(down));
}

pub fn set_front(on: bool) {
    with_win(|_, o| o.set_front(on));
}

pub fn set_keys(hidden: bool, hold: bool, scout: bool) {
    HIDDEN.store(hidden, Ordering::SeqCst);
    with_win(|_, o| {
        o.set_hidden(hidden);
        o.set_hold(hold);
        if !scout {
            o.set_scout(OvScout::default());
        }
    });
}

pub fn set_scout(p: OvScout) {
    with_win(|_, o| {
        if o.get_scout() != p {
            o.set_scout(p);
        }
    });
}

pub fn show_select(runes: OvRunes, title: &str, draft: Vec<OvPart>) {
    let s = settings();
    if !s.ov_enabled || !(s.ov_runes || s.ov_draft) {
        return;
    }
    ensure_window();
    with_win(|_, o| {
        apply_pos(o);
        set_mode(o, "select");
        o.set_runes(if s.ov_runes { runes } else { OvRunes::default() });
        o.set_draft_title(ss(title));
        sync(o.get_draft(), if s.ov_draft { draft } else { vec![] }, |m| o.set_draft(m));
    });
}

fn in_valo() -> bool {
    let mut on = false;
    with_win(|_, o| on = o.get_mode() == "valo");
    on
}

pub fn show_valo(v: Option<crate::VLiveData>, open: bool) {
    let s = settings();
    let Some(v) = v.filter(|_| s.ov_enabled && s.ov_valo) else {
        if in_valo() {
            close_window();
        }
        return;
    };
    ensure_window();
    with_win(|_, o| {
        let at = o.get_pos_valo();
        apply_pos(o);
        if o.get_grab() {
            o.set_pos_valo(at);
        }
        set_mode(o, "valo");
        VALO_PICK.store(open, Ordering::SeqCst);
        o.set_valo(v);
        o.set_valo_open(open);
    });
}

pub fn end_select() {
    let mut on = false;
    with_win(|_, o| on = o.get_mode() == "select");
    if on {
        close_window();
    }
}

pub fn selecting() -> bool {
    let s = settings();
    s.ov_enabled && (s.ov_runes || s.ov_draft)
}

pub fn refresh_pos() {
    with_win(|_, o| apply_pos(o));
}

pub fn apply_pos(o: &OvG) {
    let cfg = settings();
    let p = |k: &str| {
        let (x, y) = crate::ov_extra::pos(k);
        let s = &cfg;
        OvPos { x, y, size: s.ov_size.get(k).copied().unwrap_or(100) as f32 / 100.0, show: match s.ov_show.get(k).map(String::as_str) { Some("tab") => 1, Some("key") => 2, _ => 0 } }
    };
    o.set_bg(cfg.ov_bg as f32 / 100.0);
    o.set_yield(cfg.ov_yield);
    o.set_cards_back(cfg.ov_cards_back);
    o.set_clock_back(cfg.ov_clock_back);
    o.set_strips(cfg.ov_strips);
    o.set_perf_head(cfg.ov_head);
    o.set_arrows(cfg.ov_arrows);
    o.set_tab_cards(cfg.ov_tab);
    o.set_skill_size(cfg.ov_size.get("skill").copied().unwrap_or(100) as f32 / 100.0);
    o.set_skill_color(match cfg.ov_skill_color.as_str() {
        "blanc" => slint::Color::from_rgb_u8(0xff, 0xff, 0xff),
        "jaune" => slint::Color::from_rgb_u8(0xff, 0xd8, 0x4d),
        _ => slint::Color::from_rgb_u8(0xff, 0x8a, 0x3d),
    });
    o.set_pos_valo(p("valo"));
    o.set_pos_runes(p("runes"));
    o.set_pos_draft(p("draft"));
    o.set_pos_top(p("top"));
    o.set_pos_perf(p("perf"));
    o.set_pos_buy(p("buy"));
    o.set_pos_jungle(p("jungle"));
    o.set_pos_aram(p("aram"));
    o.set_pos_goal(p("goal"));
    o.set_pos_duel(p("duel"));
    o.set_k(scale());
}

thread_local! {
    static DUELS: RefCell<(String, Vec<crate::bilan::Fact>)> = RefCell::default();
}

fn own_duel(list: &[crate::ov_extra::Pl], champ: i64, foe: i64) -> crate::suivi::Duel {
    let key: String = list.iter().map(|p| format!("{}{}", p.puuid, p.champ)).chain([format!("-{champ}-{foe}")]).collect();
    let puuid = list.iter().find(|p| p.me).map(|p| p.puuid.clone()).unwrap_or_default();
    DUELS.with(|l| {
        let mut l = l.borrow_mut();
        if l.0 != key {
            *l = (key.clone(), vec![]);
            if !puuid.is_empty() {
                spawn(async move {
                    let facts: Vec<_> = crate::page_matchups::own_facts(&puuid, champ).await.into_iter().map(|f| crate::bilan::Fact { full: None, ..f }).collect();
                    let _ = slint::invoke_from_event_loop(move || {
                        DUELS.with(|l| {
                            let mut l = l.borrow_mut();
                            if l.0 == key {
                                l.1 = facts;
                            }
                        });
                    });
                });
            }
        }
        crate::suivi::duel(&l.1, champ, foe)
    })
}

fn load_duel(d: Option<&DD>, list: &[crate::ov_extra::Pl]) -> String {
    let Some(me) = list.iter().find(|p| p.me && p.champ > 0 && !p.pos.is_empty()) else { return String::new() };
    let Some(foe) = list.iter().find(|p| !p.ally && p.champ > 0 && p.pos == me.pos) else { return String::new() };
    let line = own_duel(list, me.champ, foe.champ).line();
    if line.is_empty() {
        return line;
    }
    let name = d.and_then(|d| d.champs.get(&foe.champ)).map_or(tr!("ton adversaire", "your opponent"), |c| c.name.as_str());
    tf!("Contre {name} : {line}", "Against {name}: {line}")
}

pub fn show_loading(d: Option<&DD>, list: &[crate::ov_extra::Pl]) {
    if !settings().ov_enabled || !settings().ov_loading || list.is_empty() {
        return close_window();
    }
    ensure_window();
    with_win(|_, o| {
        apply_pos(o);
        set_mode(o, "loading");
        o.set_load_duel(ss(load_duel(d, list)));
        fill_players(o, d, list);
    });
}

pub fn set_marks(o: &OvG, champ: &str, face: &str, cards: Vec<OvMark>, relics: Vec<OvMark>) {
    o.set_aug_champ(ss(champ));
    o.set_aug_face(ss(face));
    if !o.get_cards().iter().eq(cards.iter().cloned()) {
        o.set_cards(ms(cards));
    }
    if !o.get_relics().iter().eq(relics.iter().cloned()) {
        o.set_relics(ms(relics));
    }
}

pub fn relic_marks(area: &crate::screen::Area, list: &[crate::screen::Relic; 4], t: f64) -> Vec<OvMark> {
    crate::screen::RELICS
        .iter()
        .zip(list)
        .filter_map(|((x, y), r)| {
            let left = r.left(t)?;
            Some(OvMark { x: area.x + x * area.w, y: area.y + (y + 0.065) * area.h, text: ss(mmss(left)), tone: i32::from(left <= 15.0) })
        })
        .collect()
}

#[derive(Default)]
struct CardWatch {
    last: Vec<crate::screen::Card>,
    shown: Vec<crate::screen::Card>,
    miss: u8,
}

impl CardWatch {
    fn step(&mut self, now: Vec<crate::screen::Card>) {
        let same = |a: &[crate::screen::Card], b: &[crate::screen::Card]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.key == q.key && (p.x - q.x).abs() < 0.01);
        if now.is_empty() {
            self.miss = self.miss.saturating_add(1);
            if self.miss >= 2 {
                self.shown.clear();
            }
        } else {
            self.miss = 0;
            if same(&now, &self.last) {
                self.shown = now.clone();
            } else if !same(&now, &self.shown) {
                self.shown.clear();
            }
        }
        self.last = now;
    }
}

pub fn show_game(f: Option<Frame>, d: Option<&DD>, list: &[crate::ov_extra::Pl], augs: Vec<OvAugs>) {
    let Some(f) = f else {
        with_win(|_, o| set_mode(o, ""));
        return;
    };
    ensure_window();
    with_win(|_, o| {
        apply_pos(o);
        set_mode(o, "game");
        let lines = trends(&f);
        sync(o.get_trends(), lines, |m| o.set_trends(m));
        fill(o, f);
        fill_players(o, d, list);
        set_augs(o, augs);
    });
}

pub fn loading(g: &Value) -> bool {
    g["gameData"]["gameTime"].as_f64().unwrap_or(0.0) < 1.0 && g["events"]["Events"].as_array().is_none_or(|e| e.is_empty())
}

pub fn close_window() {
    WIN.with(|w| {
        if let Some(win) = w.borrow_mut().take() {
            crate::ov_extra::OPEN.store(false, Ordering::SeqCst);
            for x in [&SELECT, &VALO, &VALO_PICK, &ON_CLOSE, &ON_GRIP, &CATCH] {
                x.store(false, Ordering::SeqCst);
            }
            GRAB.set(None);
            let _ = win.hide();
        }
    });
}

pub fn bump() {
    WIN.with(|w| {
        if let Some(win) = w.borrow().as_ref() {
            let api = win.global::<crate::Api>();
            api.set_rev(api.get_rev() + 1);
        }
    });
}

pub fn start() {
    spawn(async {
        let mut d: Option<Arc<DD>> = None;
        let mut skills: Option<Skills> = None;
        let mut aug: Option<crate::ov_extra::AugSet> = None;
        let mut watch = CardWatch::default();
        let mut relics = [crate::screen::Relic::default(); 4];
        let mut idle = 0u32;
        let mut tick = 0u32;
        loop {
            let g = if let Ok(path) = std::env::var("KAIRO_FAKE_LIVE") { std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()) } else { live("allgamedata").await.ok() };
            let phase = if g.is_some() { None } else { crate::net::get("/lol-gameflow/v1/gameflow-phase").await.ok() };
            let playing = g.is_some() || phase.as_ref().and_then(|v| v.as_str()).is_some_and(|p| p == "InProgress" || p == "GameStart");
            if !playing {
                idle += 1;
                tick = 0;
                if idle == 2 {
                    let _ = slint::invoke_from_event_loop(|| {
                        if !in_valo() {
                            close_window();
                        }
                    });
                }
                skills = None;
                d = None;
                *NOW.lock().unwrap() = None;
                watch = CardWatch::default();
                relics = Default::default();
                tokio::time::sleep(Duration::from_secs(if phase.is_none() && idle > 5 { 4 } else { 1 })).await;
                continue;
            }
            idle = 0;
            if d.is_none() {
                d = ddragon().await.ok();
            }
            if tick == 0 {
                read_scale().await;
            }
            let g = g.filter(|g| !loading(g));
            if g.is_none() || tick % 15 == 0 {
                crate::ov_extra::refresh_lobby().await;
            }
            tick = tick.wrapping_add(1);
            let Some(g) = g else {
                let (dd, list) = (d.clone(), crate::ov_extra::lobby().list);
                let _ = slint::invoke_from_event_loop(move || show_loading(dd.as_deref(), &list));
                tokio::time::sleep(Duration::from_millis(400)).await;
                continue;
            };
            if let (Some(dd), Some((key, champ_name, map))) = (&d, wants_of(&g)) {
                let same = skills.as_ref().filter(|s| s.key == key);
                let tries = same.map_or(0, |s| s.tries);
                if same.is_none_or(|s| s.order.is_empty() && s.tries < 8 && tick >= s.again) {
                    let champ = champ_id(dd, &champ_name);
                    let aram = map == 12;
                    let pos = g["allPlayers"].as_array().and_then(|l| l.iter().find(|p| p["riotId"] == g["activePlayer"]["riotId"])).and_then(|p| p["position"].as_str()).unwrap_or_default().to_string();
                    let b = opgg_build(dd, champ, if aram { Some("mid") } else if pos.is_empty() { None } else { Some(&pos) }, if aram { "aram" } else { "ranked" }, &settings().rank_filter).await.ok().flatten();
                    let b = match b {
                        None if same.is_some_and(|s| s.items.is_empty()) => crate::build_data::my_build(dd, champ, map).await.ok().flatten(),
                        b => b,
                    };
                    let (tries, again) = (tries + 1, tick + 15);
                    let before = skills.take().filter(|s| s.key == key);
                    skills = Some(match b {
                        Some(b) => {
                            let (first, then) = if b.source == "opgg" { (&b.order, &b.core) } else { (&b.core, &b.order) };
                            let mut items: Vec<i64> = first.first().copied().into_iter().collect();
                            items.extend(b.extra.as_ref().and_then(|x| x.boots.first()).copied());
                            items.extend(first.iter().skip(1));
                            items.extend(then.iter().filter(|i| dd.items.get(i).is_some_and(|x| x.total >= 2000)));
                            let mut seen = std::collections::HashSet::new();
                            items.retain(|i| seen.insert(*i));
                            let pool = b.extra.iter().flat_map(|x| x.fourth.iter().chain(&x.fifth).chain(&x.sixth)).flat_map(|o| o.ids.iter().copied()).chain(b.extra.iter().flat_map(|x| x.boots.iter().copied())).filter(|i| dd.items.contains_key(i)).collect();
                            Skills { key: key.clone(), order: b.skills.clone(), items, pool, tries, again }
                        }
                        None => Skills { key, tries, again, ..before.unwrap_or_default() },
                    });
                }
            }
            *NOW.lock().unwrap() = d.as_ref().zip(skills.as_ref()).and_then(|(d, k)| now_of(&g, d, k));
            let cfg = in_map(settings(), g["gameData"]["mapNumber"].as_i64().unwrap_or(0));
            let mayhem = g["gameData"]["mapNumber"].as_i64() == Some(12) && g["gameData"]["gameMode"].as_str().is_some_and(|m| m != "ARAM");
            let me = g["allPlayers"].as_array().and_then(|l| l.iter().find(|p| p["riotId"] == g["activePlayer"]["riotId"]));
            let pick = me.is_some_and(|m| crate::ov_extra::choosing(g["gameData"]["gameTime"].as_f64().unwrap_or(0.0), m["isDead"] == true, m["level"].as_i64().unwrap_or(0)));
            let augs = match (&d, mayhem && cfg.ov_aram && pick, my_champ(&g)) {
                (Some(dd), true, Some(name)) => {
                    let id = champ_id(dd, &name);
                    if aug.as_ref().is_none_or(|a| a.champ != id || a.tiers.is_empty()) {
                        aug = Some(crate::ov_extra::aug_set(id).await);
                    }
                    crate::ov_extra::warm_general(dd);
                    let set = aug.clone().unwrap_or_default();
                    Some((set, crate::ov_extra::aug_art().await))
                }
                _ => None,
            };
            let now = g["gameData"]["gameTime"].as_f64().unwrap_or(0.0);
            let names = augs.as_ref().map(|a| a.0.names.clone());
            let area = (g["gameData"]["mapNumber"].as_i64() == Some(12) && cfg.ov_enabled && cfg.ov_relics).then(|| crate::screen::minimap(&CFG.lock().unwrap(), crate::screen::aspect()));
            let (cards, map) = tokio::task::spawn_blocking(move || {
                if !crate::ov_extra::game_front() {
                    return (None, None);
                }
                (names.map(|n| crate::screen::cards(&n)), area.and_then(|a| crate::screen::grab(&a, 1080).map(|s| (crate::screen::relics_seen(&s), a))))
            })
            .await
            .unwrap_or_default();
            watch.step(cards.unwrap_or_default());
            let marks = augs.as_ref().map(|a| crate::ov_extra::card_marks(&watch.shown, &a.0)).unwrap_or_default();
            let soins = map
                .map(|(seen, area)| {
                    relics.iter_mut().zip(seen).for_each(|(r, here)| r.step(here, now));
                    relic_marks(&area, &relics, now)
                })
                .unwrap_or_default();
            if let Some(dd) = &d {
                crate::ov_extra::live_names(&g, dd);
            }
            let list = crate::ov_extra::lobby().list;
            let (dd, sk) = (d.clone(), skills.clone());
            let wait = if pick && mayhem && cfg.ov_aram { 400 } else { 1000 };
            let _ = slint::invoke_from_event_loop(move || {
                let mine = list.iter().find(|p| p.me).and_then(|p| p.info.as_ref()).map(|i| i.games.clone()).unwrap_or_default();
                let gold = dd.as_ref().filter(|_| cfg.ov_worth).map(|d| tab_worth(d, &g, &list));
                with_win(|_, o| set_gold(o, gold));
                if let (true, Some(d)) = (crate::ov_extra::SCOUT.load(Ordering::SeqCst), dd.as_ref()) {
                    set_scout(crate::ov_extra::scout(d, &g, &list));
                }
                let augs = augs.map(|(l, art)| crate::ov_extra::aug_groups(&l.best, &art, 4)).unwrap_or_default();
                let champ = my_champ(&g).unwrap_or_default();
                let face = dd.as_ref().map(|d| img_champ(d, champ_id(d, &champ))).unwrap_or_default();
                with_win(|_, o| set_marks(o, &champ, &face, marks, soins));
                let frame = build_frame(&g, dd.as_deref(), sk.as_ref(), &mine, &cfg).map(|f| {
                    let ward = crate::ov_carnet::ward_seen(&g);
                    let goal = crate::suivi::goal_saved().filter(|_| cfg.ov_target).and_then(|x| crate::ov_carnet::goal_view(&x, &g, ward));
                    let duel = dd.as_deref().filter(|_| crate::ov_carnet::duel_time(&cfg, now)).and_then(|d| {
                        let (champ, foe) = crate::ov_carnet::rivals(&g, d)?;
                        crate::ov_carnet::duel_view(&own_duel(&list, champ, foe), d)
                    });
                    Frame { goal, duel, ..f }
                });
                show_game(frame, dd.as_deref(), &list, augs);
            });
            tokio::time::sleep(Duration::from_millis(wait)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game(t: f64, events: Value) -> Value {
        json!({"gameData": {"gameTime": t, "mapNumber": 11}, "events": {"Events": events}, "activePlayer": {"riotId": "me#1", "level": 4, "currentGold": 500.4, "abilities": {"Q": {"abilityLevel": 1}, "W": {"abilityLevel": 1}, "E": {"abilityLevel": 1}, "R": {"abilityLevel": 0}}},
            "allPlayers": [
                {"riotId": "me#1", "team": "ORDER", "championName": "Ahri", "position": "MIDDLE", "level": 4, "items": [{"itemID": 1, "count": 1}], "scores": {"kills": 1, "deaths": 2, "assists": 3, "creepScore": 40}},
                {"riotId": "x#1", "team": "CHAOS", "championName": "Yasuo", "position": "MIDDLE", "level": 3, "isDead": true, "respawnTimer": 12.2, "items": [], "scores": {"creepScore": 30}}
            ]})
    }

    fn dd() -> DD {
        let mut d = DD::default();
        d.items.insert(1, crate::lol::Item { name: "A".into(), total: 400, ..Default::default() });
        d.items.insert(2, crate::lol::Item { name: "Rabadon".into(), total: 3600, from: vec![1], ..Default::default() });
        d.champs.insert(157, crate::lol::Champ { id: "Yasuo".into(), name: "Yasuo".into(), ..Default::default() });
        d.champs.insert(103, crate::lol::Champ { id: "Ahri".into(), name: "Ahri".into(), ..Default::default() });
        d
    }

    #[test]
    fn timers() {
        let (t, _) = objectives(&game(100.0, json!([])), 100.0);
        assert_eq!(t, vec![("Dragon".to_string(), 300.0), ("Larves".to_string(), 360.0)]);
        let (t, _) = objectives(&game(1100.0, json!([{"EventName": "DragonKill", "EventTime": 900.0}])), 1100.0);
        assert_eq!(t, vec![("Dragon".to_string(), 1200.0), ("Héraut".to_string(), 900.0), ("Nashor".to_string(), 1200.0)]);
        let (_, i) = objectives(&game(100.0, json!([{"EventName": "InhibKilled", "EventTime": 50.0, "InhibKilled": "Barracks_T1_C1"}])), 100.0);
        assert_eq!(i, vec![("Inhib mid bleu".to_string(), 350.0)]);
    }

    #[test]
    fn dragons_go_to_the_killer_team() {
        let mut g = game(1000.0, json!([{"EventName": "DragonKill", "EventTime": 400.0, "KillerName": "moi", "DragonType": "Fire"}, {"EventName": "DragonKill", "EventTime": 800.0, "KillerName": "lui", "DragonType": "Air"}]));
        g["allPlayers"][0]["riotIdGameName"] = json!("moi");
        g["allPlayers"][1]["riotIdGameName"] = json!("lui");
        assert_eq!((drakes(&g, "ORDER"), drakes(&g, "CHAOS")), (vec!["Fire".to_string()], vec!["Air".to_string()]));
    }

    #[test]
    fn map_shows_running_inhibs() {
        let area = crate::screen::Area { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
        let l = |n: &str, t: f64| vec![(n.to_string(), t)];
        let m = map_marks(&l("Dragon", 90.0), &l("Inhib mid bleu", 100.0), 80.0, false, &area);
        assert_eq!(m.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(), ["0:20"]);
        assert_eq!(map_marks(&l("Dragon", 90.0), &[], 80.0, true, &area).len(), 1);
    }

    #[test]
    fn frame() {
        let d = dd();
        let s = Skills { key: "k".into(), order: vec![1, 2, 3, 1], items: vec![1, 2], ..Default::default() };
        let cfg = Settings { ov_soon: false, ov_item: true, ov_skill: true, ov_deaths: true, ov_perf: ["csm", "cs", "gpm", "kp", "kda", "lvl"].map(String::from).to_vec(), ..Default::default() };
        let f = build_frame(&game(280.0, json!([])), Some(&d), Some(&s), &[], &cfg).unwrap();
        assert_eq!((f.objs[0].time.as_str(), f.objs[0].state), ("0:20", 1));
        assert_eq!(f.skill, 1);
        assert_eq!(f.dead.len(), 1);
        assert_eq!(f.perf_title, "contre Yasuo");
        assert_eq!(f.perf.iter().find(|x| x.label == "Niveau").map(|x| (x.value.to_string(), x.goal.to_string(), x.tone)), Some(("4".into(), "3".into(), 1)));
        assert!(build_frame(&json!({"allPlayers": []}), Some(&d), None, &[], &cfg).is_none());
        let fixed = |on: bool| build_frame(&game(280.0, json!([])), Some(&d), Some(&s), &[], &Settings { ov_item: true, ov_fixed: on, ..Default::default() }).unwrap().buy.unwrap();
        assert_eq!((fixed(true).name.as_str(), fixed(true).why.as_str(), fixed(false).name.as_str()), ("Rabadon", "", "Rabadon"));
    }

    #[test]
    fn next_item_counts_owned_parts() {
        let d = dd();
        assert_eq!(left_to_pay(&d, 2, &mut vec![1]), 3200);
        let b = buy_view(&d, &[1, 2], &[1], 500).unwrap();
        assert_eq!((b.name.as_str(), b.note.as_str(), b.ready), ("Rabadon", "encore 2\u{202f}700 or", false));
        assert!(buy_view(&d, &[1], &[1], 500).is_none());
    }

    #[test]
    fn aram_keeps_only_its_own_overlays() {
        let on = in_map(Settings::default(), 11);
        assert!(on.ov_timers && on.ov_bench && on.ov_item);
        let s = in_map(Settings::default(), 12);
        assert!(s.ov_aram && s.ov_relics && !(s.ov_timers || s.ov_deaths || s.ov_item || s.ov_bench || s.ov_skill || s.ov_jungle || s.ov_minimap));
        assert!(in_map(Settings { ov_aram_only: false, ..Default::default() }, 12).ov_bench);
    }

    #[test]
    fn cards_need_two_looks() {
        let c = |k: &str| vec![crate::screen::Card { key: k.into(), x: 0.5, y: 0.8, pitch: 0.2 }];
        let mut w = CardWatch::default();
        w.step(c("a"));
        assert!(w.shown.is_empty());
        w.step(c("a"));
        assert_eq!(w.shown, c("a"));
        w.step(vec![]);
        assert_eq!(w.shown, c("a"));
        w.step(c("b"));
        assert!(w.shown.is_empty());
        w.step(c("b"));
        w.step(vec![]);
        w.step(vec![]);
        assert!(w.shown.is_empty());
    }

    #[test]
    fn dragging_stays_on_screen() {
        assert_eq!((drag_to(0.5, 100.0, 1000.0), drag_to(0.9, 500.0, 1000.0), drag_to(0.1, -500.0, 1000.0), drag_to(0.4, 50.0, 0.0)), (0.6, 1.0, 0.0, 0.4));
    }

    #[test]
    fn hud() {
        assert!((hud_scale("[HUD]\r\nGlobalScale=0.3300\r\n") - 0.775).abs() < 0.002);
        assert!(loading(&json!({"gameData": {"gameTime": 0.0}, "events": {"Events": []}})));
        assert!(!loading(&json!({"gameData": {"gameTime": 40.0}, "events": {"Events": []}})));
    }
}
