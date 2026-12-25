use crate::lang::Tr;
use crate::history::{versus, toggle_pin, goal_text, next_goal, insights, Slot, streak, by_queue, champs_in, counted, cs, filter_games, form_of, is_remake, kda, merge_games, n, queues_in, win, Game, HistoryFilter, Participant};
use crate::lol::*;
use crate::text::*;
use crate::{good, ms, on_ui, opt, spawn, ss, stat, store, with_app, App};
use crate::{Versus, Badge, Cell, ChartData, ChartSeries, AxisLabel, Col, LpData, LpPoint, MatchPage, MatchRow, ObjTeam, Perf, PlayerChip, ProfileData, RankRow, Score, ShareData, TRow, TopChamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use slint::{Color, Model, ModelRc, VecModel};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const PAGE: usize = 20;
pub const KEPT_GAMES: usize = 1000;
const SMITE: i64 = 11;

#[derive(Default)]
pub struct ProfileState {
    pub puuid: Option<String>,
    pub period: i64,
    pub sum: Summoner,
    pub ranks: HashMap<String, Queue>,
    pub games: Option<Vec<Game>>,
    pub queues: Arc<HashMap<i64, String>>,
    pub err: String,
    pub sub: String,
    pub filter: HistoryFilter,
    pub visible: usize,
    pub details: HashMap<i64, Arc<Game>>,
    pub lp: Vec<LpPt>,
    pub rows: Option<Rc<VecModel<MatchRow>>>,
    pub shown: Vec<i64>,
    pub ready: bool,
    pub session_copy: String,
    pub mastery: Vec<(i64, i64, i64)>,
    pub pool_sort: String,
    pub pool_desc: bool,
    pub mates_loading: bool,
    pub versus: std::cell::OnceCell<Vec<(String, String, String)>>,
}

#[derive(Debug, PartialEq)]
pub struct Mate {
    pub puuid: String,
    pub name: String,
    pub games: usize,
    pub wins: usize,
    pub ally: usize,
}

pub fn played_with<'a>(games: impl IntoIterator<Item = &'a Game>, puuid: &str) -> Vec<Mate> {
    let mut out: Vec<Mate> = vec![];
    for g in games {
        let Some(me) = g.find(puuid) else { continue };
        let won = win(me);
        for x in &g.participants {
            let Some(w) = g.who(x.participant_id).filter(|w| !w.puuid.is_empty() && w.puuid != puuid) else { continue };
            let i = match out.iter().position(|m| m.puuid == w.puuid) {
                Some(i) => i,
                None => {
                    let base = if w.game_name.is_empty() { w.summoner_name.clone() } else { w.game_name.clone() };
                    let name = if w.tag_line.is_empty() { base } else { format!("{base}#{}", w.tag_line) };
                    out.push(Mate { puuid: w.puuid.clone(), name, games: 0, wins: 0, ally: 0 });
                    out.len() - 1
                }
            };
            let m = &mut out[i];
            m.games += 1;
            m.wins += won as usize;
            m.ally += (x.team_id == me.team_id) as usize;
        }
    }
    out.sort_by(|a, b| b.games.cmp(&a.games).then(b.wins.cmp(&a.wins)).then(a.name.cmp(&b.name)));
    out
}

