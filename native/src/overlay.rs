use crate::jungle::route;
use crate::lol::{ddragon, img_champ, img_item, DD};
use crate::net::live;
use crate::opgg::{champ_id, opgg_build};
use crate::store::{settings, Settings};
use crate::text::{fr, mmss};
use crate::{ms, spawn, ss, OvAugs, OvBuy, OvG, OvObj, OvPart, OvPos, OvStat, OverlayWindow};
use serde_json::Value;
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

const DRAGON_FIRST: f64 = 300.0;
const DRAGON_RESPAWN: f64 = 300.0;
const ELDER_RESPAWN: f64 = 360.0;
const BARON_FIRST: f64 = 1200.0;
const BARON_RESPAWN: f64 = 360.0;
const INHIB_RESPAWN: f64 = 300.0;
const ALERT: f64 = 30.0;
const KEYS: [&str; 4] = ["Q", "W", "E", "R"];
const CD: &str = "https://raw.communitydragon.org/latest/";

thread_local! {
    static WIN: RefCell<Option<OverlayWindow>> = const { RefCell::new(None) };
}

#[derive(Clone, Default)]
pub struct Skills {
    pub key: String,
    pub order: Vec<i64>,
    pub items: Vec<i64>,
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
    } else if l.starts_with("Nashor") {
        icon_baron()
    } else {
        icon_inhib()
    }
}

fn period(l: &str) -> f64 {
    if l.starts_with("Dragon") {
        DRAGON_RESPAWN
    } else if l.starts_with("Nashor") {
        BARON_RESPAWN
    } else {
        INHIB_RESPAWN
    }
}

pub const PERF_STATS: [(&str, &str); 9] = [("csm", "CS/min"), ("cs", "CS"), ("gpm", "Or/min"), ("worth", "Objets"), ("kp", "Particip."), ("kda", "KDA"), ("lvl", "Niveau"), ("vis", "Vision"), ("diff", "Écart équipe")];
pub const PERF_MAX: usize = 6;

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
}

