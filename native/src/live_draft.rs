use crate::lang::Tr;
use crate::build_data::position_key;
use crate::history::{kda, win, Game, Participant};
use crate::lol::*;
use crate::opgg::{call, champ_id, meta, opgg_pos, pos_label, MetaRow};
use crate::page_builds::{PlayerInfo, Slot};
use crate::page_profile::{col, iconed, row, toned};
use crate::text::pct0;
use crate::{ms, on_ui, opt, spawn, ss, App};
use crate::{Cell, Chip, LivePick, PickAxis, PickSheet, RadarAxis, TRow};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub const AXES: [Tr; 5] = [Tr("Contre", "Counter"), Tr("Lane", "Lane"), Tr("Scaling", "Scaling"), Tr("Méta", "Meta"), Tr("Synergie", "Synergy")];
const LATE: [&str; 20] = ["Kayle", "Kassadin", "Veigar", "Vayne", "KogMaw", "Jinx", "Smolder", "Nasus", "Azir", "Senna", "AurelionSol", "Ryze", "Viktor", "Jax", "Gangplank", "Cassiopeia", "Twitch", "Zeri", "Kaisa", "Ornn"];
const EARLY: [&str; 14] = ["Renekton", "LeeSin", "Draven", "Pantheon", "Elise", "Leblanc", "RekSai", "Kled", "Lucian", "Talon", "Nidalee", "XinZhao", "Darius", "Rengar"];

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub champ: i64,
    pub tier: i64,
    pub meta_wr: f64,
    pub vs: Vec<(i64, f64, bool)>,
    pub syn: Vec<(i64, f64)>,
    pub scale: f64,
    pub games: usize,
    pub wins: usize,
}

#[derive(Default)]
pub struct DraftState {
    pub tab: String,
    pub sig: String,
    pub pos: String,
    pub picks: Option<Result<Vec<Input>, String>>,
    pub sel: i64,
}