fn side(m: &Mate) -> String {
    match (m.ally, m.games - m.ally) {
        (_, 0) => tr!("Allié", "Ally").into(),
        (0, _) => tr!("Adversaire", "Opponent").into(),
        (a, e) => tf!("Allié {a}, adv. {e}", "Ally {a}, enemy {e}"),
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct LpPt {
    pub t: i64,
    pub v: i64,
}

thread_local! {
    static MINI: std::cell::RefCell<Option<crate::MiniWindow>> = const { std::cell::RefCell::new(None) };
}

fn fill_mini(record: &str, rate: &str, kda: &str, lp: &str, goal: &str) {
    MINI.with(|m| {
        if let Some(w) = m.borrow().as_ref() {
            w.set_record(ss(record));
            w.set_rate(ss(rate));
            w.set_kda(ss(kda));
            w.set_lp(ss(lp));
            w.set_goal(ss(goal));
        }
    });
}

fn toggle_mini() -> bool {
    use slint::ComponentHandle;
    MINI.with(|m| {
        let mut slot = m.borrow_mut();
        if let Some(w) = slot.take() {
            let _ = w.hide();
            return false;
        }
        match crate::MiniWindow::new() {
            Ok(w) => {
                let _ = w.show();
                *slot = Some(w);
                true
            }
            Err(_) => false,
        }
    })
}

static KEEP: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn keep_games(puuid: &str, fresh: Vec<Game>) -> Vec<Game> {
    let _one = KEEP.lock().unwrap_or_else(|e| e.into_inner());
    let key = format!("rw-games-{puuid}");
    let kept: Vec<Game> = store::load(&key).unwrap_or_default();
    let all = merge_games(fresh, kept, KEPT_GAMES);
    store::save(&key, &all);
    all
}

pub fn lp_delta(pts: &[LpPt], g: &Game, all: &[Game]) -> Option<i64> {
    if g.queue_id != 420 || g.game_duration < 300 {
        return None;
    }
    lp_between(pts, g, all)
}

fn stored_lp(puuid: &str, g: &Game) -> Option<i64> {
    if g.queue_id != 420 || g.game_duration < 300 {
        return None;
    }
    lp_delta(&lp_history(puuid, None), g, &store::load::<Vec<Game>>(&format!("rw-games-{puuid}")).unwrap_or_default())
}

fn lp_between(pts: &[LpPt], g: &Game, all: &[Game]) -> Option<i64> {
    let end = |x: &Game| x.game_creation + x.game_duration * 1000;
    let p0 = pts.iter().rev().find(|p| p.t <= g.game_creation)?;
    let p1 = pts.iter().find(|p| p.t >= end(g))?;
    if crate::saison::crosses(pts, p0.t, p1.t) {
        return None;
    }
    let other = all.iter().any(|x| x.game_id != g.game_id && x.queue_id == 420 && end(x) > p0.t && x.game_creation < p1.t);
    (!other).then_some(p1.v - p0.v)
}

fn dip(kdas: &[f64]) -> Option<(f64, f64)> {
    let (last, rest) = kdas.split_at_checked(3)?;
    let rest = &rest[..rest.len().min(20)];
    if rest.len() < 7 {
        return None;
    }
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len() as f64;
    let (now, usual) = (mean(last), mean(rest));
    (now < usual * 0.55).then_some((now, usual))
}

pub fn record_lp() {
    spawn(async {
        let Ok(me) = crate::lol::me().await else { return };
        let Ok(ranks) = ranked(&me.puuid).await else { return };
        on_ui(move |_| {
            crate::saison::keep(&me.puuid, &ranks);
            lp_history(&me.puuid, ranks.get("RANKED_SOLO_5x5"));
        });
    });
}

fn lp_history(puuid: &str, q: Option<&Queue>) -> Vec<LpPt> {
    let key = format!("rw-lp-{puuid}");
    let mut pts: Vec<LpPt> = store::load(&key).unwrap_or_default();
    if let Some(q) = q.filter(|q| !q.tier.is_empty() && q.tier != "NONE") {
        let v = rank_score(q);
        if pts.last().map(|p| p.v) != Some(v) {
            pts.push(LpPt { t: now_ms(), v });
            if pts.len() > 200 {
                pts.drain(..pts.len() - 200);
            }
            store::save(&key, &pts);
        }
    }
    pts
}

pub fn badges(g: &Game, puuid: &str) -> Vec<String> {
    let Some(p) = g.find(puuid) else { return vec![] };
    let team: Vec<&Participant> = g.participants.iter().filter(|x| x.team_id == p.team_id).collect();
    let all: Vec<&Participant> = g.participants.iter().collect();
    let top = |list: &[&Participant], f: &dyn Fn(&Participant) -> f64| list.iter().map(|x| f(x)).fold(f64::MIN, f64::max) == f(p);
    let most = |k: &str, floor: f64| n(&p.stats, k) > floor && top(&all, &|x| n(&x.stats, k));
    let min = (g.game_duration as f64 / 60.0).max(1.0);
    let deaths = n(&p.stats, "deaths");
    let mut out: Vec<&str> = vec![];
    if top(&all, &|x| kda(&x.stats) * 3.0 + n(&x.stats, "totalDamageDealtToChampions") / 4000.0) {
        out.push("MVP");
    } else if win(p) && top(&team, &|x| kda(&x.stats)) {
        out.push("ACE");
    }
    let multi = n(&p.stats, "largestMultiKill") as usize;
    if multi >= 3 {
        out.push([tr!("Triplé", "Triple kill"), tr!("Quadruplé", "Quadra kill"), "Pentakill"][multi.min(5) - 3]);
    }
    let count = tf!("{deaths} morts", "{deaths} deaths");
    if deaths >= 5.0 {
        out.push(&count);
    }
    if deaths >= 10.0 && kda(&p.stats) < 1.0 {
        out.push("Feeder");
    }
    if let Some(me) = crate::bilan::note(g, p).filter(|_| all.len() >= 6) {
        if all.iter().filter(|x| x.participant_id != p.participant_id).all(|x| crate::bilan::note(g, x).is_some_and(|v| v > me)) {
            out.push("LVP");
        }
    }
    let role = crate::live_draft::role_of(p);
    let foe = all.iter().find(|x| g.map_id == 11 && !role.is_empty() && x.team_id != p.team_id && crate::live_draft::role_of(x) == role);
    if foe.is_some_and(|x| role != "utility" && cs(&p.stats) >= cs(&x.stats) * 1.2 && n(&p.stats, "goldEarned") > n(&x.stats, "goldEarned") * 1.1) {
        out.push(tr!("Tyran de lane", "Lane tyrant"));
    }
    if n(&p.stats, "largestKillingSpree") >= 5.0 {
        out.push(tr!("Duelliste", "Duelist"));
    }
    if n(&p.stats, "firstBloodKill") > 0.0 {
        out.push(tr!("Premier sang", "First blood"));
    }
    if most("damageDealtToObjectives", 10000.0) {
        out.push(tr!("Roi des objectifs", "Objective king"));
    }
    if most("damageDealtToTurrets", 3000.0) {
        out.push(tr!("Briseur de tours", "Tower breaker"));
    }
    if most("goldEarned", 0.0) {
        out.push(tr!("Crésus", "Richest"));
    }
    if most("totalDamageDealtToChampions", 0.0) {
        out.push(tr!("Top dégâts", "Top damage"));
    }
    if most("totalDamageTaken", 15000.0) {
        out.push(tr!("Mur", "Wall"));
    }
    if g.map_id == 11 && most("visionScore", 0.0) {
        out.push("Vision");
    } else if g.map_id == 11 && min >= 15.0 && p.stats.get("visionScore").is_some() && n(&p.stats, "visionScore") / min < 0.3 {
        out.push(tr!("Aveugle", "Blind"));
    }
    if cs(&p.stats) / min >= 8.0 {
        out.push(tr!("Farmeur", "Farmer"));
    }
    if deaths == 0.0 {
        out.push(tr!("Sans mourir", "Deathless"));
    }
    out.into_iter().map(String::from).collect()
}

fn badge_icon(b: &str) -> &'static str {
    match b {
        "MVP" | "ACE" => crate::CROWN,
        "Triplé" | "Triple kill" | "Quadruplé" | "Quadra kill" | "Pentakill" => "M3 3l10 10M13 3L3 13M2.5 10.5l3 3M13.5 10.5l-3 3",
        "Premier sang" | "First blood" => "M8 2C6 5.2 4 7.4 4 9.8a4 4 0 0 0 8 0C12 7.4 10 5.2 8 2z",
        "Duelliste" | "Duelist" => "M13.5 13.5L5 5M2.5 2.5h3v3h-3zM12.5 9.5l-3 3",
        "Vision" => "M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM8 10a2 2 0 1 0 0-4a2 2 0 1 0 0 4",
        "Aveugle" | "Blind" => "M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM2.5 13.5l11-11",
        "Mur" | "Wall" | "Sans mourir" | "Deathless" => "M8 2l5 2v4c0 3-2 5-5 6-3-1-5-3-5-6V4z",
        "Briseur de tours" | "Tower breaker" => "M5 14V6L4 5V2h2v1.5h1V2h2v1.5h1V2h2v3l-1 1v8z",
        "Roi des objectifs" | "Objective king" => "M8 14A6 6 0 1 0 8 2a6 6 0 1 0 0 12M8 10.5a2.5 2.5 0 1 0 0-5a2.5 2.5 0 1 0 0 5",
        "Tyran de lane" | "Lane tyrant" => "M2 11.5l4-4 3 3 5-6M10.5 4.5H14V8",
        "LVP" => "M2 4.5l4 4 3-3 5 6M10.5 11.5H14V8",
        "Crésus" | "Richest" => "M6 9.5a3.8 3.8 0 1 0 0-7.6a3.8 3.8 0 1 0 0 7.6M11.4 6.8a3.8 3.8 0 1 1-4.8 5",
        "Top dégâts" | "Top damage" => "M8.5 1.5L3.5 9H8l-.5 5.5L12.5 7H8z",
        "Farmeur" | "Farmer" => "M8 14V5M8 8C5.5 8 4 6.500 4 4c2.500 0 4 1.500 4 4M8 11c2.500 0 4-1.500 4-4-2.500 0-4 1.500-4 4",
        _ => "M8 2a5 5 0 0 0-5 5c0 2 1 3 2 3.800V13h6v-2.200c1-.8 2-1.800 2-3.800a5 5 0 0 0-5-5M6 7.500v.5M10 7.500v.5M8 11v2",
    }
}

fn badge_bad(b: &str) -> bool {
    b.ends_with(tr!(" morts", " deaths")) || matches!(b, "Feeder" | "LVP" | "Aveugle" | "Blind")
}

fn day_marks(rows: &mut [MatchRow], vis: &[Game], pts: &[LpPt], all: &[Game]) {
    let day = |t: i64| crate::text::date_long(t);
    for i in 0..vis.len() {
        if i > 0 && day(vis[i].game_creation) == day(vis[i - 1].game_creation) {
            continue;
        }
        let same: Vec<&Game> = vis.iter().filter(|g| day(g.game_creation) == day(vis[i].game_creation) && !is_remake(g)).collect();
        let w = same.iter().filter(|g| win(g.me())).count();
        let s = |n: usize, t: &str| if t == "loss" { format!("{n} loss{}", if n == 1 { "" } else { "es" }) } else { format!("{n} {t}{}", crate::lang::s(n)) };
        let lp: Vec<i64> = same.iter().filter_map(|g| lp_delta(pts, g, all)).collect();
        rows[i].day = ss(crate::text::day_title(vis[i].game_creation));
        rows[i].day_sub = ss(format!("{}, {}", s(w, tr!("victoire", "win")), s(same.len() - w, tr!("défaite", "loss"))));
        rows[i].day_lp = ss(if lp.is_empty() { String::new() } else { format!("{} LP", signed(lp.iter().sum())) });
        rows[i].day_good = lp.iter().sum::<i64>() >= 0;
    }
}

fn badge_list(list: &[String], limit: usize) -> ModelRc<Badge> {
    ms(list.iter().take(limit).map(|b| Badge { text: ss(b), gold: matches!(b.as_str(), "MVP" | "ACE" | "Quadruplé" | "Quadra kill" | "Pentakill"), bad: badge_bad(b), icon: ss(badge_icon(b)) }).collect())
}

fn k1(v: f64) -> String {
    format!("{}k", d1(v / 1000.0))
}

fn match_row(g: &Game, puuid: &str, d: &DD, queues: &HashMap<i64, String>, full: Option<&Game>, pts: &[LpPt], all: &[Game]) -> MatchRow {
    let lp = lp_delta(pts, g, all);
    let p = g.me();
    let s = &p.stats;
    let min = g.game_duration as f64 / 60.0;
    let remake = g.game_duration < 300;
    let result = if remake { 2 } else if win(p) { 0 } else { 1 };
    let sr = g.map_id == 11 && !crate::public::is_public(g.game_id);
    let mut kp = String::new();
    if let Some(me) = full.and_then(|f| f.find(puuid)) {
        let f = full.unwrap();
        let team_kills: f64 = f.participants.iter().filter(|x| x.team_id == me.team_id).map(|x| n(&x.stats, "kills")).sum();
        if team_kills > 0.0 {
            kp = tf!("{} % KP", "{}% KP", (((n(s, "kills") + n(s, "assists")) / team_kills) * 100.0).round());
        }
    }
    let rune = |id: i64| if d.runes.contains_key(&id) { img_rune(d, id) } else { String::new() };
    let icons = vec![ss(img_spell(d, p.spell1_id)), ss(img_spell(d, p.spell2_id)), ss(rune(n(s, "perk0") as i64)), ss(rune(n(s, "perkSubStyle") as i64))];
    let item = |k: i32| {
        let id = n(s, &format!("item{k}")) as i64;
        if id != 0 {
            ss(img_item(d, id))
        } else {
            ss("")
        }
    };
    let team = |tid: i64| -> ModelRc<PlayerChip> {
        let Some(f) = full else { return ms(vec![]) };
        ms(f.participants
            .iter()
            .filter(|x| x.team_id == tid)
            .map(|x| {
                let who = f.who(x.participant_id);
                let name = who.map(|w| if w.game_name.is_empty() { w.summoner_name.clone() } else { w.game_name.clone() }).filter(|x| !x.is_empty()).unwrap_or_else(|| "?".into());
                let pu = who.map(|w| w.puuid.clone()).unwrap_or_default();
                PlayerChip { icon: ss(img_champ(d, x.champion_id)), name: ss(name), me: pu == puuid, route: ss(if pu.is_empty() { String::new() } else { format!("profil/{pu}") }) }
            })
            .collect())
    };
    let bd = full.map(|f| badges(f, puuid)).unwrap_or_default();
    let mark = full.and_then(|f| f.find(puuid).and_then(|m| crate::bilan::note(f, m)));
    let role = crate::live_draft::role_of(full.and_then(|f| f.find(puuid)).filter(|m| !m.timeline.is_null()).unwrap_or(p));
    let foe = full.filter(|_| g.map_id == 11 && !role.is_empty()).and_then(|f| {
        let mine = f.find(puuid)?.team_id;
        f.participants.iter().find(|x| x.team_id != mine && crate::live_draft::role_of(x) == role)
    });
    MatchRow {
        route: ss(format!("match/{}/{puuid}", g.game_id)),
        result,
        title: ss(if remake { "Remake" } else if win(p) { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }),
        queue: ss(queues.get(&g.queue_id).cloned().unwrap_or_else(|| tf!("File {}", "Queue {}", g.queue_id))),
        when: ss(format!("{}, {}", mmss(g.game_duration as f64), ago(g.game_creation))),
        champ: ss(img_champ(d, p.champion_id)),
        name: ss(d.champs.get(&p.champion_id).map(|c| c.name.as_str()).unwrap_or_default()),
        foe_name: ss(foe.and_then(|x| d.champs.get(&x.champion_id)).map(|c| tf!("face à {}", "vs {}", c.name)).unwrap_or_default()),
        level: ss((n(s, "champLevel") as i64).to_string()),
        icons: ms(icons),
        k: ss((n(s, "kills") as i64).to_string()),
        d: ss((n(s, "deaths") as i64).to_string()),
        a: ss((n(s, "assists") as i64).to_string()),
        kda: ss(format!("{} KDA", d2(kda(s)))),
        kda_good: kda(s) >= 3.0,
        kp: ss(kp),
        csmin: ss(d1(cs(s) / min.max(0.01))),
        dmg: ss(k1(n(s, "totalDamageDealtToChampions"))),
        third_v: ss(if sr { (n(s, "visionScore") as i64).to_string() } else { k1(n(s, "goldEarned")) }),
        third_l: ss(if sr { "vision" } else { tr!("or", "gold") }),
        items: ms((0..6).map(item).collect()),
        trinket: item(6),
        badges: badge_list(&bd, 3),
        more: ss(if bd.len() > 3 { format!("+{}", bd.len() - 3) } else { String::new() }),
        note: ss(mark.map(|n| n.to_string()).unwrap_or_default()),
        letter: ss(mark.map(crate::bilan::letter).unwrap_or_default()),
        note_tone: mark.map(crate::bilan::letter_tone).unwrap_or(0),
        role: ss(if g.map_id == 11 && !role.is_empty() { img_role(role) } else { String::new() }),
        foe: ss(foe.map(|x| img_champ(d, x.champion_id)).unwrap_or_default()),
        lp: ss(lp.map(|x| format!("{}{x} LP", if x >= 0 { "+" } else { "" })).unwrap_or_default()),
        lp_good: lp.is_some_and(|x| x >= 0),
        team1: team(100),
        team2: team(200),
        ..Default::default()
    }
}

fn show_kept(a: &mut App, puuid: Option<&str>) {
    if a.d.is_none() {
        return;
    }
    let known = |path: String| crate::net::known_json(&format!("lcu:{path}"));
    let (s, games): (Summoner, Vec<Game>) = match puuid {
        None => {
            let Some(s) = a.self_.clone() else { return };
            let games = store::load(&format!("rw-games-{}", s.puuid)).unwrap_or_default();
            (s, games)
        }
        Some(p) => {
            let Some(s) = known(format!("/lol-summoner/v2/summoners/puuid/{p}")).and_then(|v| serde_json::from_value(v).ok()) else { return };
            let Some(games) = known(crate::lol::history_path(p, PAGE as i64)).and_then(|v| serde_json::from_value(v["games"]["games"].clone()).ok()) else { return };
            (s, games)
        }
    };
    if games.is_empty() {
        return;
    }
    let ranks = crate::net::disk_json(&format!("lcu:/lol-ranked/v1/ranked-stats/{}", s.puuid)).and_then(|v| serde_json::from_value(v["queueMap"].clone()).ok());
    let st = &mut a.profile;
    st.lp = lp_history(&s.puuid, None);
    st.sum = s;
    st.ranks = ranks.unwrap_or_default();
    st.games = Some(games);
    st.versus = Default::default();
    st.ready = true;
    render(a, true);
}

pub fn open_profile(a: &mut App, puuid: Option<String>) {
    a.profile = ProfileState { puuid: puuid.clone(), sub: "apercu".into(), visible: PAGE, ..Default::default() };
    a.data().set_profile(ProfileData { loading: true, games_loading: true, ..Default::default() });
    a.data().set_matches(ms(vec![]));
    let gen = a.gen;
    show_kept(a, puuid.as_deref());
    if puuid.is_none() {
        spawn(async move {
            let Ok(v) = crate::net::get("/lol-champion-mastery/v1/local-player/champion-mastery").await else { return };
            let mut list: Vec<(i64, i64, i64)> = v.as_array().into_iter().flatten().map(|m| (m["championId"].as_i64().unwrap_or(0), m["championLevel"].as_i64().unwrap_or(0), m["championPoints"].as_i64().unwrap_or(0))).collect();
            list.sort_by_key(|x| std::cmp::Reverse(x.2));
            on_ui(move |a| {
                if a.gen == gen {
                    a.profile.mastery = list;
                    if a.profile.ready {
                        render(a, false);
                    }
                }
            });
        });
    }
    spawn(async move {
        let r: Result<_, String> = async {
            let id = match &puuid {
                Some(p) => p.clone(),
                None => me().await?.puuid,
            };
            let who = async { if puuid.is_some() { summoner(&id).await } else { me().await } };
            let (s, r, h, dd, q) = tokio::join!(who, ranked(&id), history(&id, PAGE as i64), ddragon(), queue_names());
            let (s, h, dd) = (s?, h?, dd?);
            let games = if puuid.is_some() { h } else { keep_games(&s.puuid, h) };
            Ok((s, r.unwrap_or_default(), games, dd, q.unwrap_or_default()))
        }
        .await;
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match r {
                Ok((s, ranks, games, dd, queues)) => {
                    let live = a.phase.is_some();
                    if live {
                        crate::saison::keep(&s.puuid, &ranks);
                    }
                    let st = &mut a.profile;
                    st.lp = lp_history(&s.puuid, ranks.get("RANKED_SOLO_5x5").filter(|_| live));
                    st.sum = s;
                    st.ranks = ranks;
                    st.queues = queues;
                    st.games = Some(games);
                    st.versus = Default::default();
                    st.ready = true;
                    a.d = Some(dd);
                    render(a, true);
                }
                Err(e) => {
                    a.profile.err = e.clone();
                    let ask = a.profile.puuid.is_none() && (e.contains("_CLOSED") || e.starts_with("404"));
                    a.data().set_profile(ProfileData { ask, error: ss(if ask { crate::public::ask_text("lol") } else { crate::text::friendly_error(&e) }), ..Default::default() });
                }
            }
        });
    });
}