fn soul(g: &Value, events: &[Value]) -> bool {
    let players = g["allPlayers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let team = |killer: &Value| players.iter().find(|p| !killer.is_null() && (p["riotIdGameName"] == *killer || p["summonerName"] == *killer)).and_then(|p| p["team"].as_str());
    let kills: Vec<&str> = events.iter().filter(|e| e["EventName"] == "DragonKill").filter_map(|e| team(&e["KillerName"])).collect();
    ["ORDER", "CHAOS"].iter().any(|t| kills.iter().filter(|k| *k == t).count() >= 4)
}

pub fn objectives(g: &Value, t: f64) -> (Vec<(String, f64)>, Vec<(String, f64)>) {
    let sr = g["gameData"]["mapNumber"].as_i64() == Some(11);
    let events: &[Value] = g["events"]["Events"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let last = |name: &str| events.iter().filter(|e| e["EventName"] == name).filter_map(|e| e["EventTime"].as_f64()).next_back();
    let mut timers = vec![];
    if sr {
        let wait = if soul(g, events) { ELDER_RESPAWN } else { DRAGON_RESPAWN };
        timers.push(("Dragon".to_string(), last("DragonKill").map(|x| x + wait).unwrap_or(DRAGON_FIRST)));
        if t >= BARON_FIRST - 120.0 {
            timers.push(("Nashor".to_string(), last("BaronKill").map(|x| x + BARON_RESPAWN).unwrap_or(BARON_FIRST)));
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
            (format!("Inhib {lane}{}", if name.contains("_T1_") { "bleu" } else { "rouge" }), e["EventTime"].as_f64().unwrap_or(0.0) + INHIB_RESPAWN)
        })
        .collect();
    (timers, inhibs)
}

fn my_champ(g: &Value) -> Option<String> {
    let id = g["activePlayer"]["riotId"].as_str()?;
    g["allPlayers"].as_array()?.iter().find(|p| p["riotId"] == id)?["championName"].as_str().map(String::from)
}

pub fn wants_of(g: &Value) -> Option<(String, String, i64)> {
    let cfg = settings();
    if !(cfg.ov_skill || cfg.ov_item) {
        return None;
    }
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

pub fn buy_view(d: &DD, path: &[i64], owned: &[i64], gold: i64) -> Option<OvBuy> {
    let boots = |id: &i64| d.items.get(id).is_some_and(|x| x.tags.iter().any(|t| t == "Boots") && x.total > 300);
    let has = |id: &i64| owned.contains(id) || (boots(id) && owned.iter().any(boots));
    let next = *path.iter().find(|id| !has(id))?;
    let it = d.items.get(&next)?;
    let left = left_to_pay(d, next, &mut owned.to_vec());
    let mut bag = owned.to_vec();
    let parts = it
        .from
        .iter()
        .map(|id| {
            let cost = left_to_pay(d, *id, &mut bag);
            OvPart { icon: ss(img_item(d, *id)), text: ss(if cost == 0 { String::new() } else { fr(cost) }), state: if cost == 0 { 2 } else if cost <= gold { 1 } else { 0 } }
        })
        .collect();
    Some(OvBuy {
        icon: ss(img_item(d, next)),
        name: ss(&it.name),
        note: ss(if left <= gold { "Tu peux l'acheter".to_string() } else { format!("encore {} or", fr(left - gold)) }),
        ready: left <= gold,
        bar: if left > 0 { (gold as f32 / left as f32).min(1.0) } else { 1.0 },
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
        "csm" | "kda" => format!("{v:.1}").replace('.', ","),
        "worth" => format!("{:.1}k", v / 1000.0).replace('.', ","),
        "kp" => format!("{v:.0}%"),
        _ => format!("{v:.0}"),
    }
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
    let (timers, inhibs) = objectives(g, t);
    if cfg.ov_timers {
        out.objs = timers
            .iter()
            .chain(inhibs.iter())
            .map(|x| {
                let left = x.1 - t;
                let soon = cfg.ov_alerts && left > 0.0 && left <= ALERT && !x.0.starts_with("Inhib");
                OvObj { icon: ss(obj_icon(&x.0)), name: ss(&x.0), time: ss(if left <= 0.0 { "EN VIE".to_string() } else { mmss(left) }), state: if left <= 0.0 { 3 } else if soon { 1 } else { 0 }, bar: (1.0 - left / period(&x.0)).clamp(0.0, 1.0) as f32 }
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
        out.jungle_title = format!("Jungle, fin côté {}", r.side);
        out.jungle = r
            .steps
            .iter()
            .enumerate()
            .map(|(i, x)| OvStat { label: ss(x.0), value: ss(if i < last { String::new() } else if t < 210.0 { mmss(210.0 - t) } else { "EN VIE".into() }), goal: ss(if i < last { (i + 1).to_string() } else { "C".into() }), tone: if i == last && t >= 210.0 { 1 } else { 0 } })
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
        out.buy = skills.and_then(|k| buy_view(d, &k.items, &owned, gold));
    }
    if cfg.ov_bench {
        let kills = |team: &str| players.iter().filter(|p| p["team"] == team).map(|p| p["scores"]["kills"].as_f64().unwrap_or(0.0)).sum::<f64>();
        let a = Side { p: me, kills: kills(my_team), t };
        let foe = (cfg.ov_goal == "lane" && !position.is_empty()).then(|| players.iter().find(|p| p["team"] == enemy_team && p["position"] == position)).flatten();
        let b = foe.map(|p| Side { p, kills: kills(enemy_team), t });
        let foe_name = foe.and_then(|o| d.champs.get(&champ_id(d, o["championName"].as_str().unwrap_or_default()))).map(|c| c.name.clone());
        out.perf_title = foe_name.map(|n| format!("contre {n}")).unwrap_or_else(|| "ta moyenne".into());
        out.perf = cfg
            .ov_perf
            .iter()
            .filter_map(|k| {
                let label = PERF_STATS.iter().find(|x| x.0 == k)?.1;
                if k == "diff" {
                    let team = |t: &str| players.iter().filter(|p| p["team"] == t).map(|p| worth(d, p)).sum::<f64>();
                    let v = team(my_team) - team(enemy_team);
                    return Some(OvStat { label: ss(label), value: ss(format!("{}{}", if v >= 0.0 { "+" } else { "" }, perf_text("worth", v))), goal: ss(""), tone: if v >= 0.0 { 1 } else { 2 } });
                }
                let v = if k == "gpm" { (gold as f64 + worth(d, me)) / (t / 60.0).max(1.0) } else { live_value(d, &a, k)? };
                let own = crate::ov_extra::avg(mine, k).map(|x| if k == "vis" { x * t / 60.0 } else { x }).or_else(|| (k == "cs").then(|| crate::ov_extra::avg(mine, "csm").map(|x| x * t / 60.0)).flatten());
                let goal = b.as_ref().and_then(|b| live_value(d, b, k)).or(own.filter(|_| b.is_none()));
                Some(OvStat { label: ss(label), value: ss(perf_text(k, v)), goal: ss(goal.map(|x| perf_text(k, x)).unwrap_or_default()), tone: goal.map(|x| if v >= x { 1 } else { 2 }).unwrap_or(0) })
            })
            .collect();
    }
    Some(out)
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
    o.set_skill(f.skill);
    o.set_buy_show(f.buy.is_some());
    if let Some(b) = f.buy {
        let old = o.get_buy();
        sync(old.parts.clone(), b.parts.iter().collect(), |_| {});
        sync(old.path.clone(), b.path.iter().collect(), |_| {});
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

async fn read_scale() {
    let Ok(dir) = crate::net::get("/data-store/v1/install-dir").await else { return };
    if let Some(cfg) = dir.as_str().and_then(|d| std::fs::read_to_string(format!("{d}/Config/game.cfg")).ok()) {
        SCALE.store(hud_scale(&cfg).to_bits(), Ordering::SeqCst);
    }
}

fn ensure_window() {
    WIN.with(|w| {
        if w.borrow().is_some() {
            return;
        }
        crate::OVERLAY_NEXT.store(true, Ordering::SeqCst);
        let Ok(win) = OverlayWindow::new() else { return };
        win.global::<crate::Api>().on_img(|u, _| crate::images::img(&u));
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

pub fn set_tab(down: bool) {
    with_win(|_, o| o.set_tab(down && settings().ov_tab));
}

pub fn set_front(on: bool) {
    with_win(|_, o| o.set_front(on));
}

pub fn refresh_pos() {
    with_win(|_, o| apply_pos(o));
}

pub fn apply_pos(o: &OvG) {
    let p = |k: &str| {
        let (x, y) = crate::ov_extra::pos(k);
        OvPos { x, y }
    };
    o.set_pos_top(p("top"));
    o.set_pos_perf(p("perf"));
    o.set_pos_buy(p("buy"));
    o.set_pos_jungle(p("jungle"));
    o.set_pos_aram(p("aram"));
    o.set_k(scale());
}

pub fn show_loading(d: Option<&DD>, list: &[crate::ov_extra::Pl]) {
    if !settings().ov_enabled || !settings().ov_loading || list.is_empty() {
        return close_window();
    }
    ensure_window();
    with_win(|_, o| {
        apply_pos(o);
        o.set_mode(ss("loading"));
        fill_players(o, d, list);
    });
}

pub fn set_aug_champ(name: String) {
    with_win(|_, o| o.set_aug_champ(ss(&name)));
}

pub fn show_game(f: Option<Frame>, d: Option<&DD>, list: &[crate::ov_extra::Pl], augs: Vec<OvAugs>) {
    let Some(f) = f else {
        with_win(|_, o| o.set_mode(ss("")));
        return;
    };
    ensure_window();
    with_win(|_, o| {
        apply_pos(o);
        o.set_mode(ss("game"));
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
        let mut idle = 0u32;
        let mut tick = 0u32;
        loop {
            let g = if let Ok(path) = std::env::var("KAIRO_FAKE_LIVE") { std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()) } else { live("allgamedata").await.ok() };
            let playing = g.is_some() || crate::net::get("/lol-gameflow/v1/gameflow-phase").await.ok().and_then(|v| v.as_str().map(|p| p == "InProgress" || p == "GameStart")).unwrap_or(false);
            if !playing {
                idle += 1;
                tick = 0;
                if idle == 2 {
                    let _ = slint::invoke_from_event_loop(close_window);
                }
                skills = None;
                tokio::time::sleep(Duration::from_secs(1)).await;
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
                if skills.as_ref().map(|s| s.key.as_str()) != Some(key.as_str()) {
                    let champ = champ_id(dd, &champ_name);
                    let aram = map == 12;
                    let pos = g["allPlayers"].as_array().and_then(|l| l.iter().find(|p| p["riotId"] == g["activePlayer"]["riotId"])).and_then(|p| p["position"].as_str()).unwrap_or_default().to_string();
                    let b = opgg_build(dd, champ, if aram { Some("mid") } else if pos.is_empty() { None } else { Some(&pos) }, if aram { "aram" } else { "ranked" }, &settings().rank_filter).await.ok().flatten();
                    skills = Some(match b {
                        Some(b) => {
                            let mut items: Vec<i64> = b.core.first().copied().into_iter().collect();
                            items.extend(b.extra.as_ref().and_then(|x| x.boots.first()).copied());
                            items.extend(b.core.iter().skip(1));
                            items.extend(b.order.iter().filter(|i| dd.items.get(i).is_some_and(|x| x.total >= 2000)));
                            let mut seen = std::collections::HashSet::new();
                            items.retain(|i| seen.insert(*i));
                            Skills { key: key.clone(), order: b.skills.clone(), items }
                        }
                        None => Skills { key, ..Default::default() },
                    });
                }
            }
            let cfg = settings();
            let mayhem = g["gameData"]["mapNumber"].as_i64() == Some(12) && g["gameData"]["gameMode"].as_str().is_some_and(|m| m != "ARAM");
            let me = g["allPlayers"].as_array().and_then(|l| l.iter().find(|p| p["riotId"] == g["activePlayer"]["riotId"]));
            let pick = me.is_some_and(|m| crate::ov_extra::choosing(g["gameData"]["gameTime"].as_f64().unwrap_or(0.0), m["isDead"] == true, m["level"].as_i64().unwrap_or(0)));
            let augs = match (&d, mayhem && cfg.ov_aram && pick, my_champ(&g)) {
                (Some(dd), true, Some(name)) => {
                    let (list, art) = tokio::join!(crate::ov_extra::augments(champ_id(dd, &name)), crate::ov_extra::aug_art());
                    Some((list, art))
                }
                _ => None,
            };
            if let Some(dd) = &d {
                crate::ov_extra::live_names(&g, dd);
            }
            let list = crate::ov_extra::lobby().list;
            let (dd, sk) = (d.clone(), skills.clone());
            let _ = slint::invoke_from_event_loop(move || {
                let mine = list.iter().find(|p| p.me).and_then(|p| p.info.as_ref()).map(|i| i.games.clone()).unwrap_or_default();
                let augs = augs.map(|(l, art)| crate::ov_extra::aug_groups(&l, &art, 4)).unwrap_or_default();
                set_aug_champ(my_champ(&g).unwrap_or_default());
                show_game(build_frame(&g, dd.as_deref(), sk.as_ref(), &mine, &cfg), dd.as_deref(), &list, augs);
            });
            tokio::time::sleep(Duration::from_secs(1)).await;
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
        assert_eq!(t, vec![("Dragon".to_string(), 300.0)]);
        let (t, _) = objectives(&game(1100.0, json!([{"EventName": "DragonKill", "EventTime": 900.0}])), 1100.0);
        assert_eq!(t, vec![("Dragon".to_string(), 1200.0), ("Nashor".to_string(), 1200.0)]);
        let (_, i) = objectives(&game(100.0, json!([{"EventName": "InhibKilled", "EventTime": 50.0, "InhibKilled": "Barracks_T1_C1"}])), 100.0);
        assert_eq!(i, vec![("Inhib mid bleu".to_string(), 350.0)]);
    }

    #[test]
    fn frame() {
        let d = dd();
        let s = Skills { key: "k".into(), order: vec![1, 2, 3, 1], items: vec![1, 2] };
        let cfg = Settings::default();
        let f = build_frame(&game(280.0, json!([])), Some(&d), Some(&s), &[], &cfg).unwrap();
        assert_eq!((f.objs[0].time.as_str(), f.objs[0].state), ("0:20", 1));
        assert_eq!(f.skill, 1);
        assert_eq!(f.dead.len(), 1);
        assert_eq!(f.perf_title, "contre Yasuo");
        assert_eq!(f.perf.iter().find(|x| x.label == "Niveau").map(|x| (x.value.to_string(), x.goal.to_string(), x.tone)), Some(("4".into(), "3".into(), 1)));
        assert!(build_frame(&json!({"allPlayers": []}), Some(&d), None, &[], &cfg).is_none());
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
    fn hud() {
        assert!((hud_scale("[HUD]\r\nGlobalScale=0.3300\r\n") - 0.775).abs() < 0.002);
        assert!(loading(&json!({"gameData": {"gameTime": 0.0}, "events": {"Events": []}})));
        assert!(!loading(&json!({"gameData": {"gameTime": 40.0}, "events": {"Events": []}})));
    }
}