pub fn wr_score(wr: f64) -> f64 {
    (50.0 + (wr - 0.5) * 500.0).clamp(0.0, 100.0)
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    if v.is_empty() {
        50.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

pub fn axes(x: &Input) -> [f64; 5] {
    let contre = mean(x.vs.iter().map(|v| wr_score(v.1)));
    let lane = mean(x.vs.iter().filter(|v| v.2).map(|v| wr_score(v.1)));
    let meta = wr_score(x.meta_wr) * 0.6 + (6 - x.tier.clamp(1, 5)) as f64 * 8.0;
    let syn = mean(x.syn.iter().map(|v| wr_score(v.1)));
    [contre, lane, x.scale, meta, syn]
}

pub fn score(x: &Input) -> f64 {
    let a = axes(x);
    let base = a[0] * 0.25 + a[1] * 0.25 + a[2] * 0.15 + a[3] * 0.2 + a[4] * 0.15;
    let mastery = if x.games >= 3 { (x.wins as f64 / x.games as f64 - 0.5) * 20.0 + x.games.min(10) as f64 * 0.5 } else { 0.0 };
    base + mastery
}

pub fn est_win(x: &Input) -> f64 {
    0.5 + (score(x) - 50.0) / 500.0
}

pub fn radar_point(i: usize, v: f64) -> (f64, f64) {
    let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::TAU / 5.0;
    let r = 0.8 * v;
    (100.0 + r * a.cos(), 100.0 + r * a.sin())
}

pub fn radar_path(v: &[f64; 5]) -> String {
    let pts: Vec<String> = (0..5)
        .map(|i| {
            let (x, y) = radar_point(i, v[i].clamp(0.0, 100.0));
            format!("{x:.1} {y:.1}")
        })
        .collect();
    format!("M {} Z", pts.join(" L "))
}

fn radar_grid() -> String {
    let mut out: Vec<String> = [25.0, 50.0, 75.0, 100.0].iter().map(|v| radar_path(&[*v; 5])).collect();
    for i in 0..5 {
        let (x, y) = radar_point(i, 100.0);
        out.push(format!("M 100 100 L {x:.1} {y:.1}"));
    }
    out.join(" ")
}

fn scale_prior(c: Option<&Champ>) -> f64 {
    let Some(c) = c else { return 50.0 };
    let tag: f64 = match c.tags.first().map(String::as_str) {
        Some("Marksman") => 68.0,
        Some("Mage") => 62.0,
        Some("Tank") => 58.0,
        Some("Assassin") => 38.0,
        _ => 50.0,
    };
    let bump = if LATE.contains(&c.id.as_str()) {
        18.0
    } else if EARLY.contains(&c.id.as_str()) {
        -16.0
    } else {
        0.0
    };
    (tag + bump).clamp(0.0, 100.0)
}

fn key(d: &DD, champ: i64) -> String {
    d.champs.get(&champ).map(|c| c.id.to_uppercase()).unwrap_or_default()
}

async fn counters(champ: String, pos: String) -> Vec<(String, f64)> {
    let fields = ["data.strong_counters[].{champion_name,my_win_rate,play}", "data.weak_counters[].{champion_name,my_win_rate,play}"];
    let Ok(v) = call("lol_get_champion_analysis", json!({"champion": champ, "position": pos, "game_mode": "ranked", "desired_output_fields": fields})).await else { return vec![] };
    let d = &v["data"];
    d["strong_counters"].as_array().into_iter().chain(d["weak_counters"].as_array()).flatten().filter_map(|x| Some((x["champion_name"].as_str()?.to_string(), x["my_win_rate"].as_f64()?))).collect()
}

async fn synergies(champ: String, ally_pos: String, pos: String) -> Vec<(String, f64)> {
    let Ok(v) = call("lol_get_champion_synergies", json!({"champion": champ, "my_position": ally_pos, "synergy_position": pos, "desired_output_fields": ["data.synergies[].{synergy_champion_name,win_rate,play}"]})).await else { return vec![] };
    v["data"]["synergies"].as_array().into_iter().flatten().filter_map(|x| Some((x["synergy_champion_name"].as_str()?.to_string(), x["win_rate"].as_f64()?))).collect()
}

fn main_pos(rows: &[MetaRow], champ: i64) -> Option<String> {
    rows.iter().filter(|r| r.champ == champ).max_by_key(|r| r.play).map(|r| r.position.clone())
}

pub fn opponents(enemies: &[(i64, Option<&'static str>)], pos: &str, usual: impl Fn(i64) -> Option<String>) -> Vec<i64> {
    let given: Vec<i64> = enemies.iter().filter(|e| e.1 == Some(pos)).map(|e| e.0).collect();
    if !given.is_empty() {
        return given;
    }
    enemies.iter().filter(|e| e.1.is_none() && usual(e.0).as_deref() == Some(pos)).map(|e| e.0).collect()
}

pub async fn fetch(d: std::sync::Arc<DD>, pos: String, allies: Vec<(i64, String)>, enemies: Vec<(i64, Option<&'static str>)>, taken: HashSet<i64>, mine: Vec<Game>) -> Result<Vec<Input>, String> {
    let rows = meta(&d).await?;
    let mut lane: Vec<&MetaRow> = rows.iter().filter(|r| r.position == pos && r.champ != 0 && !taken.contains(&r.champ)).collect();
    lane.sort_by(|a, b| a.tier.cmp(&b.tier).then(b.win_rate.total_cmp(&a.win_rate)));
    let mut cands: Vec<i64> = lane.iter().take(6).map(|r| r.champ).collect();
    let mut played: HashMap<i64, (usize, usize)> = HashMap::new();
    for g in mine.iter().filter(|g| !crate::history::is_remake(g)) {
        let e = played.entry(g.me().champion_id).or_default();
        e.0 += 1;
        e.1 += win(g.me()) as usize;
    }
    let mut mains: Vec<(&i64, &(usize, usize))> = played.iter().filter(|(c, n)| n.0 >= 2 && !taken.contains(c) && lane.iter().any(|r| r.champ == **c)).collect();
    mains.sort_by_key(|(_, n)| std::cmp::Reverse(n.0));
    for (c, _) in mains.into_iter().take(2) {
        if !cands.contains(c) {
            cands.push(*c);
        }
    }
    let opp = opponents(&enemies, &pos, |e| main_pos(&rows, e));
    let mut set = tokio::task::JoinSet::new();
    for c in &cands {
        let (k, p, c) = (key(&d, *c), pos.clone(), *c);
        set.spawn(async move { (0, c, counters(k, p).await) });
    }
    for e in &opp {
        let (k, p, e) = (key(&d, *e), pos.clone(), *e);
        set.spawn(async move { (1, e, counters(k, p).await) });
    }
    for (a, ap) in &allies {
        let (k, ap, p, a) = (key(&d, *a), ap.clone(), pos.clone(), *a);
        set.spawn(async move { (2, a, synergies(k, ap, p).await) });
    }
    let mut mine_vs: HashMap<i64, Vec<(i64, f64)>> = HashMap::new();
    let mut their_vs: HashMap<i64, Vec<(i64, f64)>> = HashMap::new();
    let mut syn: HashMap<i64, Vec<(i64, f64)>> = HashMap::new();
    while let Some(Ok((kind, id, list))) = set.join_next().await {
        let list: Vec<(i64, f64)> = list.into_iter().map(|(n, w)| (champ_id(&d, &n), w)).filter(|x| x.0 != 0).collect();
        match kind {
            0 => mine_vs.insert(id, list),
            1 => their_vs.insert(id, list),
            _ => syn.insert(id, list),
        };
    }
    Ok(cands
        .iter()
        .map(|c| {
            let r = rows.iter().find(|r| r.champ == *c && r.position == pos);
            let mut vs: Vec<(i64, f64, bool)> = mine_vs.get(c).into_iter().flatten().filter(|(e, _)| enemies.iter().any(|x| x.0 == *e)).map(|(e, w)| (*e, *w, opp.contains(e))).collect();
            for (e, list) in &their_vs {
                if let Some((_, w)) = list.iter().find(|(x, _)| x == c) {
                    if !vs.iter().any(|v| v.0 == *e) {
                        vs.push((*e, 1.0 - w, true));
                    }
                }
            }
            let syn: Vec<(i64, f64)> = allies.iter().filter_map(|(a, _)| syn.get(a)?.iter().find(|(x, _)| x == c).map(|(_, w)| (*a, *w))).collect();
            let (games, wins) = played.get(c).copied().unwrap_or_default();
            Input { champ: *c, tier: r.map(|r| r.tier).unwrap_or(5), meta_wr: r.map(|r| r.win_rate).unwrap_or(0.5), vs, syn, scale: scale_prior(d.champs.get(c)), games, wins }
        })
        .collect())
}

pub fn bans(s: &Value) -> Vec<i64> {
    let done = s["actions"].as_array().into_iter().flatten().filter_map(Value::as_array).flatten().filter(|x| x["type"] == "ban" && x["completed"] == true).map(|x| &x["championId"]);
    let listed = ["myTeamBans", "theirTeamBans"].into_iter().filter_map(|k| s["bans"][k].as_array()).flatten();
    let mut out: Vec<i64> = done.chain(listed).filter_map(Value::as_i64).filter(|c| *c > 0).collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn known(x: &Input) -> [bool; 5] {
    [!x.vs.is_empty(), x.vs.iter().any(|v| v.2), true, true, !x.syn.is_empty()]
}

fn name(d: &DD, c: i64) -> String {
    d.champs.get(&c).map(|x| x.name.clone()).unwrap_or_default()
}

pub fn reasons(x: &Input, d: &DD, pos: &str) -> Vec<String> {
    let a = axes(x);
    let mut out: Vec<(f64, String)> = vec![];
    if let Some(v) = x.vs.iter().filter(|v| v.2).max_by(|p, q| (p.1 - 0.5).abs().total_cmp(&(q.1 - 0.5).abs())) {
        let txt = if v.1 >= 0.5 { tf!("Bon duel contre {} : {} de victoires", "Good matchup against {}: {} win rate", name(d, v.0), pct0(v.1)) } else { tf!("Duel difficile contre {} : {} de victoires", "Hard matchup against {}: {} win rate", name(d, v.0), pct0(v.1)) };
        out.push(((a[1] - 50.0).abs() + 1.0, txt));
    }
    let strong: Vec<String> = x.vs.iter().filter(|v| !v.2 && v.1 >= 0.52).map(|v| name(d, v.0)).collect();
    if !strong.is_empty() {
        out.push((a[0] - 50.0, tf!("Prend l'avantage sur {}", "Gets the edge on {}", strong.join(tr!(" et ", " and ")))));
    }
    if let Some(s) = x.syn.iter().max_by(|p, q| p.1.total_cmp(&q.1)) {
        if s.1 >= 0.515 {
            out.push((a[4] - 50.0, tf!("Va bien avec {} : {} ensemble", "Works well with {}: {} together", name(d, s.0), pct0(s.1))));
        } else if s.1 < 0.48 {
            out.push((50.0 - a[4], tf!("Peu de synergie avec {}", "Little synergy with {}", name(d, s.0))));
        }
    }
    out.push(((a[3] - 50.0).abs(), tf!("Tier {} en {}, {} de victoires ce patch", "Tier {} {}, {} win rate this patch", x.tier.clamp(1, 5), pos_label(pos), pct0(x.meta_wr))));
    if a[2] >= 65.0 {
        out.push((a[2] - 50.0, tr!("Monte en puissance en fin de partie", "Scales into late game").into()));
    } else if a[2] <= 40.0 {
        out.push((50.0 - a[2], tr!("Plus fort tôt : joue agressif avant 25 minutes", "Stronger early: play aggressive before 25 minutes").into()));
    }
    if x.games >= 2 {
        out.push((20.0, tf!("Tu l'as joué {} fois récemment : {} de victoires", "You played it {} times recently: {} win rate", x.games, pct0(x.wins as f64 / x.games as f64))));
    }
    out.sort_by(|p, q| q.0.total_cmp(&p.0));
    out.into_iter().take(4).map(|x| x.1).collect()
}

pub fn ranked(list: &[Input]) -> Vec<Input> {
    let mut v = list.to_vec();
    v.sort_by(|a, b| score(b).total_cmp(&score(a)));
    v
}

pub fn maybe_fetch(a: &mut App) {
    if a.live.aram || a.phase.as_deref() != Some("ChampSelect") {
        return;
    }
    let Some(d) = a.d.clone() else { return };
    let t = &a.live.teams;
    let Some(me_) = t[0].iter().find(|s| s.me) else { return };
    let pos = opgg_pos(position_key(&me_.position)).unwrap_or("mid").to_string();
    let mine: Vec<Game> = a.live.info.get(&me_.puuid).map(|i| i.games.clone()).unwrap_or_default();
    let allies: Vec<(i64, String)> = t[0].iter().filter(|s| !s.me && s.champion != 0).filter_map(|s| Some((s.champion, opgg_pos(position_key(&s.position))?.to_string()))).collect();
    let enemies: Vec<(i64, Option<&'static str>)> = t[1].iter().filter(|s| s.champion != 0).map(|s| (s.champion, opgg_pos(position_key(&s.position)))).collect();
    let taken: HashSet<i64> = t.iter().flatten().filter(|s| !s.me).map(|s| s.champion).chain(a.live.bans.iter().copied()).collect();
    let sig = format!("{pos}|{allies:?}|{enemies:?}|{:?}|{}", a.live.bans, mine.len());
    if a.draft.sig == sig {
        return;
    }
    a.draft.sig = sig.clone();
    if a.draft.pos != pos {
        a.draft.picks = None;
        a.draft.sel = 0;
    }
    a.draft.pos = pos.clone();
    spawn(async move {
        let r = fetch(d, pos, allies, enemies, taken, mine).await;
        on_ui(move |a| {
            if a.draft.sig != sig {
                return;
            }
            if r.is_err() {
                a.draft.sig.clear();
            }
            a.draft.picks = Some(r);
            crate::page_builds::render_live(a);
        });
    });
}

fn chip(text: &str, tone: i32) -> Chip {
    Chip { text: ss(text), tone, pill: true }
}

fn fmt(v: f64) -> String {
    format!("{}", v.round() as i64)
}

pub fn picks_view(a: &App, d: &DD) -> (String, Vec<LivePick>, PickSheet) {
    let list = match &a.draft.picks {
        None => return (tr!("Calcul des picks conseillés…", "Computing recommended picks…").into(), vec![], PickSheet::default()),
        Some(Err(e)) => return (tf!("Picks indisponibles : {e}", "Picks unavailable: {e}"), vec![], PickSheet::default()),
        Some(Ok(l)) if l.is_empty() => return (tr!("Aucun pick à conseiller pour ce rôle.", "No pick to recommend for this role.").into(), vec![], PickSheet::default()),
        Some(Ok(l)) => ranked(l),
    };
    let sel = list.iter().position(|x| x.champ == a.draft.sel).unwrap_or(0);
    let picks = list
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let ax = axes(x);
            let tags = [0usize, 4, 1, 2].iter().filter(|k| ax[**k] >= 60.0).map(|k| chip(&AXES[*k], 1)).collect();
            LivePick { key: ss(format!("lpick:{}", x.champ)), icon: ss(img_champ(d, x.champ)), name: ss(name(d, x.champ)), win: ss(pct0(est_win(x))), tags: ms(tags), on: i == sel }
        })
        .collect();
    let x = &list[sel];
    let other = &list[if sel == 0 { 1.min(list.len() - 1) } else { 0 }];
    let (ax, ox) = (axes(x), axes(other));
    let (kx, ko) = (known(x), known(other));
    let shown = |v: f64, k: bool| if k { fmt(v) } else { "–".to_string() };
    let has_other = other.champ != x.champ;
    let sheet = PickSheet {
        name: ss(name(d, x.champ)),
        icon: ss(img_champ(d, x.champ)),
        win: ss(pct0(est_win(x))),
        sub: ss(format!("{} · score {}", pos_label(&a.draft.pos), fmt(score(x)))),
        grid: ss(radar_grid()),
        shape: ss(radar_path(&ax)),
        other_shape: ss(if has_other { radar_path(&ox) } else { String::new() }),
        other_name: ss(if has_other { format!("{} ({})", name(d, other.champ), if sel == 0 { tr!("2e choix", "2nd choice") } else { tr!("1er choix", "1st choice") }) } else { String::new() }),
        other_icon: ss(if has_other { img_champ(d, other.champ) } else { String::new() }),
        axes: ms((0..5)
            .map(|i| {
                let (px, py) = radar_point(i, 130.0);
                RadarAxis { label: ss(AXES[i]), value: ss(shown(ax[i], kx[i])), x: px as f32, y: py as f32 }
            })
            .collect()),
        compare: ms(if has_other {
            (0..5).map(|i| PickAxis { label: ss(AXES[i]), mine: ss(shown(ax[i], kx[i])), other: ss(shown(ox[i], ko[i])), tone: if !kx[i] || !ko[i] || (ax[i] - ox[i]).abs() < 3.0 { 0 } else { crate::good(ax[i] > ox[i]) } }).collect()
        } else {
            vec![]
        }),
        reasons: ms(reasons(x, d, &a.draft.pos).iter().map(ss).collect()),
    };
    (String::new(), picks, sheet)
}

pub fn role_of(p: &Participant) -> &'static str {
    let t = &p.timeline;
    match (t["lane"].as_str().unwrap_or_default(), t["role"].as_str().unwrap_or_default()) {
        ("TOP", _) => "top",
        ("JUNGLE", _) => "jungle",
        ("MIDDLE" | "MID", _) => "middle",
        ("BOTTOM" | "BOT", r) if r.contains("SUPPORT") => "utility",
        ("BOTTOM" | "BOT", _) => "bottom",
        _ => "",
    }
}

pub fn marks(info: Option<&PlayerInfo>, s: &Slot) -> Vec<(String, i32)> {
    let mut out = vec![];
    let Some(i) = info else {
        if s.puuid.is_empty() {
            out.push((tr!("Profil masqué", "Hidden profile").to_string(), 4));
        }
        return out;
    };
    let g = &i.games;
    if g.is_empty() {
        out.push((tr!("Aucune partie visible", "No visible games").into(), 4));
        return out;
    }
    let on = g.iter().filter(|x| x.me().champion_id == s.champion).count();
    if s.champion != 0 && on >= 5 && on * 10 >= g.len() * 6 {
        out.push(("One-trick".into(), 1));
    }
    if s.champion != 0 && on == 0 {
        match &i.mastered {
            Some(m) if !m.contains_key(&s.champion) => out.push((tr!("Première fois sur ce champion", "First time on this champion").into(), 2)),
            _ if g.len() >= 5 => out.push((tr!("Pas joué récemment", "Not played recently").into(), 4)),
            _ => {}
        }
    }
    let mut roles: HashMap<&str, usize> = HashMap::new();
    for x in g {
        *roles.entry(role_of(x.me())).or_default() += 1;
    }
    roles.remove("");
    if let Some((r, n)) = roles.into_iter().max_by_key(|x| x.1) {
        if !s.position.is_empty() && r != s.position && n * 2 >= g.len() {
            out.push(("Autofill".into(), 3));
        }
    }
    out
}

pub fn scout_cols() -> Vec<crate::Col> {
    vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Rang", "Rank"), 150.0), col(tr!("Forme récente", "Recent form"), 150.0), col(tr!("Champions favoris", "Favorite champions"), 130.0), col(tr!("Sur ce champion", "On this champion"), 150.0), col(tr!("Repère", "Tag"), 220.0)]
}

pub fn scout_row(s: &Slot, info: Option<&PlayerInfo>, d: &DD, mine_team: bool, display: &str) -> TRow {
    let g: &[Game] = info.map(|i| i.games.as_slice()).unwrap_or(&[]);
    let c = d.champs.get(&s.champion);
    let mut who = iconed(display, img_champ(d, s.champion));
    who.sub = ss(format!("{}{}", c.map(|x| x.name.as_str()).unwrap_or(tr!("Pas encore choisi", "Not picked yet")), if mine_team { tr!(" · ton équipe", " · your team") } else { tr!(" · adverse", " · enemy") }));
    who.mark = if mine_team { slint::Color::from_rgb_u8(0x3d, 0xd6, 0xc0) } else { slint::Color::from_rgb_u8(0xff, 0x6b, 0x7d) };
    let q = info.and_then(|i| i.q.as_ref()).filter(|q| has_rank(Some(q)));
    let mut rank = toned(if info.is_none() { String::new() } else { q.map(|q| rank_label(Some(q))).unwrap_or_else(|| tr!("Non classé", "Unranked").into()) }, 0);
    if let Some(q) = q {
        rank.use_color = true;
        rank.color = tier_color(&q.tier);
        if q.wins + q.losses > 0 {
            rank.sub = ss(tf!("{}V {}D · {}", "{}W {}L · {}", q.wins, q.losses, pct0(q.wins as f64 / (q.wins + q.losses) as f64)));
        }
    }
    let last: Vec<&Game> = g.iter().take(10).collect();
    let w = last.iter().filter(|x| win(x.me())).count();
    let mut form = toned(if last.is_empty() { String::new() } else { tf!("{}V {}D", "{}W {}L", w, last.len() - w) }, if last.is_empty() { 0 } else { crate::good(w * 2 >= last.len()) });
    form.sub = ss(last.iter().take(5).map(|x| if win(x.me()) { tr!("V", "W") } else { tr!("D", "L") }).collect::<Vec<_>>().join(" "));
    let mut count: HashMap<i64, usize> = HashMap::new();
    for x in g {
        *count.entry(x.me().champion_id).or_default() += 1;
    }
    let mut fav: Vec<(i64, usize)> = count.into_iter().collect();
    fav.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let favs = Cell { kind: 2, icons: ms(fav.iter().take(3).map(|(c, _)| ss(img_champ(d, *c))).collect()), ..Default::default() };
    let on: Vec<&Game> = g.iter().filter(|x| x.me().champion_id == s.champion && s.champion != 0).collect();
    let ow = on.iter().filter(|x| win(x.me())).count();
    let mut champ = toned(
        if info.is_none() || s.champion == 0 {
            String::new()
        } else if on.is_empty() {
            tr!("Aucune partie", "No games").into()
        } else {
            tf!("{} partie{}", "{} game{}", on.len(), crate::lang::s(on.len() as usize))
        },
        0,
    );
    if !on.is_empty() {
        champ.sub = ss(format!("{} · {} KDA", pct0(ow as f64 / on.len() as f64), crate::text::d1(on.iter().map(|x| kda(&x.me().stats)).sum::<f64>() / on.len() as f64)));
    }
    let m = marks(info, s);
    let mut mark = toned(m.first().map(|x| x.0.clone()).unwrap_or_default(), m.first().map(|x| x.1).unwrap_or(0));
    mark.sub = ss(m.iter().skip(1).map(|x| x.0.clone()).collect::<Vec<_>>().join(" · "));
    row(vec![who, rank, form, favs, champ, mark], if s.puuid.is_empty() { String::new() } else { format!("profil/{}", s.puuid) })
}

pub fn tabs(a: &App, cs: bool) -> Vec<crate::Opt> {
    let t = if a.draft.tab.is_empty() { "draft" } else { a.draft.tab.as_str() };
    vec![opt("ltab:draft", if cs { "Draft" } else { tr!("Équipes", "Teams") }, t == "draft"), opt("ltab:scout", "Scouting", t == "scout")]
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("ltab:") {
        a.draft.tab = k.into();
    } else if let Some(k) = key.strip_prefix("lpick:") {
        a.draft.sel = k.parse().unwrap_or(0);
    } else {
        return false;
    }
    crate::page_builds::render_live(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scouting_marks() {
        let g = |c: i64| -> Game { serde_json::from_value(json!({"participants": [{"championId": c, "stats": {"win": true}, "timeline": {"lane": "MIDDLE", "role": "SOLO"}}]})).unwrap() };
        let info = PlayerInfo { games: (0..10).map(|k| g(if k < 7 { 103 } else { 1 })).collect(), mastered: Some(HashMap::from([(103, 1), (1, 1), (22, 1)])), ..Default::default() };
        let on = |c: i64, pos: &str| marks(Some(&info), &Slot { puuid: "x".into(), champion: c, position: pos.into(), ..Default::default() }).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(on(103, "middle"), ["One-trick"]);
        assert_eq!(on(22, "bottom"), ["Pas joué récemment", "Autofill"]);
        assert_eq!(on(64, ""), ["Première fois sur ce champion"]);
        assert_eq!(on(1, "middle"), Vec::<String>::new());
        assert_eq!(marks(None, &Slot::default())[0].0, "Profil masqué");
    }

    #[test]
    fn bottom_lane_roles() {
        let role = |r: &str| role_of(&Participant { timeline: json!({"lane": "BOTTOM", "role": r}), ..Default::default() });
        assert_eq!(["SUPPORT", "DUO_SUPPORT", "CARRY", "DUO_CARRY"].map(role), ["utility", "utility", "bottom", "bottom"]);
    }

    #[test]
    fn lane_opponent_follows_the_given_role() {
        let usual = |c: i64| match c {
            1 | 2 => Some("mid".to_string()),
            3 => Some("top".to_string()),
            _ => None,
        };
        assert_eq!(opponents(&[(1, None), (3, None), (9, None)], "mid", usual), [1]);
        assert_eq!(opponents(&[(1, Some("top")), (3, Some("mid"))], "mid", usual), [3]);
        assert_eq!(opponents(&[(1, None), (3, Some("mid"))], "mid", usual), [3]);
        assert_eq!(opponents(&[(1, Some("support")), (2, None)], "mid", usual), [2]);
        assert_eq!(opponents(&[(1, Some("support"))], "mid", usual), Vec::<i64>::new());
        assert_eq!(opponents(&[], "mid", usual), Vec::<i64>::new());
        assert_eq!(opgg_pos(position_key("")), None);
    }

    #[test]
    fn banned() {
        let s = json!({"bans": {"myTeamBans": [5, 0], "theirTeamBans": [7]}, "actions": [[{"type": "ban", "completed": true, "championId": 9}, {"type": "ban", "completed": false, "championId": 10}, {"type": "pick", "completed": true, "championId": 11}]]});
        assert_eq!(bans(&s), [5, 7, 9]);
    }

    #[test]
    fn radar() {
        assert_eq!(wr_score(0.5), 50.0);
        assert!((wr_score(0.6) - 100.0).abs() < 1e-9);
        assert_eq!(wr_score(0.3), 0.0);
        let x = Input { champ: 1, tier: 1, meta_wr: 0.52, vs: vec![(2, 0.56, true), (3, 0.44, false)], syn: vec![(4, 0.53)], scale: 70.0, ..Default::default() };
        let a = axes(&x);
        assert!((a[0] - 50.0).abs() < 1e-9);
        assert!((a[1] - 80.0).abs() < 1e-9);
        assert_eq!(a[2], 70.0);
        assert!((a[3] - 76.0).abs() < 1e-9);
        assert!((a[4] - 65.0).abs() < 1e-9);
        assert_eq!(axes(&Input { tier: 5, meta_wr: 0.5, scale: 50.0, ..Default::default() }), [50.0, 50.0, 50.0, 38.0, 50.0]);
        let (x0, y0) = radar_point(0, 100.0);
        assert!((x0 - 100.0).abs() < 1e-9 && (y0 - 20.0).abs() < 1e-9);
        assert_eq!(radar_point(3, 0.0), (100.0, 100.0));
        let p = radar_path(&[100.0; 5]);
        assert!(p.starts_with("M 100.0 20.0 L ") && p.ends_with(" Z"));
        assert_eq!(p.matches(" L ").count(), 4);
        let weak = Input { vs: vec![(2, 0.4, true)], ..x.clone() };
        assert!(score(&x) > score(&weak));
        assert_eq!(ranked(&[weak.clone(), x.clone()])[0].vs.len(), 2);
    }
}