pub fn lp_data(pts: &[LpPt], unit: &str) -> LpData {
    let lo = pts.iter().map(|p| p.v).min().unwrap_or(0) as f64;
    let hi = pts.iter().map(|p| p.v).max().unwrap_or(0) as f64;
    let (w, h) = (260.0, 60.0);
    let last = pts.len().max(2) - 1;
    let x = |i: usize| i as f64 / last as f64 * w;
    let y = |v: i64| h - 3.0 - (v as f64 - lo) / (hi - lo).max(1.0) * (h - 6.0);
    let path = pts.iter().enumerate().map(|(i, p)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, x(i), y(p.v))).collect::<Vec<_>>().join(" ");
    let first = pts.first().map(|p| p.v).unwrap_or(0);
    let total = pts.last().map(|p| p.v).unwrap_or(0) - first;
    let days = ((pts.last().map(|p| p.t).unwrap_or(0) - pts.first().map(|p| p.t).unwrap_or(0)) as f64 / 864e5).round().max(1.0) as i64;
    LpData {
        total: ss(format!("{} {unit}", signed(total))),
        tone: good(total >= 0),
        span: ss(match pts.last() {
            _ if days > 1 => tf!("sur {days} jours", "over {days} days"),
            Some(p) if p.t < midnight_ms() => tf!("le {}", "on {}", date_short(p.t)),
            _ => tr!("aujourd'hui", "today").to_string(),
        }),
        path: ss(path),
        points: ms(pts.iter().enumerate().map(|(i, p)| LpPoint { x: x(i) as f32, y: y(p.v) as f32, tip: ss(tf!("{} : {} {unit} depuis le début", "{}: {} {unit} since the start", date_short(p.t), signed(p.v - first))) }).collect()),
    }
}

pub fn spark(vals: &[f64], w: f64, h: f64) -> String {
    if vals.len() < 2 {
        return String::new();
    }
    let lo = vals.iter().cloned().fold(f64::MAX, f64::min);
    let hi = vals.iter().cloned().fold(f64::MIN, f64::max);
    let last = (vals.len() - 1) as f64;
    vals.iter()
        .enumerate()
        .map(|(i, v)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, i as f64 / last * w, if hi - lo < 1e-9 { h / 2.0 } else { h - 3.0 - (v - lo) / (hi - lo) * (h - 6.0) }))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn score_arc(score: i64) -> String {
    let a = (score.clamp(0, 100) as f64).min(99.9) / 100.0 * std::f64::consts::TAU;
    let (x, y) = (40.0 + 34.0 * a.sin(), 40.0 - 34.0 * a.cos());
    format!("M40 6A34 34 0 {} 1 {x:.2} {y:.2}", if a > std::f64::consts::PI { 1 } else { 0 })
}

type Metric = (Tr, fn(&Game) -> Option<f64>, usize, f64);

const METRICS: [Metric; 5] = [
    (Tr("CS/min", "CS/min"), |g| Some(cs(&g.me().stats) / (g.game_duration as f64 / 60.0).max(1.0)), 1, 7.0),
    (Tr("Vision/min", "Vision/min"), |g| (g.map_id == 11 && n(&g.me().stats, "visionScore") > 0.0).then(|| n(&g.me().stats, "visionScore") / (g.game_duration as f64 / 60.0).max(1.0)), 2, 1.0),
    (Tr("KDA", "KDA"), |g| Some(kda(&g.me().stats)), 2, 3.0),
    (Tr("Or/min", "Gold/min"), |g| Some(n(&g.me().stats, "goldEarned") / (g.game_duration as f64 / 60.0).max(1.0)), 0, 420.0),
    (Tr("Dégâts/min", "Damage/min"), |g| Some(n(&g.me().stats, "totalDamageDealtToChampions") / (g.game_duration as f64 / 60.0).max(1.0)), 0, 700.0),
];

pub fn home_score(played: &[&Game], wins: usize) -> i64 {
    if played.is_empty() {
        return 0;
    }
    let mut parts: Vec<f64> = METRICS
        .iter()
        .filter_map(|(_, f, _, reference)| {
            let v: Vec<f64> = played.iter().filter_map(|g| f(g)).collect();
            (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64 / reference).clamp(0.0, 1.5) / 1.5 * 100.0)
        })
        .collect();
    parts.push(wins as f64 / played.len() as f64 * 100.0);
    (parts.iter().sum::<f64>() / parts.len() as f64).round() as i64
}

fn home_queue(id: i64, names: &std::collections::HashMap<i64, String>) -> String {
    match id {
        420 => "Solo/Duo",
        440 => "Flex",
        400 => tr!("Normale", "Normal"),
        490 => tr!("Partie rapide", "Quick Match"),
        450 => "ARAM",
        2400 => tr!("ARAM du chaos", "ARAM: Mayhem"),
        1700 | 1710 | 1750 => "Arena",
        _ => return names.get(&id).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| tf!("File {id}", "Queue {id}")),
    }
    .to_string()
}

fn home_data(played: &[&Game], games: &[Game], filter: &HistoryFilter, wins: usize, names: &std::collections::HashMap<i64, String>) -> crate::HomeData {
    let recent: Vec<&Game> = played.iter().take(20).rev().cloned().collect();
    let metrics = METRICS
        .iter()
        .filter_map(|(label, f, dec, _)| {
            let vals: Vec<f64> = recent.iter().filter_map(|g| f(g)).collect();
            if vals.is_empty() {
                return None;
            }
            let avg = vals.iter().sum::<f64>() / vals.len() as f64;
            let split = vals.len().saturating_sub(5);
            let (old, new) = vals.split_at(split);
            let delta = (!old.is_empty()).then(|| new.iter().sum::<f64>() / new.len() as f64 - old.iter().sum::<f64>() / old.len() as f64);
            Some(crate::HomeMetric {
                label: ss(label),
                value: ss(crate::lang::dec(format!("{avg:.*}", dec))),
                delta: ss(delta.map(|d| crate::lang::dec(format!("{}{d:.*}", if d >= 0.0 { "+" } else { "" }, dec))).unwrap_or_default()),
                tone: delta.map(|d| good(d >= 0.0)).unwrap_or(0),
                path: ss(spark(&vals, 304.0, 36.0)),
            })
        })
        .collect();
    let mut present = queues_in(games);
    present.sort_by_key(|q| [420, 440, 400, 490, 450, 2400].iter().position(|x| x == q).unwrap_or(9));
    let mut queues = vec![opt("q:0", tr!("Toutes les files", "All queues"), filter.queue == 0)];
    queues.extend(present.into_iter().map(|q| opt(format!("q:{q}"), home_queue(q, names), filter.queue == q)));
    let score = home_score(played, wins);
    let plen = played.len();
    crate::HomeData {
        ready: true,
        count: ss(crate::text::last_games(plen)),
        queue: ss(if filter.queue == 0 { tr!("Toutes les files", "All queues").to_string() } else { home_queue(filter.queue, names) }),
        queues: ms(queues),
        score: ss(if plen > 0 { score.to_string() } else { "–".to_string() }),
        score_arc: ss(if plen > 0 { score_arc(score) } else { String::new() }),
        score_title: ss(if plen > 0 { tf!("{wins}V {}D, {} %", "{wins}W {}L, {}%", plen - wins, (wins as f64 / plen as f64 * 100.0).round()) } else { tr!("Aucune partie", "No games").to_string() }),
        score_sub: ss(if plen > 0 { tf!("{}, sur {plen} parties", "{}, over {plen} games", grade(score)) } else { String::new() }),
        metrics: ms(metrics),
    }
}

fn cell(text: impl AsRef<str>, tone: i32) -> Cell {
    Cell { text: ss(text), tone, bar: -1.0, icons: ms(vec![]), ..Default::default() }
}

fn span(ms: i64) -> String {
    let m = ms / 60_000;
    if m >= 60 { tf!("{} h {:02}", "{}h {:02}m", m / 60, m % 60) } else { format!("{m} min") }
}

fn last_session(recent: &[&Game]) -> String {
    let Some(last) = recent.first() else { return tr!("Aucune partie aujourd'hui.", "No games today.").into() };
    let mut n = 1;
    while n < recent.len() && recent[n - 1].game_creation - (recent[n].game_creation + recent[n].game_duration * 1000) < 2 * 3_600_000 {
        n += 1;
    }
    let list = &recent[..n];
    let w = list.iter().filter(|g| win(g.me())).count();
    tf!("Aucune partie aujourd'hui. Dernière session le {} : {w}V {}D, {} en partie.", "No games today. Last session on {}: {w}W {}L, {} in game.", crate::text::date_long(last.game_creation), n - w, span(list.iter().map(|g| g.game_duration * 1000).sum()))
}

pub fn txt(text: impl AsRef<str>) -> Cell {
    cell(text, 0)
}

pub fn toned(text: impl AsRef<str>, tone: i32) -> Cell {
    cell(text, tone)
}

pub fn iconed(text: impl AsRef<str>, icon: impl AsRef<str>) -> Cell {
    let mut c = cell(text, 0);
    c.icon = ss(icon);
    c
}

pub fn col(label: &str, px: f32) -> Col {
    Col { label: ss(label), px, ..Default::default() }
}

pub fn sort_col(label: &str, px: f32, key: String, active: bool, desc: bool) -> Col {
    Col { label: ss(label), px, sort: ss(key), active, desc }
}

pub fn row(cells: Vec<Cell>, route: impl AsRef<str>) -> TRow {
    TRow { cells: ms(cells), route: ss(route), me: false, header: false }
}

fn fill_plus(a: &mut App, dd: &Arc<DD>) {
    use crate::suivi::*;
    let st = &a.profile;
    let Some(games) = &st.games else { return };
    let now = crate::text::now_ms();
    let mut facts: Vec<crate::bilan::Fact> = games.iter().filter(|g| g.map_id == 11 && !is_remake(g)).take(100).map(|g| crate::bilan::fact(g, &st.sum.puuid, None, &[])).collect();
    let known = a.an.known(&st.sum.puuid);
    if known.first().map(|f| f.id) == facts.first().map(|f| f.id) {
        facts = known.to_vec();
    }
    let saved = goal_saved();
    let mut goal = crate::AnCard::default();
    if let Some(g) = &saved {
        let cards = goal_cards(Some(g), &facts);
        let last = &cards[1];
        goal = crate::AnCard { key: ss("goal"), title: ss(g.title()), text: ss(format!("{}. {}", last.title, last.text)), proof: cards.get(2).map(|c| ss(format!("{}. {}", c.title, c.text))).unwrap_or_default(), ..Default::default() };
    }
    let mut goal_opts: Vec<crate::Opt> = GOALS.iter().filter_map(|(k, _)| Some(opt(format!("goal-pick:{k}"), goal_new(k, &facts, now)?.title(), saved.as_ref().is_some_and(|g| g.key == *k)))).collect();
    if saved.is_some() {
        goal_opts.push(opt("goal-drop", tr!("Arrêter l'objectif", "Stop the goal"), false));
    }
    let at = leave_saved(now);
    let queue = |k: i64| st.queues.get(&k).cloned().unwrap_or_else(|| tf!("File {k}", "Queue {k}"));
    let times = at.map(|t| leave_cards(games, now, t, &queue)).unwrap_or_default();
    let mut times_opts = leave_opts(now, at);
    let label = times_opts.iter().find(|o| o.on).map(|o| tf!("Départ à {}", "Leaving at {}", o.label)).unwrap_or_else(|| tr!("À quelle heure pars-tu ?", "What time do you leave?").into());
    if at.is_some() {
        times_opts.push(opt("leave-off", tr!("Effacer l'heure", "Clear the time"), false));
    }
    let plus = crate::HomePlus {
        rush_title: ss(crate::saison::title()),
        rush_text: ss(crate::saison::sub()),
        rush: ms(crate::saison::cards(&st.sum.puuid, games, &st.ranks, &st.lp)),
        news_title: ss(a.news.as_ref().map(crate::neuf::title).unwrap_or_default()),
        news_text: ss(a.news.as_ref().map(crate::neuf::sub).unwrap_or_default()),
        news: ms(a.news.as_ref().map(|n| crate::neuf::cards(n, dd)).unwrap_or_default()),
        goal,
        goal_opts: ms(goal_opts),
        times_label: ss(label),
        times_opts: ms(times_opts),
        times_note: ss(if times.is_empty() { tr!("Choisis ton heure de départ : Kairo regarde quels modes finissent à temps, d'après tes parties.", "Pick your leaving time: Kairo checks which modes finish in time, based on your games.") } else { "" }),
        times: ms(times.into_iter().map(|c| crate::AnBar { label: c.title, value: c.bar, text: c.tag, sub: c.text, tone: c.tone, ..Default::default() }).collect()),
    };
    a.data().set_plus(plus);
    if a.news_asked || games.is_empty() {
        return;
    }
    a.news_asked = true;
    let mut count: HashMap<i64, usize> = HashMap::new();
    games.iter().filter(|g| !is_remake(g)).for_each(|g| *count.entry(g.me().champion_id).or_default() += 1);
    let mut top: Vec<(i64, usize)> = count.into_iter().collect();
    top.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    let (dd, champs) = (dd.clone(), top.into_iter().take(8).map(|x| x.0).collect());
    spawn(async move {
        if let Some(n) = crate::neuf::load(dd, champs).await.filter(|n| !n.champs.is_empty()) {
            on_ui(move |a| {
                a.news = Some(n);
                crate::page_misc::rerender_current(a);
            });
        }
    });
}

fn said(g: &Game, q: &str, d: &DD, mode: &str) -> bool {
    let mut all = vec![mode.to_string(), date_long(g.game_creation), crate::store::get(&format!("rw-note-{}", g.game_id)).unwrap_or_default()];
    all.extend(g.participants.iter().filter_map(|x| d.champs.get(&x.champion_id)).map(|c| c.name.clone()));
    all.extend(g.participants.iter().filter_map(|x| g.who(x.participant_id)).map(|w| w.game_name.clone()));
    let all = crate::text::fold(&all.join(" "));
    crate::text::fold(q).split_whitespace().all(|w| all.contains(w))
}

pub fn render(a: &mut App, rebuild_rows: bool) {
    let Some(dd) = a.d.clone() else { return };
    let dark = crate::lol::plain_color();
    let st = &a.profile;
    let Some(games) = &st.games else { return };
    let picked;
    let shown: &[Game] = if st.filter == HistoryFilter::default() {
        games
    } else {
        picked = match st.filter.text.trim() {
            "" => filter_games(games, &st.filter),
            q => filter_games(games, &st.filter).into_iter().filter(|g| said(g, q, &dd, st.queues.get(&g.queue_id).map(String::as_str).unwrap_or_default())).collect(),
        };
        &picked
    };
    let played = counted(shown);
    let mut pool: Vec<(i64, [f64; 7])> = vec![];
    for g in &played {
        let p = g.me();
        let lp = lp_delta(&st.lp, g, games);
        let v = [1.0, if win(p) { 1.0 } else { 0.0 }, kda(&p.stats), cs(&p.stats) / (g.game_duration as f64 / 60.0), n(&p.stats, "totalDamageDealtToChampions"), lp.unwrap_or(0) as f64, lp.is_some() as i32 as f64];
        match pool.iter_mut().find(|x| x.0 == p.champion_id) {
            Some(x) => {
                for i in 0..7 {
                    x.1[i] += v[i];
                }
            }
            None => pool.push((p.champion_id, v)),
        }
    }
    pool.sort_by(|x, y| y.1[0].total_cmp(&x.1[0]));
    let wins = played.iter().filter(|g| win(g.me())).count();
    let plen = played.len();
    let form = form_of(shown, |g| kda(&g.me().stats));
    let cname = |id: i64| dd.champs.get(&id).map(|c| c.name.clone()).unwrap_or_default();
    let mut quick = vec![];
    if plen > 0 {
        let wr = wins as f64 / plen as f64;
        quick.push(stat(pct0(wr), tr!("Winrate récent", "Recent win rate"), good(wr >= 0.5)));
        quick.push(stat(d2(played.iter().map(|g| kda(&g.me().stats)).sum::<f64>() / plen as f64), tr!("KDA moyen", "Average KDA"), 0));
        quick.push(stat(plen.to_string(), tr!("Parties analysées", "Games analyzed"), 0));
        if let Some(c) = pool.first() {
            quick.push(stat(cname(c.0), tr!("Champion favori", "Favorite champion"), 0));
        }
    }
    let splash = pool.first().and_then(|c| dd.champs.get(&c.0)).map(|c| img_splash(&c.id)).unwrap_or_default();
    let own = st.puuid.is_none();
    let icon = img_icon(&dd, st.sum.profile_icon_id);
    let avatar = if own { crate::page_misc::avatar_or(&icon) } else { icon };
    let midnight = midnight_ms();
    let today: Vec<&Game> = games.iter().filter(|g| g.game_creation >= midnight && !is_remake(g)).collect();
    let tw = today.iter().filter(|g| win(g.me())).count();
    let lp_now = crate::saison::current(&st.lp);
    let before = lp_now.iter().filter(|p| p.t < midnight).next_back();
    let delta = before.and_then(|b| lp_now.last().map(|l| l.v - b.v));
    let tkda = if today.is_empty() { 0.0 } else { today.iter().map(|g| kda(&g.me().stats)).sum::<f64>() / today.len() as f64 };
    let twr = if today.is_empty() { 0.0 } else { tw as f64 / today.len() as f64 };
    let mut session = vec![stat(tf!("{tw}V {}D", "{tw}W {}L", today.len() - tw), tf!("{}% de victoires", "{}% win rate", (twr * 100.0).round()), 0), stat(d2(tkda), tr!("KDA moyen", "Average KDA"), 0)];
    if let Some(dl) = delta {
        session.push(stat(format!("{} LP", signed(dl)), "Solo/Duo", good(dl >= 0)));
    }
    let mut recent: Vec<&Game> = games.iter().filter(|g| !is_remake(g)).collect();
    recent.sort_by_key(|g| std::cmp::Reverse(g.game_creation));
    let run = streak(recent.iter().map(|g| win(g.me())));
    let settings = crate::store::settings();
    let played_ms: i64 = today.iter().map(|g| g.game_duration * 1000).sum();
    if played_ms > 0 {
        session.push(stat(span(played_ms), tr!("En partie", "In game"), 0));
    }
    let session_note = match run {
        Some((false, count)) if count >= 3 && settings.tilt_advice => tf!("{count} défaites d'affilée : une pause de 10 minutes aide souvent à repartir.", "{count} losses in a row: a 10-minute break often helps."),
        _ if settings.tilt_advice => dip(&recent.iter().map(|g| kda(&g.me().stats)).collect::<Vec<_>>()).map(|(now, usual)| tf!("Tes 3 dernières parties sont sous ton niveau : KDA {} au lieu de {}. Une pause peut aider.", "Your last 3 games are below your usual level: {} KDA instead of {}. A break can help.", d2(now), d2(usual))).unwrap_or_default(),
        _ => String::new(),
    };
    if own {
        fill_mini(
            &tf!("{tw}V {}D", "{tw}W {}L", today.len() - tw),
            &tf!("{} % de victoires aujourd'hui", "{}% win rate today", (twr * 100.0).round()),
            &d2(tkda),
            &delta.map(|x| format!("{} LP", signed(x))).unwrap_or_default(),
            &if settings.session_goal > 0 { goal_text(settings.session_goal, tw) } else { String::new() },
        );
    }
    let session_copy = tf!("Session du jour : {tw}V {}D ({} %), KDA {}{}", "Today's session: {tw}W {}L ({}%), KDA {}{}", today.len() - tw, (twr * 100.0).round(), d2(tkda), delta.map(|x| format!(", {} LP", signed(x))).unwrap_or_default());
    let queue_label = |k: i64| st.queues.get(&k).cloned().unwrap_or_else(|| tf!("File {k}", "Queue {k}"));
    let mut queue_opts = vec![opt("q:0", tr!("Tous les modes", "All modes"), st.filter.queue == 0)];
    queue_opts.extend(queues_in(games).into_iter().map(|q| opt(format!("q:{q}"), queue_label(q), st.filter.queue == q)));
    let mut champ_ids = champs_in(games);
    champ_ids.sort_by_key(|c| fold(&cname(*c)));
    let mut champ_opts = vec![opt("c:0", tr!("Tous les champions", "All champions"), st.filter.champ == 0)];
    champ_opts.extend(champ_ids.into_iter().map(|c| {
        let name = cname(c);
        opt(format!("c:{c}"), if name.is_empty() { c.to_string() } else { name }, st.filter.champ == c)
    }));
    let periods = [(0i64, tr!("Toute période", "All time")), (1, tr!("Aujourd'hui", "Today")), (7, tr!("7 jours", "7 days")), (30, tr!("30 jours", "30 days"))].iter().map(|(k, l)| opt(format!("p:{k}"), l, st.period == *k)).collect();
    let results = [("", tr!("Toutes", "All")), ("win", tr!("Victoires", "Wins")), ("loss", tr!("Défaites", "Losses"))].iter().map(|(k, l)| opt(format!("r:{k}"), l, st.filter.result == *k)).collect();
    let ranks = [("RANKED_SOLO_5x5", tr!("Classé Solo/Duo", "Ranked Solo/Duo")), ("RANKED_FLEX_SR", tr!("Classé Flex", "Ranked Flex")), ("CHERRY", "Arena")]
        .iter()
        .map(|(k, l)| {
            let q = st.ranks.get(*k);
            RankRow {
                emblem: ss(img_emblem(q.filter(|q| has_rank(Some(q))).map_or("unranked", |q| q.tier.as_str()))),
                has: has_rank(q),
                label: ss(l),
                value: ss(rank_label(q)),
                color: q.filter(|q| has_rank(Some(q))).map(|q| tier_color(&q.tier)).unwrap_or(dark),
                sub: ss(q.filter(|q| q.wins + q.losses > 0).map(|q| tf!("{}V {}D, {}%", "{}W {}L, {}%", q.wins, q.losses, (q.wins as f64 / (q.wins + q.losses) as f64 * 100.0).round())).unwrap_or_default()),
            }
        })
        .chain(crate::saison::rows(&st.sum.puuid, &st.ranks, &st.lp, own))
        .collect();
    let perfs = pool
        .iter()
        .take(6)
        .map(|(c, x)| Perf {
            icon: ss(img_champ(&dd, *c)),
            title: ss(cname(*c)),
            sub: ss(format!("{} KDA", d1(x[2] / x[0]))),
            right: ss(pct0(x[1] / x[0])),
            right_sub: ss(tf!("{} parties", "{} games", x[0])),
            tone: good(x[1] / x[0] >= 0.5),
            route: ss(format!("champion/{c}")),
        })
        .collect();
    let tops = pool
        .iter()
        .take(3)
        .map(|(c, x)| {
            let time: i64 = played.iter().filter(|g| g.me().champion_id == *c).map(|g| g.game_duration * 1000).sum();
            let wr = x[1] / x[0];
            TopChamp {
                splash: ss(dd.champs.get(c).map(|c| img_splash(&c.id)).unwrap_or_default()),
                name: ss(cname(*c)),
                games: ss(tf!("{} partie{}, KDA {}", "{} game{}, KDA {}", x[0], crate::lang::s(x[0] as usize), d2(x[2] / x[0]))),
                time: ss(tf!("{} en jeu", "{} in game", span(time))),
                wr: ss(pct0(wr)),
                share: wr as f32,
                tone: good(wr >= 0.5),
                route: ss(format!("champion/{c}")),
            }
        })
        .collect();
    let psort = if st.pool_sort.is_empty() { "games" } else { st.pool_sort.as_str() };
    let pdesc = st.pool_sort.is_empty() || st.pool_desc;
    let (pool_cols, pool_rows, mates_empty): (Vec<Col>, Vec<TRow>, bool) = if st.sub == "mates" {
        let full: Vec<&Game> = shown.iter().filter(|g| !is_remake(g)).filter_map(|g| st.details.get(&g.game_id).map(|x| &**x)).collect();
        let mates: Vec<Mate> = played_with(full, &st.sum.puuid).into_iter().filter(|m| m.games >= 2).take(50).collect();
        let rows: Vec<TRow> = mates
            .iter()
            .map(|m| {
                let wr = m.wins as f64 / m.games as f64;
                row(vec![txt(&m.name), txt(m.games.to_string()), toned(pct0(wr), good(wr >= 0.5)), txt(side(m))], format!("profil/{}", m.puuid))
            })
            .collect();
        let empty = rows.is_empty();
        (vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Parties ensemble", "Games together"), 140.0), col(tr!("Victoire", "Victory"), 100.0), col(tr!("Côté", "Side"), 150.0)], rows, empty)
    } else {
        let key = |x: &[f64; 7]| match psort {
            "wr" => x[1] / x[0],
            "kda" => x[2] / x[0],
            "cs" => x[3] / x[0],
            "dmg" => x[4] / x[0],
            "lp" => if x[6] > 0.0 { x[5] } else { f64::MIN },
            _ => x[0],
        };
        let mut sorted = pool.clone();
        sorted.sort_by(|a, b| if pdesc { key(&b.1).total_cmp(&key(&a.1)) } else { key(&a.1).total_cmp(&key(&b.1)) });
        let th = |k: &str, l: &str, px: f32| sort_col(l, px, format!("psort:{k}"), psort == k, pdesc);
        let rows = sorted
            .iter()
            .map(|(c, x)| {
                let lp = if x[6] > 0.0 { toned(format!("{} LP", signed(x[5] as i64)), good(x[5] >= 0.0)) } else { txt("-") };
                row(vec![iconed(cname(*c), img_champ(&dd, *c)), txt(x[0].to_string()), toned(pct0(x[1] / x[0]), good(x[1] / x[0] >= 0.5)), txt(d2(x[2] / x[0])), txt(d1(x[3] / x[0])), txt(k1(x[4] / x[0])), lp], format!("champion/{c}"))
            })
            .collect();
        (vec![col("Champion", 0.0), th("games", tr!("Parties", "Games"), 80.0), th("wr", tr!("Victoire", "Victory"), 90.0), th("kda", "KDA", 70.0), th("cs", "CS/min", 80.0), th("dmg", tr!("Dégâts", "Damage"), 80.0), th("lp", "LP", 80.0)], rows, false)
    };
    let filtered = st.filter != HistoryFilter::default();
    let (name, tag, level) = (st.sum.game_name.clone(), st.sum.tag_line.clone(), st.sum.summoner_level);
    let data = ProfileData {
        ask: false,
        loading: false,
        error: ss(""),
        splash: ss(splash),
        avatar: ss(avatar),
        level: ss(level.to_string()),
        name: ss(name),
        tag: ss(tag),
        quick: ms(quick),
        sub: ss(&st.sub),
        tabs: ms(vec![opt("sub:apercu", tr!("Aperçu", "Overview"), st.sub == "apercu"), opt("sub:pool", "Champions", st.sub == "pool"), opt("sub:mates", tr!("À joué avec", "Played with"), st.sub == "mates"), opt(if own { "go:analyses".to_string() } else { format!("go:analyses/resume/{}", st.sum.puuid) }, tr!("Analyses", "Analysis"), false)]),
        show_filters: !games.is_empty(),
        queue_label: ss(if st.filter.queue == 0 { tr!("Tous les modes", "All modes").to_string() } else { queue_label(st.filter.queue) }),
        queue_opts: ms(queue_opts),
        champ_label: ss(if st.filter.champ == 0 { tr!("Tous les champions", "All champions").to_string() } else { cname(st.filter.champ) }),
        champ_opts: ms(champ_opts),
        results: ms(results),
        periods: ms(periods),
        period_label: ss(match st.period { 1 => tr!("Aujourd'hui", "Today"), 7 => tr!("7 jours", "7 days"), 30 => tr!("30 jours", "30 days"), _ => tr!("Toute période", "All time") }),
        show_session: own,
        session_empty: today.is_empty(),
        tops: ms(if st.sub == "pool" { tops } else { vec![] }),
        session_last: ss(last_session(&recent)),
        session: ms(session),
        session_strip: ms(today.iter().take(12).rev().map(|g| win(g.me())).collect()),
        session_note: ss(session_note),
        goal_text: ss(goal_text(settings.session_goal, tw)),
        versus_title: ss(if own { String::new() } else { tf!("Toi face à {}", "You vs {}", st.sum.game_name) }),
        versus: ms(if own {
            Vec::new()
        } else {
            let duel = st.versus.get_or_init(|| {
                let mut own_games: Vec<Game> = crate::store::keys_with("rw-games-")
                    .iter()
                    .filter_map(|k| crate::store::load::<Vec<Game>>(k))
                    .max_by_key(|l| l.iter().map(|g| g.game_creation).max().unwrap_or(0))
                    .unwrap_or_default();
                own_games.retain(|g| !is_remake(g));
                let mine: Vec<&Game> = own_games.iter().collect();
                let theirs: Vec<&Game> = games.iter().filter(|g| !is_remake(g)).collect();
                versus(&mine, &theirs, &|id| cname(id))
            });
            duel.iter().map(|(label, me, them)| Versus { label: ss(label), mine: ss(me), theirs: ss(them) }).collect()
        }),
        pin_label: ss(match st.puuid.as_deref() {
            Some(puuid) => {
                let pinned: Vec<Value> = crate::store::load("rw-pinned").unwrap_or_default();
                if pinned.iter().any(|p| p["puuid"] == puuid) { tr!("Détacher", "Unpin") } else { tr!("Épingler", "Pin") }
            }
            None => "",
        }),
        insights: ms(insights(
            &recent,
            chrono::Utc::now().timestamp_millis(),
            midnight,
            &|t| {
                use chrono::{Datelike, TimeZone, Timelike};
                chrono::Local.timestamp_millis_opt(t).single().map_or(Slot { hour: 0, weekday: 0 }, |d| Slot { hour: d.hour(), weekday: d.weekday().num_days_from_monday() })
            },
            &|id| cname(id),
        )),
        ranks: ms(ranks),
        has_lp: lp_now.len() > 1,
        lp: lp_data(lp_now, "LP"),
        recent_title: ss(crate::text::last_games(plen)),
        wr: if plen > 0 { wins as f32 / plen as f32 } else { 0.0 },
        wr_text: ss(tf!("{wins}V - {}D", "{wins}W - {}L", plen - wins)),
        form_line: ss(form.streak.filter(|x| x.1 >= 2).map(|x| tf!("{} {} de suite", "{} {} in a row", x.1, if x.0 { tr!("victoires", "wins") } else { tr!("défaites", "losses") })).unwrap_or_default()),
        form_tone: good(form.streak.is_some_and(|x| x.0)),
        form_strip: ms(form.strip.clone()),
        kda_line: ss(match (form.kda_now, form.kda_before) {
            (Some(x), Some(y)) => tf!("KDA {} sur les 5 dernières, {} sur les 5 d'avant", "KDA {} over the last 5, {} over the 5 before", d2(x), d2(y)),
            _ => String::new(),
        }),
        perfs: ms(perfs),
        games_loading: st.sub == "mates" && st.mates_loading,
        empty_title: ss(if mates_empty && !shown.is_empty() { tr!("Aucun joueur croisé dans au moins deux parties", "No player met in at least two games") } else if !shown.is_empty() { "" } else if games.is_empty() { tr!("Aucune partie", "No games") } else { tr!("Aucune partie avec ces filtres", "No games with these filters") }),
        empty_filtered: filtered && !games.is_empty(),
        more: st.sub == "apercu" && shown.len() > st.visible,
        queues: ms(by_queue(shown)
            .iter()
            .map(|(q, t)| {
                let wr = t.wins as f64 / t.games as f64;
                Perf { icon: ss(""), title: ss(queue_label(*q)), sub: ss(format!("{} KDA", d1(t.kda / t.games as f64))), right: ss(pct0(wr)), right_sub: ss(tf!("{} parties", "{} games", t.games)), tone: good(wr >= 0.5), route: ss("") }
            })
            .collect()),
        mastery: ms(st
            .mastery
            .iter()
            .take(5)
            .map(|(c, level, points)| Perf { icon: ss(img_champ(&dd, *c)), title: ss(cname(*c)), sub: ss(tf!("Niveau {level}", "Level {level}")), right: ss(fr(*points)), right_sub: ss("points"), tone: 0, route: ss(format!("champion/{c}")) })
            .collect()),
        pool_cols: ms(pool_cols),
        pool_rows: ms(pool_rows),
    };
    let vis: Vec<Game> = if rebuild_rows { shown.iter().take(st.visible).cloned().collect() } else { vec![] };
    if own {
        let home = home_data(&played, games, &st.filter, wins, &st.queues);
        a.data().set_home(home);
        crate::favs::home(a);
        fill_plus(a, &dd);
    }
    a.data().set_profile(data);
    crate::tabs::render(a);
    a.profile.session_copy = session_copy;
    if rebuild_rows {
        let st = &a.profile;
        let puuid = st.sum.puuid.clone();
        let mut rows: Vec<MatchRow> = vis.iter().map(|g| match_row(g, &puuid, &dd, &st.queues, st.details.get(&g.game_id).map(|x| &**x), &st.lp, st.games.as_deref().unwrap_or(&[]))).collect();
        day_marks(&mut rows, &vis, &st.lp, st.games.as_deref().unwrap_or(&[]));
        let model = Rc::new(VecModel::from(rows));
        a.data().set_matches(ModelRc::from(model.clone()));
        a.profile.rows = Some(model);
        a.profile.shown = vis.iter().map(|g| g.game_id).collect();
        fetch_details(a, vis);
    }
}

fn fetch_all_details(a: &mut App) {
    let Some(games) = &a.profile.games else { return };
    let missing: Vec<i64> = games.iter().filter(|g| !is_remake(g)).map(|g| g.game_id).filter(|id| !a.profile.details.contains_key(id)).collect();
    if missing.is_empty() || a.profile.mates_loading {
        return;
    }
    a.profile.mates_loading = true;
    let gen = a.gen;
    spawn(async move {
        let gate = Arc::new(tokio::sync::Semaphore::new(6));
        let mut set = tokio::task::JoinSet::new();
        for id in missing {
            let gate = gate.clone();
            set.spawn(async move {
                let _p = gate.acquire().await.ok()?;
                game_details(id).await.ok().map(|g| (id, g))
            });
        }
        let mut got = vec![];
        while let Some(r) = set.join_next().await {
            if let Ok(Some(x)) = r {
                got.push(x);
            }
        }
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            a.profile.mates_loading = false;
            a.profile.details.extend(got);
            if a.profile.sub == "mates" {
                render(a, false);
            }
        });
    });
}

fn fetch_details(a: &App, vis: Vec<Game>) {
    let gen = a.gen;
    let missing: Vec<i64> = vis.iter().map(|g| g.game_id).filter(|id| !a.profile.details.contains_key(id)).collect();
    spawn(async move {
        let gate = Arc::new(tokio::sync::Semaphore::new(5));
        for id in missing {
            let gate = gate.clone();
            spawn(async move {
                let Ok(_p) = gate.acquire().await else { return };
                if let Ok(full) = game_details(id).await {
                    on_ui(move |a| {
                        if a.gen != gen {
                            return;
                        }
                        a.profile.details.insert(id, full.clone());
                        let Some(i) = a.profile.shown.iter().position(|x| *x == id) else { return };
                        let Some(dd) = a.d.clone() else { return };
                        let st = &a.profile;
                        let Some(g) = st.games.as_ref().and_then(|l| l.iter().find(|g| g.game_id == id)) else { return };
                        let mut r = match_row(g, &st.sum.puuid, &dd, &st.queues, Some(&full), &st.lp, st.games.as_deref().unwrap_or(&[]));
                        if let Some(m) = &st.rows {
                            if let Some(old) = m.row_data(i) {
                                (r.day, r.day_sub, r.day_lp, r.day_good) = (old.day, old.day_sub, old.day_lp, old.day_good);
                                m.set_row_data(i, r);
                            }
                        }
                    });
                }
            });
        }
    });
}

#[derive(Default)]
pub struct MatchState {
    pub game: Option<Arc<Game>>,
    pub frames: Vec<Value>,
    pub puuid: String,
    pub metric: String,
    pub queues: Arc<HashMap<i64, String>>,
    pub share: Option<ShareData>,
    pub share_win: Option<crate::ShareWindow>,
    pub histories: HashMap<String, Vec<i64>>,
    pub tab: String,
    pub filter: String,
    pub recent: Option<Vec<Game>>,
    pub lp: Option<i64>,
}

pub fn open_match(a: &mut App, game_id: i64, puuid: String) {
    a.match_.game = None;
    a.match_.frames.clear();
    a.match_.puuid = puuid.clone();
    a.match_.metric = "cs".into();
    a.match_.histories.clear();
    a.match_.tab = "resume".into();
    a.match_.filter = "all".into();
    a.match_.recent = None;
    a.data().set_match(MatchPage { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let (dd, g, q) = tokio::join!(ddragon(), game_details(game_id), queue_names());
        let res = match (dd, g) {
            (Ok(d), Ok(g)) => {
                let lp = stored_lp(&puuid, &g);
                Ok((d, g, q.unwrap_or_default(), lp))
            }
            (Err(e), _) | (_, Err(e)) => Err(e),
        };
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match res {
                Ok((d, g, q, lp)) => {
                    a.d = Some(d);
                    a.match_.lp = lp;
                    let mut players: Vec<String> = g.participant_identities.iter().map(|x| x.player.puuid.clone()).filter(|p| !p.is_empty()).collect();
                    a.match_.game = Some(g);
                    a.match_.queues = q;
                    players.sort();
                    players.dedup();
                    let count = players.len();
                    render_match(a);
                    for puuid in players {
                        spawn(async move {
                            let ids: Vec<i64> = history(&puuid, 20).await.unwrap_or_default().iter().map(|x| x.game_id).collect();
                            on_ui(move |a| {
                                if a.gen == gen {
                                    a.match_.histories.insert(puuid, ids);
                                    if a.match_.histories.len() == count {
                                        render_match(a);
                                    }
                                }
                            });
                        });
                    }
                }
                Err(e) => a.data().set_match(MatchPage { error: ss(crate::text::friendly_error(&e)), ..Default::default() }),
            }
        });
    });
    spawn(async move {
        if let Ok(frames) = timeline(game_id).await {
            on_ui(move |a| {
                if a.gen == gen {
                    a.match_.frames = frames;
                    render_match(a);
                }
            });
        }
    });
}

pub fn frame_val(f: &Value, pid: i64, m: &str) -> i64 {
    let x = &f["participantFrames"][pid.to_string()];
    let i = |k: &str| x[k].as_i64().unwrap_or(0);
    match m {
        "cs" => i("minionsKilled") + i("jungleMinionsKilled"),
        "gold" => i("totalGold"),
        _ => i("xp"),
    }
}

pub fn lane_opponent<'a>(g: &'a Game, p: &Participant, frames: &[Value]) -> Option<&'a Participant> {
    let smite = |x: &Participant| x.spell1_id == SMITE || x.spell2_id == SMITE;
    let enemies: Vec<&Participant> = g.participants.iter().filter(|x| x.team_id != p.team_id).collect();
    if smite(p) {
        return enemies.into_iter().find(|x| smite(x));
    }
    let f = frames.get(10.min(frames.len().saturating_sub(1)))?;
    let cs_at = |x: &Participant| f["participantFrames"][x.participant_id.to_string()]["minionsKilled"].as_i64().unwrap_or(0);
    let by_cs = |list: Vec<&'a Participant>| {
        let mut l: Vec<&'a Participant> = list.into_iter().filter(|x| !smite(x)).collect();
        l.sort_by_key(|x| std::cmp::Reverse(cs_at(x)));
        l
    };
    let mine = by_cs(g.participants.iter().filter(|x| x.team_id == p.team_id).collect());
    let idx = mine.iter().position(|x| x.participant_id == p.participant_id)?;
    by_cs(enemies).get(idx).copied()
}

pub fn score(g: &Game, p: &Participant, f: &dyn Fn(&Participant) -> f64) -> i64 {
    let v = f(p);
    (100.0 * g.participants.iter().filter(|x| f(x) < v).count() as f64 / (g.participants.len().max(2) - 1) as f64).round() as i64
}

pub fn score_view(k: &str, v: i64) -> Score {
    let color = if v >= 80 {
        0x3ddc97
    } else if v >= 60 {
        0xe3b34c
    } else if v >= 40 {
        0x8fa6ff
    } else {
        0xff6b7d
    };
    Score { k: ss(k), v: ss(v.to_string()), value: v as f32 / 100.0, grade: ss(grade(v)), color: hex(color) }
}

pub fn grade(s: i64) -> &'static str {
    if s >= 80 {
        "Excellent"
    } else if s >= 60 {
        tr!("Bon", "Good")
    } else if s >= 40 {
        tr!("Moyen", "Average")
    } else {
        tr!("À travailler", "Needs work")
    }
}

fn hex(v: u32) -> Color {
    Color::from_argb_encoded(0xff000000 | v)
}

pub fn scoreboard_with(g: &Game, d: &DD, puuid: &str, histories: &HashMap<String, Vec<i64>>) -> (Vec<Col>, Vec<TRow>) {
    let cols = vec![col("", 0.0), col("K / D / A", 120.0), col("KP", 70.0), col("CS", 110.0), col(tr!("Dégâts", "Damage"), 170.0), col(tr!("Objets", "Items"), 240.0)];
    let min = g.game_duration as f64 / 60.0;
    let max_dmg = g.participants.iter().map(|x| n(&x.stats, "totalDamageDealtToChampions")).fold(1.0, f64::max);
    let my_team = g.find(puuid).map(|x| x.team_id).unwrap_or(100);
    let mut rows = vec![];
    for t in [my_team, if my_team == 100 { 200 } else { 100 }] {
        let list: Vec<&Participant> = g.participants.iter().filter(|x| x.team_id == t).collect();
        let team_ids: Vec<(String, Vec<i64>)> = list.iter().map(|x| g.who(x.participant_id).map(|w| w.puuid.clone()).unwrap_or_default()).map(|p| { let ids = histories.get(&p).cloned().unwrap_or_default(); (p, ids) }).collect();
        let groups = crate::history::party_marks(&crate::history::parties(&team_ids, g.game_id), puuid, t == my_team);
        let won = list.first().is_some_and(|p| win(p));
        let sum = |k: &str| list.iter().map(|x| n(&x.stats, k)).sum::<f64>() as i64;
        let (k, de, asst) = (sum("kills"), sum("deaths"), sum("assists"));
        let team_kills = k.max(1) as f64;
        let mut head = toned(if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }, good(won));
        head.sub = ss(if t == my_team { tr!("Ton équipe", "Your team") } else { tr!("Adversaires", "Enemies") });
        let mut hr = row(vec![head, toned(format!("{k} / {de} / {asst}"), 4), txt(""), txt(""), txt(""), txt("")], "");
        hr.header = true;
        rows.push(hr);
        for x in list {
            let who = g.who(x.participant_id);
            let dmg = n(&x.stats, "totalDamageDealtToChampions");
            let mut c0 = iconed(who.map(|w| w.game_name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "?".into()), img_champ(d, x.champion_id));
            let group = who.and_then(|w| groups.get(&w.puuid));
            c0.sub = ss(format!("#{}", who.map(|w| w.tag_line.clone()).unwrap_or_default()));
            c0.mark = crate::history::mark_color(group);
            c0.label = crate::history::mark_label(group);
            let mut c1 = txt(format!("{} / {} / {}", n(&x.stats, "kills"), n(&x.stats, "deaths"), n(&x.stats, "assists")));
            c1.sub = ss(format!("{} KDA", d2(kda(&x.stats))));
            let mut c3 = txt((cs(&x.stats) as i64).to_string());
            c3.sub = ss(format!("{}/min", d1(cs(&x.stats) / min.max(0.01))));
            let mut c4 = txt(fr(dmg as i64));
            c4.bar = (dmg / max_dmg) as f32;
            c4.use_color = true;
            c4.color = hex(0xff6b7d);
            let mut c5 = txt("");
            c5.kind = 2;
            c5.icons = ms((0..7).map(|k| n(&x.stats, &format!("item{k}")) as i64).map(|id| ss(if id != 0 { img_item(d, id) } else { String::new() })).collect());
            let pu = who.map(|w| w.puuid.clone()).unwrap_or_default();
            let mut r = row(vec![c0, c1, txt(format!("{}%", ((n(&x.stats, "kills") + n(&x.stats, "assists")) / team_kills * 100.0).round())), c3, c4, c5], if pu.is_empty() { String::new() } else { format!("profil/{pu}") });
            r.me = pu == puuid;
            rows.push(r);
        }
    }
    (cols, rows)
}

fn render_match(a: &mut App) {
    let Some(d) = a.d.clone() else { return };
    let Some(g) = a.match_.game.clone() else { return };
    let puuid = a.match_.puuid.clone();
    let Some(p) = g.find(&puuid) else {
        a.data().set_match(MatchPage { error: ss(tr!("Joueur absent de cette partie.", "Player missing from this game.")), ..Default::default() });
        return;
    };
    let frames = &a.match_.frames;
    let s = &p.stats;
    let min = g.game_duration as f64 / 60.0;
    let opp = if frames.is_empty() { None } else { lane_opponent(&g, p, frames) };
    let opp_name = opp.and_then(|o| g.who(o.participant_id)).map(|w| w.game_name.clone()).filter(|x| !x.is_empty());
    let at = 14.min(frames.len().saturating_sub(1));
    let diff = |m: &str| match opp {
        Some(o) if at > 0 => frame_val(&frames[at], p.participant_id, m) - frame_val(&frames[at], o.participant_id, m),
        _ => 0,
    };
    let team_kills: f64 = g.participants.iter().filter(|x| x.team_id == p.team_id).map(|x| n(&x.stats, "kills")).sum();
    let kp = |x: &Participant| (n(&x.stats, "kills") + n(&x.stats, "assists")) / g.participants.iter().filter(|y| y.team_id == x.team_id).map(|y| n(&y.stats, "kills")).sum::<f64>().max(1.0);
    let first = if g.map_id == 12 { (tr!("Résistance", "Tankiness"), score(&g, p, &|x| n(&x.stats, "totalDamageTaken") + n(&x.stats, "damageSelfMitigated"))) } else { ("Farming", score(&g, p, &|x| cs(&x.stats))) };
    let mut scores: Vec<(&str, i64)> = vec![first, ("Combat", score(&g, p, &|x| kda(&x.stats) + kp(x) * 3.0 + n(&x.stats, "totalDamageDealtToChampions") / 10000.0))];
    let public = crate::public::is_public(g.game_id);
    if g.map_id == 11 && !public {
        scores.push(("Vision", score(&g, p, &|x| n(&x.stats, "visionScore"))));
    }
    if !public {
        scores.push((tr!("Objectifs", "Objectives"), score(&g, p, &|x| n(&x.stats, "damageDealtToObjectives"))));
    }
    let best = scores.iter().max_by_key(|x| x.1).map(|x| x.0.to_lowercase()).unwrap_or_default();
    let (cs_d, gold_d) = (diff("cs"), diff("gold"));
    let summary = match opp {
        Some(o) if at >= 10 => tf!("À {at} min, tu avais {} CS et {} or {} sur {} ({}).", "At {at} min, you were {} CS and {} gold {} {} ({}).", cs_d.abs(), fr(gold_d.abs()), if gold_d >= 0 { tr!("d'avance", "ahead of") } else { tr!("de retard", "behind") }, opp_name.clone().unwrap_or_else(|| tr!("ton adversaire", "your opponent").into()), d.champs.get(&o.champion_id).map(|c| c.name.clone()).unwrap_or_default()),
        _ if g.map_id == 12 => tf!("{}% de participation aux kills, {} dégâts subis et {} s de contrôle sur les adversaires.", "{}% kill participation, {} damage taken and {} s of crowd control on enemies.", ((n(s, "kills") + n(s, "assists")) / team_kills.max(1.0) * 100.0).round(), fr(n(s, "totalDamageTaken") as i64), n(s, "timeCCingOthers")),
        _ => tf!("{} CS/min, {}% de participation aux kills.", "{} CS/min, {}% kill participation.", d1(cs(s) / min.max(0.01)), ((n(s, "kills") + n(s, "assists")) / team_kills.max(1.0) * 100.0).round()),
    };
    let remake = g.game_duration < 300;
    let qlabel = a.match_.queues.get(&g.queue_id).cloned().unwrap_or_else(|| tf!("File {}", "Queue {}", g.queue_id));
    let bd = badges(&g, &puuid);
    let splash = d.champs.get(&p.champion_id).map(|c| img_splash(&c.id)).unwrap_or_default();
    let hero = crate::history::highlight(&g, p);
    let kda_text = format!("{} / {} / {}", n(s, "kills"), n(s, "deaths"), n(s, "assists"));
    let side: Vec<(&str, String, &str)> = if g.map_id == 12 {
        vec![
            ("", kda_text, "KDA"),
            ("totalDamageDealtToChampions", fr(n(s, "totalDamageDealtToChampions") as i64), tr!("Dégâts aux champions", "Damage to champions")),
            ("totalDamageTaken", fr(n(s, "totalDamageTaken") as i64), tr!("Dégâts subis", "Damage taken")),
            ("timeCCingOthers", format!("{} s", n(s, "timeCCingOthers")), tr!("Contrôle des foules", "Crowd control")),
            ("totalHeal", fr(n(s, "totalHeal") as i64), tr!("Soins", "Healing")),
            ("goldEarned", fr(n(s, "goldEarned") as i64), tr!("Or gagné", "Gold earned")),
        ]
    } else {
        vec![
            ("", kda_text, "KDA"),
            ("totalDamageDealtToChampions", fr(n(s, "totalDamageDealtToChampions") as i64), tr!("Dégâts aux champions", "Damage to champions")),
            ("largestCriticalStrike", fr(n(s, "largestCriticalStrike") as i64), tr!("Plus gros critique", "Largest critical strike")),
            ("goldEarned", fr(n(s, "goldEarned") as i64), tr!("Or gagné", "Gold earned")),
            ("", fr(cs(s) as i64), "CS"),
            ("totalHeal", fr(n(s, "totalHeal") as i64), tr!("Soins", "Healing")),
        ]
    };
    let share = ShareData {
        label: ss(&qlabel),
        result: ss(if remake { "REMAKE" } else if win(p) { tr!("VICTOIRE", "VICTORY") } else { tr!("DÉFAITE", "DEFEAT") }),
        tone: if remake { 0 } else { good(win(p)) },
        mvp: bd.iter().any(|b| b == "MVP"),
        duration: ss(mmss(g.game_duration as f64)),
        damage: ss(fr(hero.2 as i64)),
        hero: ss(hero.1),
        stats: ms(side.into_iter().filter(|(key, _, _)| *key != hero.0).take(5).map(|(_, value, label)| stat(value, label, 0)).collect()),
        runes: ms([n(s, "perk0") as i64, n(s, "perkSubStyle") as i64].iter().filter(|id| d.runes.contains_key(id)).map(|id| ss(img_rune(&d, *id))).collect()),
        items: ms((0..7).map(|k| n(s, &format!("item{k}")) as i64).filter(|x| *x != 0).map(|id| ss(img_item(&d, id))).collect()),
        splash: ss(splash),
    };
    a.match_.share = Some(share.clone());
    let chart = build_chart(a, &g, p, opp, &d);
    let objs: Vec<ObjTeam> = {
        let mut teams: Vec<&Value> = g.teams.iter().collect();
        teams.sort_by_key(|t| t["teamId"].as_i64() != Some(p.team_id));
        teams
            .iter()
            .map(|t| {
                let tid = t["teamId"].as_i64().unwrap_or(0);
                let kills: f64 = g.participants.iter().filter(|x| x.team_id == tid).map(|x| n(&x.stats, "kills")).sum();
                let v = |k: &str| t[k].as_i64().unwrap_or(0).to_string();
                let mut stats = vec![stat((kills as i64).to_string(), "Kills", 0), stat(v("towerKills"), tr!("Tours", "Towers"), 0)];
                if g.map_id == 11 {
                    stats.extend([stat(v("dragonKills"), "Dragons", 0), stat(v("hordeKills"), tr!("Larves", "Grubs"), 0), stat(v("riftHeraldKills"), tr!("Héraut", "Herald"), 0), stat(v("baronKills"), tr!("Nashor", "Baron"), 0)]);
                }
                ObjTeam { title: ss(if tid == p.team_id { tr!("Ton équipe", "Your team") } else { tr!("Adversaires", "Enemies") }), mine: tid == p.team_id, stats: ms(stats) }
            })
            .collect()
    };
    let (cols, rows) = scoreboard_with(&g, &d, &puuid, &a.match_.histories);
    let msg = a.data().get_match().share_msg;
    let tab = a.match_.tab.clone();
    let extra = match tab.as_str() {
        "analyse" => crate::match_tabs::analyse(&g, p, opp, &d),
        "lane" => crate::match_tabs::lane(&g, p, opp, frames),
        "morts" => crate::match_tabs::deaths(&g, p, frames, &d),
        "combats" => crate::moments::fights(&g, p, frames, &d),
        "macro" => crate::match_tabs::macro_(&g, p, opp, frames, &d),
        "support" => crate::otp::report(&g, p, frames, &d),
        "chrono" => crate::match_tabs::chrono(&g, p, frames, &d, &a.match_.filter),
        "comparer" => crate::match_tabs::compare(&g, p, a.match_.recent.as_deref(), &puuid, &d, &a.match_.filter),
        "apres" => crate::match_tabs::apres(&g, p, a.match_.recent.as_deref(), &puuid),
        _ => Default::default(),
    };
    let page = MatchPage {
        loading: false,
        error: ss(""),
        result: if remake { 2 } else if win(p) { 0 } else { 1 },
        title: ss(if remake { "Remake" } else if win(p) { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }),
        sub: ss(tf!("{qlabel}, {}, le {}{}", "{qlabel}, {}, {}{}", mmss(g.game_duration as f64), date_long_time(g.game_creation), a.match_.lp.map(|x| format!(", {}{x} LP", if x >= 0 { "+" } else { "" })).unwrap_or_default())),
        champ: ss(img_champ(&d, p.champion_id)),
        badges: badge_list(&bd, 8),
        build_label: ss(tf!("Build {}", "{} build", d.champs.get(&p.champion_id).map(|c| c.name.clone()).unwrap_or_default())),
        build_route: ss(format!("champion/{}", p.champion_id)),
        note: ss(crate::store::get(&format!("rw-note-{}", g.game_id)).unwrap_or_default()),
        share,
        share_msg: msg,
        scores: ms(scores
            .iter()
            .map(|(k, v)| score_view(k, *v))
            .collect()),
        best: ss(best),
        summary: ss(summary),
        has_chart: frames.len() > 1,
        chart,
        objs: ms(objs),
        cols: ms(cols),
        rows: ms(rows),
        tabs: ms(crate::match_tabs::TABS.iter().filter(|x| x.0 != "support" || (g.map_id == 11 && crate::live_draft::role_of(p) == "utility")).map(|(k, l)| opt(format!("mtab:{k}"), l, tab == *k)).collect()),
        tab: ss(&tab),
        x_cols: ms(extra.cols),
        x_rows: ms(extra.rows),
        x_good: ms(extra.good.into_iter().map(ss).collect()),
        x_work: ms(extra.work.into_iter().map(ss).collect()),
        x_note: ss(extra.note),
        x_filters: ms(extra.filters),
    };
    let fav = crate::favs::Fav {
        kind: "match".into(),
        route: a.route(),
        title: tf!("{} avec {}", "{} with {}", page.title, d.champs.get(&p.champion_id).map(|c| c.name.clone()).unwrap_or_default()),
        sub: page.sub.to_string(),
        icon: page.champ.to_string(),
    };
    a.data().set_match(page);
    crate::favs::offer(a, Some(fav));
}

fn build_chart(a: &App, g: &Game, p: &Participant, opp: Option<&Participant>, d: &DD) -> ChartData {
    let frames = &a.match_.frames;
    let m = a.match_.metric.as_str();
    let len = frames.len();
    let val = |pid: i64| frames.iter().map(|f| frame_val(f, pid, m)).collect::<Vec<_>>();
    let mut sets = vec![(tr!("Toi", "You").to_string(), hex(0xc08a1e), val(p.participant_id))];
    if let Some(o) = opp {
        sets.push((d.champs.get(&o.champion_id).map(|c| c.name.clone()).unwrap_or_else(|| tr!("Adversaire", "Opponent").into()), hex(0x7189f0), val(o.participant_id)));
    }
    let max = sets.iter().flat_map(|s| s.2.iter().copied()).max().unwrap_or(1).max(1) as f64;
    let fmt = |v: i64| if m == "gold" { fr(v) } else { v.to_string() };
    let last = len.max(2) - 1;
    let mut ends: Vec<f32> = sets.iter().map(|s| 1.0 - (*s.2.last().unwrap_or(&0) as f64 / max) as f32).collect();
    if ends.len() == 2 && (ends[0] - ends[1]).abs() < 0.07 {
        if ends[0] <= ends[1] {
            ends[1] = ends[0] + 0.07;
        } else {
            ends[0] = ends[1] + 0.07;
        }
    }
    let series = sets
        .iter()
        .zip(ends.iter())
        .map(|(s, e)| {
            let ys: Vec<f32> = s.2.iter().map(|v| 1.0 - (*v as f64 / max) as f32).collect();
            let path = s.2.iter().enumerate().map(|(i, v)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, i as f64 / last as f64 * 1000.0, (1.0 - *v as f64 / max) * 1000.0)).collect::<Vec<_>>().join(" ");
            ChartSeries { name: ss(&s.0), color: s.1, path: ss(path), end_y: *e, values: ms(s.2.iter().map(|v| ss(fmt(*v))).collect()), ys: ms(ys) }
        })
        .collect();
    let _ = g;
    ChartData {
        series: ms(series),
        yticks: ms([0.0, 0.5, 1.0].iter().map(|k| AxisLabel { pos: *k as f32, text: ss(fmt((max * k).round() as i64)) }).collect()),
        xticks: ms((0..len).filter(|i| i % 5 == 0).map(|i| AxisLabel { pos: i as f32 / last as f32, text: ss(i.to_string()) }).collect()),
        len: len as i32,
        mark14: if len > 14 { 14.0 / last as f32 } else { -1.0 },
        tabs: ms([("cs", "CS"), ("gold", tr!("Or", "Gold")), ("xp", "XP")].iter().map(|(k, l)| opt(format!("metric:{k}"), l, m == *k)).collect()),
        unit: ss(match m {
            "gold" => tr!("or", "gold"),
            "cs" => "CS",
            _ => "XP",
        }),
    }
}

fn set_share_msg(a: &App, msg: &str) {
    let mut m = a.data().get_match();
    m.share_msg = ss(msg);
    a.data().set_match(m);
}

fn share_image(a: &mut App) {
    use slint::ComponentHandle;
    use slint::winit_030::{winit, WinitWindowAccessor};
    let Some(share) = a.match_.share.clone() else { return };
    set_share_msg(a, "…");
    let win = match crate::ShareWindow::new() {
        Ok(w) => w,
        Err(e) => {
            set_share_msg(a, &tf!("Copie impossible : {e}", "Copy failed: {e}"));
            return;
        }
    };
    win.global::<crate::Api>().on_img(|u, _| crate::images::img(&u));
    win.global::<crate::Theme>().set_game(ss(&a.game));
    win.global::<crate::Theme>().set_skin(crate::skin(&crate::store::settings().theme));
    win.global::<crate::Theme>().set_color_safe(crate::store::settings().color_safe);
    win.global::<crate::Theme>().set_compact(crate::store::settings().compact);
    crate::tint(&win.global::<crate::Theme>(), &crate::store::settings().accent);
    win.set_share(share);
    crate::OVERLAY_NEXT.store(true, std::sync::atomic::Ordering::SeqCst);
    win.window().set_position(slint::PhysicalPosition::new(-20000, -20000));
    let _ = win.show();
    crate::OVERLAY_NEXT.store(false, std::sync::atomic::Ordering::SeqCst);
    win.window().with_winit_window(|w: &winit::window::Window| w.set_cursor_hittest(false).ok());
    a.match_.share_win = Some(win);
    slint::Timer::single_shot(std::time::Duration::from_millis(900), move || {
        with_app(|a| {
            let Some(win) = a.match_.share_win.take() else { return };
            let done = win.window().take_snapshot().map_err(|e| e.to_string()).and_then(|b| copy_rgba(b.width() as usize, b.height() as usize, b.as_bytes()));
            let _ = win.hide();
            match done {
                Ok(()) => set_share_msg(a, tr!("Image copiée, colle-la sur Discord", "Image copied, paste it on Discord")),
                Err(e) => set_share_msg(a, &tf!("Copie impossible : {e}", "Copy failed: {e}")),
            }
        });
    });
}

pub fn copy_rgba(w: usize, h: usize, rgba: &[u8]) -> Result<(), String> {
    if let Ok(dir) = std::env::var("KAIRO_SNAP") {
        let _ = image::save_buffer(format!("{dir}/share.png"), rgba, w as u32, h as u32, image::ColorType::Rgba8);
        return Ok(());
    }
    let mut c = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    c.set_image(arboard::ImageData { width: w, height: h, bytes: rgba.into() }).map_err(|e| e.to_string())
}

pub fn copy_text(a: &mut App, text: &str, label: &str) {
    let done = arboard::Clipboard::new().and_then(|mut c| c.set_text(text.to_string()));
    match done {
        Ok(()) => a.toast(tf!("{label} copié", "{label} copied")),
        Err(_) => a.toast(tr!("Copie impossible", "Copy failed")),
    }
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("sub:") {
        a.profile.sub = k.into();
        if k == "mates" {
            fetch_all_details(a);
        }
        render(a, true);
    } else if let Some(k) = key.strip_prefix("psort:") {
        let same = a.profile.pool_sort == k || (a.profile.pool_sort.is_empty() && k == "games");
        a.profile.pool_desc = if same { !(a.profile.pool_sort.is_empty() || a.profile.pool_desc) } else { true };
        a.profile.pool_sort = k.into();
        render(a, false);
    } else if let Some(k) = key.strip_prefix("hist-q:") {
        a.profile.filter.text = k.into();
        a.profile.visible = PAGE;
        render(a, true);
    } else if let Some(k) = key.strip_prefix("q:") {
        a.profile.filter.queue = k.parse().unwrap_or(0);
        a.profile.visible = PAGE;
        render(a, true);
    } else if let Some(k) = key.strip_prefix("c:") {
        a.profile.filter.champ = k.parse().unwrap_or(0);
        a.profile.visible = PAGE;
        render(a, true);
    } else if let Some(k) = key.strip_prefix("p:") {
        let days: i64 = k.parse().unwrap_or(0);
        a.profile.period = days;
        a.profile.filter.since = match days {
            0 => 0,
            1 => midnight_ms(),
            n => chrono::Utc::now().timestamp_millis() - n * 86_400_000,
        };
        a.profile.visible = PAGE;
        render(a, true);
    } else if let Some(k) = key.strip_prefix("r:") {
        a.profile.filter.result = k.into();
        a.profile.visible = PAGE;
        render(a, true);
    } else if let Some(k) = key.strip_prefix("mtab:") {
        a.match_.tab = k.into();
        a.match_.filter = "all".into();
        if ["apres", "comparer"].contains(&k) && a.match_.recent.is_none() {
            let puuid = a.match_.puuid.clone();
            let gen = a.gen;
            spawn(async move {
                let mut games = history(&puuid, 20).await.unwrap_or_default();
                for g in games.iter_mut() {
                    if let Ok(full) = game_details(g.game_id).await {
                        *g = (*full).clone();
                    }
                }
                on_ui(move |a| {
                    if a.gen == gen {
                        a.match_.recent = Some(games);
                        render_match(a);
                    }
                });
            });
        }
        render_match(a);
    } else if let Some(k) = key.strip_prefix("mfilter:") {
        a.match_.filter = k.into();
        render_match(a);
    } else if let Some(k) = key.strip_prefix("metric:") {
        a.match_.metric = k.into();
        render_match(a);
    } else {
        match key {
            "clear-filters" => {
                a.profile.filter = HistoryFilter::default();
                a.data().set_hist_q(ss(""));
                render(a, true);
            }
            "more" => {
                a.profile.visible += PAGE;
                render(a, true);
            }
            other if other.starts_with("match-note:") => {
                if let Some(id) = a.match_.game.as_ref().map(|g| g.game_id) {
                    let text = other["match-note:".len()..].trim().chars().take(300).collect::<String>();
                    let key = format!("rw-note-{id}");
                    if text.is_empty() { crate::store::remove(&[key]) } else { crate::store::set(&key, text) }
                }
            }
            "pin-toggle" => {
                if let Some(puuid) = a.profile.puuid.clone() {
                    let name = format!("{}#{}", a.profile.sum.game_name, a.profile.sum.tag_line);
                    let mut list: Vec<Value> = crate::store::load("rw-pinned").unwrap_or_default();
                    let on = toggle_pin(&mut list, &puuid, &name);
                    crate::store::save("rw-pinned", &list);
                    a.toast(if on { tf!("{name} épinglé : il apparaît en tête de la recherche", "{name} pinned: they show up at the top of the search") } else { tf!("{name} retiré des épinglés", "{name} unpinned") });
                    render(a, false);
                }
            }
            "mini-toggle" => {
                let on = toggle_mini();
                a.toast(if on { tr!("Mini fenêtre ouverte, toujours devant les autres", "Mini window open, always on top") } else { tr!("Mini fenêtre fermée", "Mini window closed") });
                render(a, false);
            }
            "goal-next" => {
                let mut s = crate::store::settings();
                s.session_goal = next_goal(s.session_goal);
                crate::store::save_settings(&s);
                render(a, false);
            }
            "copy-session" => {
                let t = a.profile.session_copy.clone();
                copy_text(a, &t, tr!("Résumé", "Summary"));
            }
            "share" => share_image(a),
            "first-match" if std::env::var("KAIRO_SNAP").is_ok() => {
                if let Some(r) = a.profile.rows.as_ref().and_then(|m| m.row_data(0)) {
                    let route = r.route.to_string();
                    a.go(&route);
                }
            }
            "copy-id" if a.game == "lol" => {
                let t = format!("{}#{}", a.profile.sum.game_name, a.profile.sum.tag_line);
                copy_text(a, &t, "Riot ID");
            }
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lp_per_game() {
        let g = |id: i64, at: i64| Game { game_id: id, queue_id: 420, game_creation: at, game_duration: 1800, ..Default::default() };
        let pts = vec![LpPt { t: 0, v: 1000 }, LpPt { t: 5_000_000, v: 1018 }, LpPt { t: 9_000_000, v: 1003 }];
        let (a, b) = (g(1, 1_000_000), g(2, 6_000_000));
        assert_eq!(lp_between(&pts, &a, &[a.clone(), b.clone()]), Some(18));
        assert_eq!(lp_between(&pts, &b, &[a.clone(), b.clone()]), Some(-15));
        let c = g(3, 6_500_000);
        assert_eq!(lp_between(&pts, &b, &[a, b.clone(), c]), None);
    }

    #[test]
    fn home_curves_and_score() {
        assert_eq!(spark(&[1.0], 10.0, 10.0), "");
        assert_eq!(spark(&[2.0, 2.0], 10.0, 10.0), "M0.0 5.0 L10.0 5.0");
        assert_eq!(spark(&[0.0, 1.0], 10.0, 10.0), "M0.0 7.0 L10.0 3.0");
        assert_eq!(score_arc(50), "M40 6A34 34 0 0 1 40.00 74.00");
        assert!(score_arc(100).contains(" 1 1 "));
        assert_eq!(home_score(&[], 0), 0);
        let g = game();
        let s = home_score(&[&g], 1);
        assert!((0..=100).contains(&s));
    }

    fn game() -> Game {
        let part = |id: i64, team: i64, spell: i64, k: i64, dmg: i64| json!({"participantId": id, "teamId": team, "championId": id, "spell1Id": spell, "spell2Id": 4, "stats": {"win": team == 100, "kills": k, "deaths": 1, "assists": 0, "totalDamageDealtToChampions": dmg, "goldEarned": dmg, "visionScore": 1, "totalMinionsKilled": 10 * id, "largestMultiKill": k}});
        serde_json::from_value(json!({"gameId": 1, "gameDuration": 1800, "mapId": 11,
            "participants": [part(1, 100, 14, 5, 9000), part(2, 100, 11, 1, 100), part(3, 200, 14, 0, 50), part(4, 200, 11, 0, 60)],
            "participantIdentities": [{"participantId": 1, "player": {"puuid": "a", "gameName": "Moi"}}, {"participantId": 3, "player": {"puuid": "b"}}, {"participantId": 2, "player": {"puuid": "c"}}, {"participantId": 4, "player": {"puuid": "d"}}]})).unwrap()
    }

    #[test]
    fn badges_and_opponent() {
        let g = game();
        let b = badges(&g, "a");
        assert_eq!(b[0], "MVP");
        assert!(["Top dégâts", "Pentakill"].iter().all(|x| b.iter().any(|y| y == x)));
        assert!(badges(&g, "zz").is_empty());
        let frames = vec![json!({"participantFrames": {"1": {"minionsKilled": 5}, "3": {"minionsKilled": 7}}}); 11];
        let p = g.find("a").unwrap();
        assert_eq!(lane_opponent(&g, p, &frames).unwrap().participant_id, 3);
        let j = g.find("c").unwrap();
        assert_eq!(lane_opponent(&g, j, &frames).unwrap().participant_id, 4);
        assert_eq!(score(&g, p, &|x| n(&x.stats, "kills")), 100);
    }

    #[test]
    fn mates() {
        let g1 = game();
        let mut g2 = game();
        g2.game_id = 2;
        for p in &mut g2.participants {
            p.stats.insert("win".into(), json!(p.team_id == 200));
        }
        g2.participant_identities[1].player.puuid = "c".into();
        g2.participant_identities[2].player.puuid = "b".into();
        g2.participant_identities[3].player.puuid = String::new();
        let solo = Game { participants: vec![g1.participants[0].clone()], ..Default::default() };
        let list = played_with([&g1, &g2, &solo], "a");
        assert_eq!(list.len(), 3);
        let get = |id: &str| list.iter().find(|m| m.puuid == id).unwrap();
        assert_eq!((get("b").games, get("b").wins, get("b").ally), (2, 1, 1));
        assert_eq!((get("c").games, get("c").wins, get("c").ally), (2, 1, 1));
        assert_eq!((list[2].puuid.as_str(), list[2].games, list[2].ally), ("d", 1, 0));
        assert_eq!(side(get("b")), "Allié 1, adv. 1");
        assert_eq!(side(&list[2]), "Adversaire");
        assert!(played_with([&g1], "zz").is_empty());
    }

    #[test]
    fn lp() {
        let d = lp_data(&[LpPt { t: 0, v: 100 }, LpPt { t: 864_000_00 * 3, v: 150 }], "LP");
        assert_eq!(d.total.as_str(), "+50 LP");
        assert_eq!(d.span.as_str(), "sur 3 jours");
        assert!(lp_data(&[LpPt { t: 0, v: 1 }, LpPt { t: 1000, v: 2 }], "LP").span.starts_with("le "));
        assert_eq!(lp_data(&[LpPt { t: now_ms() - 5, v: 1 }, LpPt { t: now_ms(), v: 2 }], "LP").span.as_str(), "aujourd'hui");
    }
}
