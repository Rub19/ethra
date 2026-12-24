use crate::lang::Tr;
use crate::bilan::{self, Fact};
use crate::history::{is_remake, kda, Game};
use crate::lol::*;
use crate::page_profile::{col, iconed, keep_games, lp_delta, played_with, row, spark, toned, txt, LpPt};
use crate::text::{ago, d1, d2, date_short, now_ms, pct0, signed};
use crate::{good, ms, on_ui, opt, spawn, ss, stat, AnBar, AnBlock, AnCard, AnData, AnDuel, AnGame, AnHabit, AnLast, AnLine, AnTable, App, Cell, Stat};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const TABS: [(&str, Tr); 5] = [("resume", Tr("Résumé", "Summary")), ("habitudes", Tr("À corriger", "To fix")), ("progression", Tr("Progression", "Progress")), ("champions", Tr("Champions", "Champions")), ("amis", Tr("Amis", "Friends"))];

pub fn icon(tab: &str) -> &'static str {
    match tab {
        "resume" => "M5 3H3.5v11h9V3H11M5.500 1.800h5v2.400h-5zM6 7.500h4M6 10.500h4",
        "habitudes" => "M8 13.500a5.500 5.500 0 1 0 0-11a5.500 5.500 0 1 0 0 11M8 1v3M8 12v3M1 8h3M12 8h3",
        "progression" | "Voie" | "Lane" => "M2 11.500l4-4 3 3 5-6M10.500 4.500H14V8",
        "champions" | "Champions" => "M8 2l6 3-6 3-6-3zM2 8l6 3 6-3M2 11l6 3 6-3",
        "amis" | "Équipe" | "Team" => "M6 7.500a2.500 2.500 0 1 0 0-5a2.500 2.500 0 1 0 0 5M1.500 13.500c0-5 9-5 9 0M11 3a2.300 2.300 0 0 1 0 4.500M12.500 9.500c1.500.6 2 2 2 4",
        "Rythme" | "Tempo" => "M8 13.500a5.500 5.500 0 1 0 0-11a5.500 5.500 0 1 0 0 11M8 5v3.200l2.200 1.500",
        "Mental" => "M1.500 8h3l2-4.500 3 9 2-4.500h3",
        "Survie" | "Survival" => "M8 1.800l5 2v4c0 3.300-2.200 5.400-5 6.400c-2.800-1-5-3.100-5-6.400v-4z",
        "Farm" => "M8 13.500a5.500 5.500 0 1 0 0-11a5.500 5.500 0 1 0 0 11M8 5l2.200 3-2.200 3-2.200-3z",
        "Vision" => "M1.500 8c3.500-5.300 9.500-5.300 13 0c-3.500 5.300-9.500 5.300-13 0M8 10a2 2 0 1 0 0-4a2 2 0 1 0 0 4",
        _ => crate::CHART,
    }
}

const DEEP: usize = 60;
const DAY: i64 = 86_400_000;

#[derive(Default)]
pub struct AnState {
    who: String,
    sum: Summoner,
    ranks: HashMap<String, Queue>,
    lp: Vec<LpPt>,
    facts: Vec<Fact>,
    done: usize,
    todo: usize,
    at: i64,
    run: u64,
    ranked: bool,
    role: String,
    foe: i64,
    versus: HashMap<(i64, i64), (i64, i64)>,
    asked: i64,
    open: Option<&'static str>,
}

impl AnState {
    pub fn known(&self, puuid: &str) -> &[Fact] {
        if self.who == puuid { &self.facts } else { &[] }
    }

    fn keeps(&self, f: &Fact) -> bool {
        (!self.ranked || matches!(f.queue, 420 | 440)) && (self.role.is_empty() || f.role == self.role)
    }

    fn forget_duels(&mut self) {
        self.asked = 0;
        self.versus.clear();
    }
}

fn role_name(r: &str) -> &'static str {
    match r {
        "top" => "Top",
        "jungle" => "Jungle",
        "middle" => "Mid",
        "bottom" => "ADC",
        "utility" => "Support",
        _ => tr!("Autre", "Other"),
    }
}

fn own(a: &App, puuid: &str) -> bool {
    a.self_.as_ref().is_some_and(|s| s.puuid == puuid)
}

fn build(puuid: &str, games: &[Game], deep: &HashMap<i64, (Arc<Game>, Vec<Value>)>) -> Vec<Fact> {
    let pts: Vec<LpPt> = crate::store::load(&format!("rw-lp-{puuid}")).unwrap_or_default();
    let mut out: Vec<Fact> = games
        .iter()
        .filter(|g| !is_remake(g) && g.map_id == 11)
        .map(|g| {
            let d = deep.get(&g.game_id);
            let mut f = bilan::fact(g, puuid, d.map(|x| x.0.clone()), d.map(|x| &x.1[..]).unwrap_or(&[]));
            f.lp = lp_delta(&pts, g, games);
            f
        })
        .collect();
    let fulls: Vec<Arc<Game>> = out.iter().filter_map(|f| f.full.clone()).collect();
    let friends: Vec<String> = played_with(fulls.iter().map(|g| &**g), puuid).into_iter().filter(|m| m.ally >= 3).map(|m| m.puuid).collect();
    for f in &mut out {
        f.friend = f.full.as_ref().is_some_and(|g| g.participants.iter().any(|p| p.team_id == f.me.team_id && g.who(p.participant_id).is_some_and(|w| friends.contains(&w.puuid))));
    }
    out
}

pub fn open(a: &mut App, tab: Option<String>, puuid: Option<String>) {
    let _ = tab;
    let wanted = puuid.clone().or_else(|| a.self_.as_ref().map(|s| s.puuid.clone()));
    if wanted.as_ref().is_some_and(|w| *w == a.an.who) && now_ms() - a.an.at < 300_000 && !a.an.facts.is_empty() {
        render(a);
        return;
    }
    let run = a.an.run + 1;
    a.an = AnState { run, ..Default::default() };
    a.data().set_an(AnData { loading: true, tabs: tabs(a), ..Default::default() });
    let known = a.self_.clone().filter(|_| puuid.is_none() && a.d.is_some());
    let mine = a.self_.as_ref().map(|s| s.puuid.clone());
    spawn(async move {
        if let Some(s) = known {
            let kept: Vec<Game> = crate::store::load(&format!("rw-games-{}", s.puuid)).unwrap_or_default();
            let facts = build(&s.puuid, &kept, &HashMap::new());
            on_ui(move |a| {
                if a.an.run != run {
                    return;
                }
                a.an.facts = facts;
                a.an.who = s.puuid.clone();
                a.an.sum = s;
                a.an.todo = 1;
                if !a.an.facts.is_empty() {
                    render(a);
                }
            });
        }
        let r: Result<_, String> = async {
            let s = match &puuid {
                Some(p) => summoner(p).await?,
                None => me().await?,
            };
            let (r, h, dd) = tokio::join!(ranked(&s.puuid), history(&s.puuid, 100), ddragon());
            let h = match h {
                Ok(h) => h,
                Err(_) => history(&s.puuid, 20).await?,
            };
            let dd = dd?;
            let games = if puuid.is_some() && mine.as_ref() != Some(&s.puuid) { h } else { keep_games(&s.puuid, h) };
            let facts = build(&s.puuid, &games, &HashMap::new());
            Ok((s, r.unwrap_or_default(), games, facts, dd))
        }
        .await;
        on_ui(move |a| {
            if a.an.run != run {
                return;
            }
            match r {
                Ok((s, ranks, games, facts, dd)) => {
                    a.d = Some(dd);
                    a.an.lp = crate::store::load(&format!("rw-lp-{}", s.puuid)).unwrap_or_default();
                    a.an.who = s.puuid.clone();
                    a.an.sum = s;
                    a.an.ranks = ranks;
                    a.an.at = now_ms();
                    a.an.facts = facts;
                    let ids: Vec<i64> = a.an.facts.iter().take(DEEP).map(|f| f.id).collect();
                    a.an.todo = ids.len();
                    render(a);
                    deepen(run, a.an.who.clone(), games, ids);
                }
                Err(e) if a.an.facts.is_empty() => {
                    let ask = puuid.is_none() && (e.contains("_CLOSED") || e.starts_with("404"));
                    a.data().set_an(AnData { ask, error: ss(if ask { crate::public::ask_text("lol") } else { crate::text::friendly_error(&e) }), ..Default::default() });
                }
                Err(_) => {
                    a.an.todo = 0;
                    render(a);
                }
            }
        });
    });
}

fn deepen(run: u64, puuid: String, games: Vec<Game>, ids: Vec<i64>) {
    spawn(async move {
        let gate = Arc::new(tokio::sync::Semaphore::new(6));
        let mut set = tokio::task::JoinSet::new();
        for id in ids {
            let gate = gate.clone();
            set.spawn(async move {
                let _p = gate.acquire().await.ok()?;
                let g = game_details(id).await.ok()?;
                let t = if crate::public::is_public(id) { vec![] } else { timeline(id).await.unwrap_or_default() };
                Some((id, (g, t)))
            });
        }
        let (mut deep, mut seen) = (HashMap::new(), 0);
        while let Some(r) = set.join_next().await {
            seen += 1;
            if let Ok(Some((id, x))) = r {
                deep.insert(id, x);
            }
            if seen % 10 == 0 {
                on_ui(move |a| {
                    if a.an.run == run {
                        a.an.done = seen;
                        if a.page() == "analyses" {
                            let mut d = a.data().get_an();
                            d.busy = ss(tf!("Lecture détaillée : {seen} parties sur {}", "Detailed reading: {seen} games out of {}", a.an.todo));
                            a.data().set_an(d);
                        }
                    }
                });
            }
        }
        let facts = build(&puuid, &games, &deep);
        on_ui(move |a| {
            if a.an.run != run {
                return;
            }
            a.an.facts = facts;
            a.an.todo = 0;
            a.an.asked = 0;
            render(a);
        });
    });
}

pub fn current(a: &App) -> String {
    let r = a.route();
    match r.split('/').nth(1).unwrap_or_default() {
        "habitudes" | "patterns" | "coach" => "habitudes",
        "progression" | "suivi" | "stats" => "progression",
        "champions" | "contres" => "champions",
        "amis" | "duo" | "bande" => "amis",
        _ => "resume",
    }
    .into()
}

fn suffix(a: &App) -> String {
    a.route().split('/').nth(2).map(|p| format!("/{p}")).unwrap_or_default()
}

fn tabs(a: &App) -> slint::ModelRc<crate::Opt> {
    let (cur, end) = (current(a), suffix(a));
    ms(TABS.iter().map(|(k, l)| opt(format!("go:analyses/{k}{end}"), l, *k == cur)).collect())
}

fn avg(v: impl Iterator<Item = f64>) -> Option<f64> {
    let l: Vec<f64> = v.collect();
    (!l.is_empty()).then(|| l.iter().sum::<f64>() / l.len() as f64)
}

fn wr(f: &[&Fact]) -> f64 {
    f.iter().filter(|x| x.win).count() as f64 / f.len().max(1) as f64
}

fn vd(f: &[&Fact]) -> String {
    let w = f.iter().filter(|x| x.win).count();
    tf!("{w} V - {} D", "{w}W - {}L", f.len() - w)
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", crate::lang::s(n as usize))
}

fn kda_all(f: &[&Fact]) -> f64 {
    f.iter().map(|x| x.stat("kills") + x.stat("assists")).sum::<f64>() / f.iter().map(|x| x.stat("deaths")).sum::<f64>().max(1.0)
}

fn bar(label: impl AsRef<str>, value: f64, text: impl AsRef<str>, sub: impl AsRef<str>, tone: i32) -> AnBar {
    AnBar { label: ss(label), value: value.clamp(0.0, 1.0) as f32, text: ss(text), sub: ss(sub), tone, ..Default::default() }
}

fn block(title: &str, note: impl AsRef<str>, bars: Vec<AnBar>) -> AnBlock {
    AnBlock { title: ss(title), note: ss(note), bars: ms(bars) }
}

fn card(tag: &str, title: impl AsRef<str>, text: impl AsRef<str>, proof: impl AsRef<str>, todo: impl AsRef<str>, tone: i32) -> AnCard {
    AnCard { tag: ss(tag), title: ss(title), text: ss(text), proof: ss(proof), todo: ss(todo), tone, ..Default::default() }
}

fn table(title: &str, note: impl AsRef<str>, cols: Vec<crate::Col>, rows: Vec<crate::TRow>) -> AnTable {
    AnTable { title: ss(title), note: ss(note), cols: ms(cols), rows: ms(rows) }
}

fn note_cell(n: Option<i64>) -> Cell {
    match n {
        Some(n) => toned(format!("{} {n}", bilan::letter(n)), bilan::letter_tone(n)),
        None => toned("–", 4),
    }
}

fn group_bar(label: &str, f: &[&Fact]) -> AnBar {
    if f.is_empty() {
        return bar(label, 0.0, "–", tr!("aucune partie", "no games"), 4);
    }
    let w = wr(f);
    bar(label, w, pct0(w), plural(f.len(), tr!("partie", "game")), if f.len() < 3 { 4 } else { good(w >= 0.5) })
}

struct Ctx<'a> {
    st: &'a AnState,
    d: &'a DD,
    f: Vec<Fact>,
}

impl Ctx<'_> {
    fn name(&self, c: i64) -> String {
        self.d.champs.get(&c).map(|x| x.name.clone()).unwrap_or_else(|| format!("Champion {c}"))
    }
    fn champ(&self, c: i64) -> Cell {
        iconed(self.name(c), img_champ(self.d, c))
    }
    fn route(&self, f: &Fact) -> String {
        format!("match/{}/{}", f.id, self.st.who)
    }
}

pub fn render(a: &mut App) {
    if a.page() != "analyses" {
        return;
    }
    let Some(d) = a.d.clone() else { return };
    let tab = current(a);
    let st = &a.an;
    let list: Vec<Fact> = st.facts.iter().filter(|f| st.keeps(f)).cloned().collect();
    let mut filters = vec![opt("an-ranked", tr!("Classées seulement", "Ranked only"), st.ranked)];
    for r in ["top", "jungle", "middle", "bottom", "utility"] {
        if st.facts.iter().any(|f| f.role == r) {
            filters.push(opt(format!("an-role:{r}"), role_name(r), st.role == r));
        }
    }
    let cx = Ctx { st, d: &d, f: list };
    let mut out = AnData {
        tabs: tabs(a),
        filters: ms(filters),
        name: ss(&st.sum.game_name),
        tag: ss(format!("#{}", st.sum.tag_line)),
        busy: ss(if st.todo > 0 { tr!("Lecture détaillée de tes parties…", "Reading your games in detail…") } else { "" }),
        tab: ss(&tab),
        ..Default::default()
    };
    if cx.f.is_empty() {
        out.title = ss(tr!("Aucune partie à analyser", "No games to analyze"));
        out.text = ss(tr!("Il faut au moins une partie sur la Faille de l'invocateur. Change les filtres ou joue une partie.", "You need at least one game on Summoner's Rift. Change the filters or play a game."));
    } else {
        match tab.as_str() {
            "habitudes" => habitudes(&cx, &mut out),
            "progression" => progression(&cx, own(a, &st.who), &mut out),
            "champions" => champions(&cx, &mut out),
            "amis" => {
                crate::bande::bande(&cx.f, &st.who, &d, st.todo > 0, &mut out);
                if slint::Model::row_count(&out.tables) == 0 {
                    duo(&cx, &mut out);
                }
            }
            _ => resume(&cx, &mut out),
        }
    }
    a.data().set_an(out);
    crate::tabs::render(a);
    if tab == "champions" {
        ask_foe(a);
    }
}

fn base_tiles(f: &[&Fact]) -> Vec<Stat> {
    let mut v = vec![
        stat(pct0(wr(f)), tf!("de victoires ({})", "win rate ({})", vd(f)), good(wr(f) >= 0.5)),
        stat(d2(kda_all(f)), "KDA", if kda_all(f) >= 3.0 { 1 } else { 0 }),
        stat(d1(avg(f.iter().map(|x| x.cs_min())).unwrap_or(0.0)), tr!("CS par minute", "CS per minute"), 0),
    ];
    if let Some(x) = avg(f.iter().filter_map(|x| x.vision_min())) {
        v.push(stat(d2(x), tr!("vision par minute", "vision per minute"), if x >= 1.0 { 1 } else { 0 }));
    }
    if let Some(x) = avg(f.iter().filter_map(|x| x.note.map(|n| n as f64))) {
        let n = x.round() as i64;
        v.push(stat(format!("{} {n}", bilan::letter(n)), tr!("note moyenne sur 100", "average grade out of 100"), bilan::letter_tone(n)));
    }
    v
}

fn hex(i: usize, r: f64) -> (f64, f64) {
    let a = std::f64::consts::TAU * i as f64 / 6.0 - std::f64::consts::FRAC_PI_2;
    (100.0 + r * a.cos(), 100.0 + r * a.sin())
}

fn hex_path(v: [f64; 6]) -> String {
    let p: Vec<String> = v.iter().enumerate().map(|(i, v)| hex(i, *v)).map(|(x, y)| format!("{x:.1} {y:.1}")).collect();
    format!("M {} Z", p.join(" L "))
}

fn reach(v: f64) -> f64 {
    ((v - 20.0) / 60.0).clamp(0.05, 1.0) * 80.0
}

fn habit(c: &Ctx, p: &bilan::Pattern) -> AnHabit {
    let rate = |x: (usize, usize)| x.0 as f64 / x.1.max(1) as f64;
    let open = c.st.open == Some(p.key);
    let gain = p.cost().round() as i64;
    AnHabit {
        icon: ss(icon(p.family)),
        title: ss(p.title),
        advice: ss(if p.gap() < 0.0 || matches!(p.key, "avance" | "sang") { p.advice } else { tr!("Continue comme ça.", "Keep it up.") }),
        seen: rate(p.with) as f32,
        seen_text: ss(pct0(rate(p.with))),
        rest: rate(p.without) as f32,
        rest_text: ss(pct0(rate(p.without))),
        gain: ss(if gain == 0 { "< 1".into() } else { signed(gain) }),
        trust: ss(tf!("Vu dans {}. {}.", "Seen in {}. {}.", plural(p.with.1, tr!("partie", "game")), p.trust())),
        tone: good(p.gap() > 0.0),
        key: ss(format!("an-open:{}", p.key)),
        open,
        games: ms(if open { c.f.iter().filter(|f| p.ids.contains(&f.id)).take(20).map(|f| AnGame { icon: ss(img_champ(c.d, f.champ)), win: f.win, route: ss(c.route(f)) }).collect() } else { vec![] }),
    }
}

fn resume(c: &Ctx, out: &mut AnData) {
    let last: Vec<&Fact> = c.f.iter().take(20).collect();
    out.strip = ms(last.iter().rev().map(|x| x.win).collect());
    let mut tiles = base_tiles(&last);
    tiles.truncate(3);
    tiles[0].label = ss(tr!("de victoires", "win rate"));
    if let Some(q) = c.st.ranks.get("RANKED_SOLO_5x5").filter(|q| has_rank(Some(q))) {
        tiles.insert(0, stat(rank_label(Some(q)), "Solo/Duo", 3));
    }
    out.tiles = ms(tiles);
    let note = avg(last.iter().filter_map(|x| x.note.map(|n| n as f64))).map(|n| n.round() as i64);
    out.note = ss(note.map(|n| n.to_string()).unwrap_or_else(|| "–".into()));
    out.letter = ss(note.map(bilan::letter).unwrap_or_default());
    out.note_tone = note.map(bilan::letter_tone).unwrap_or(4);
    out.arc = ss(note.map(crate::page_profile::score_arc).unwrap_or_default());
    let d = bilan::dna(&c.f);
    if d.iter().flatten().count() >= 3 {
        let p = bilan::profile(&d).0;
        out.style = ss(p.name);
        out.style_text = ss(p.line);
        out.grid = ss((0..6).map(|i| hex(i, 80.0)).map(|(x, y)| format!("M 100 100 L {x:.1} {y:.1} ")).collect::<String>() + &hex_path([80.0; 6]));
        out.usual = ss(hex_path([reach(50.0); 6]));
        out.shape = ss(hex_path(d.map(|v| reach(v.unwrap_or(50.0)))));
        out.axes = ms((0..6)
            .map(|i| {
                let (x, y) = hex(i, 103.0);
                crate::RadarAxis { label: ss(bilan::FAMILIES[i]), value: ss(d[i].map(|v| v.round().to_string()).unwrap_or_else(|| "–".into())), x: x as f32, y: y as f32 }
            })
            .collect());
    } else {
        out.style = ss(tr!("Ton style de jeu", "Your playstyle"));
        out.style_text = ss(if c.st.todo > 0 { tr!("Kairo lit tes parties…", "Kairo is reading your games…") } else { tr!("Il apparaît après 5 parties lues en détail.", "It shows up after 5 games read in detail.") });
    }
    out.fixes = ms(bilan::patterns(&c.f).iter().filter(|p| p.gap() < 0.0).take(3).map(|p| habit(c, p)).collect());
    let x = &c.f[0];
    let before: Vec<&Fact> = c.f.iter().skip(1).filter(|o| o.role == x.role).take(20).collect();
    let duel = |label: &str, f: &dyn Fn(&Fact) -> Option<f64>, low: bool, fmt: fn(f64) -> String| {
        let me = f(x)?;
        let usual = avg(before.iter().filter_map(|b| f(b)));
        let tone = usual.filter(|m| *m > 0.0 && (me / m - 1.0).abs() >= 0.12).map(|m| good((me > m) != low)).unwrap_or(0);
        Some(AnDuel { label: ss(label), mine: ss(fmt(me)), usual: ss(usual.map(|m| tf!("{} d'habitude", "usually {}", fmt(m))).unwrap_or_default()), tone })
    };
    let duels = [
        duel(tr!("Morts", "Deaths"), &|b| Some(b.stat("deaths")), true, d1),
        duel(tr!("CS par minute", "CS per minute"), &|b| Some(b.cs_min()), false, d1),
        duel(tr!("Vision par minute", "Vision per minute"), &|b| b.vision_min(), false, d2),
        duel(tr!("Participation", "Kill participation"), &|b| b.kp, false, pct0),
        duel(tr!("Dégâts par minute", "Damage per minute"), &|b| Some(b.stat("totalDamageDealtToChampions") / b.min()), false, |v| crate::text::fr(v.round() as i64)),
    ];
    out.last = AnLast {
        icon: ss(img_champ(c.d, x.champ)),
        title: ss(tf!("{} avec {}", "{} with {}", if x.win { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }, c.name(x.champ))),
        sub: ss(format!("{}/{}/{}, {}", x.stat("kills"), x.stat("deaths"), x.stat("assists"), ago(x.at))),
        note: ss(x.note.map(|n| format!("{} {n}", bilan::letter(n))).unwrap_or_default()),
        tone: good(x.win),
        route: ss(c.route(x)),
        duels: ms(duels.into_iter().flatten().collect()),
    };
}

fn habitudes(c: &Ctx, out: &mut AnData) {
    let list = bilan::patterns(&c.f);
    out.fixes = ms(list.iter().filter(|p| p.gap() < 0.0).map(|p| habit(c, p)).collect());
    out.wins = ms(list.iter().rev().filter(|p| p.gap() > 0.0).map(|p| habit(c, p)).collect());
    if list.is_empty() {
        out.title = ss(tr!("Rien d'assez net pour l'instant", "Nothing clear enough yet"));
        out.text = ss(tr!("Continue à jouer : une habitude apparaît ici quand elle change vraiment tes résultats.", "Keep playing: a habit shows up here once it really changes your results."));
    }
    let zones: [(&str, f64, f64); 7] = [(tr!("0 à 6", "0 to 6"), 0.0, 6.0), (tr!("6 à 10", "6 to 10"), 6.0, 10.0), (tr!("10 à 14", "10 to 14"), 10.0, 14.0), (tr!("14 à 18", "14 to 18"), 14.0, 18.0), (tr!("18 à 22", "18 to 22"), 18.0, 22.0), (tr!("22 à 26", "22 to 26"), 22.0, 26.0), (tr!("26 et plus", "26 and up"), 26.0, 1e9)];
    let cost: Vec<AnBar> = zones
        .iter()
        .filter_map(|(l, a, b)| {
            let (w, wo): (Vec<&Fact>, Vec<&Fact>) = c.f.iter().filter(|x| x.deaths.is_some() && x.min() > *a).partition(|x| x.deaths.as_ref().is_some_and(|d| d.iter().any(|t| t >= a && t < b)));
            (w.len() >= bilan::MIN_GROUP && wo.len() >= bilan::MIN_GROUP).then(|| bar(l, wr(&w), pct0(wr(&w)), plural(w.len(), tr!("partie", "game")), good(wr(&w) >= wr(&wo))))
        })
        .collect();
    let part = |a: u32, b: u32| -> Vec<&Fact> { c.f.iter().filter(|x| (a..b).contains(&bilan::hour(x.at))).collect() };
    let long = |a: f64, b: f64| -> Vec<&Fact> { c.f.iter().filter(|x| x.min() >= a && x.min() < b).collect() };
    let after = |k: usize| -> Vec<&Fact> { c.f.iter().enumerate().filter(|(i, _)| i + 1 < c.f.len() && c.f[i + 1..].iter().take_while(|x| !x.win).count().min(3) == k).map(|x| x.1).collect() };
    let mut blocks = vec![
        block(tr!("Selon l'heure", "By time of day"), "", vec![group_bar(tr!("Matin", "Morning"), &part(5, 12)), group_bar(tr!("Après-midi", "Afternoon"), &part(12, 18)), group_bar(tr!("Soirée", "Evening"), &part(18, 23)), group_bar(tr!("Nuit", "Night"), &[part(23, 24), part(0, 5)].concat())]),
        block(tr!("Selon la durée", "By game length"), "", vec![group_bar(tr!("Moins de 24 min", "Under 24 min"), &long(0.0, 24.0)), group_bar(tr!("24 à 29", "24 to 29"), &long(24.0, 29.0)), group_bar(tr!("29 à 34", "29 to 34"), &long(29.0, 34.0)), group_bar(tr!("34 et plus", "34 and up"), &long(34.0, 1e9))]),
        block(tr!("Après des défaites", "After losses"), "", vec![group_bar(tr!("Aucune", "None"), &after(0)), group_bar(tr!("1 défaite", "1 loss"), &after(1)), group_bar(tr!("2 défaites", "2 losses"), &after(2)), group_bar(tr!("3 et plus", "3 or more"), &after(3))]),
    ];
    if cost.len() > 1 {
        blocks.push(block(tr!("Quand tu meurs", "When you die"), tr!("Minute de ta mort", "Minute of death"), cost));
    }
    out.blocks = ms(blocks);
    crate::bande::coach(&c.f, c.d, out);
}

fn change(now: f64, old: f64) -> f64 {
    if old.abs() < 1e-9 { 0.0 } else { (now - old) / old.abs() * 100.0 }
}

fn progression(c: &Ctx, own: bool, out: &mut AnData) {
    use crate::suivi::*;
    let all: Vec<&Fact> = c.f.iter().collect();
    let half = (all.len() / 2).clamp(1, 20);
    let (now, old): (Vec<&Fact>, Vec<&Fact>) = (all.iter().take(half).copied().collect(), all.iter().skip(half).take(half).copied().collect());
    out.text = ss(tf!("Tes {} face aux {} d'avant", "Your {} vs the {} before", if half > 1 { tf!("{half} dernières parties", "last {half} games") } else { tr!("dernière partie", "last game").into() }, old.len()));
    let line = |title: &str, f: &dyn Fn(&Fact) -> Option<f64>, fmt: fn(f64) -> String, low: bool| {
        let vals: Vec<f64> = all.iter().take(40).rev().filter_map(|x| f(x)).collect();
        let smooth: Vec<f64> = vals.windows(5.min(vals.len().max(1))).map(|w| w.iter().sum::<f64>() / w.len() as f64).collect();
        let (a, b) = (avg(now.iter().filter_map(|x| f(x)))?, avg(old.iter().filter_map(|x| f(x))));
        let gap = b.map(|b| change(a, b)).unwrap_or(0.0);
        Some(AnLine { title: ss(title), value: ss(fmt(a)), sub: ss(b.map(|b| tf!("{} avant", "{} before", fmt(b))).unwrap_or_default()), path: ss(spark(&smooth, 300.0, 60.0)), tone: if gap.abs() < 3.0 { 4 } else { good((gap > 0.0) != low) }, delta: ss(if gap.abs() < 3.0 { tr!("stable", "steady").into() } else { tf!("{} %", "{}%", signed(gap.round() as i64)) }) })
    };
    let mut lines: Vec<AnLine> = [
        line(tr!("Victoires", "Wins"), &|x| Some(x.win as i32 as f64), pct0, false),
        line("KDA", &|x| Some(kda(&x.me.stats)), d2, false),
        line(tr!("Morts", "Deaths"), &|x| Some(x.stat("deaths")), d1, true),
        line(tr!("CS par minute", "CS per minute"), &|x| Some(x.cs_min()), d1, false),
        line(tr!("Vision par minute", "Vision per minute"), &|x| x.vision_min(), d2, false),
        line(tr!("Note", "Grade"), &|x| x.note.map(|n| n as f64), |v| v.round().to_string(), false),
        line(tr!("Or à 10 min face à l'adversaire", "Gold at 10 min vs opponent"), &|x| x.at10.map(|l| l.gold), |v| signed(v.round() as i64), false),
        line(tr!("Or à 15 min face à l'adversaire", "Gold at 15 min vs opponent"), &|x| x.at15.map(|l| l.gold), |v| signed(v.round() as i64), false),
    ]
    .into_iter()
    .flatten()
    .collect();
    for l in lines.iter_mut().filter(|l| l.title.starts_with(tr!("Or à", "Gold at"))) {
        l.delta = ss("");
    }
    let lp = crate::saison::current(&c.st.lp);
    if lp.len() > 1 {
        let v: Vec<f64> = lp.iter().map(|p| p.v as f64).collect();
        let g = v[v.len() - 1] - v[0];
        lines.insert(0, AnLine { title: ss(tr!("LP en Solo/Duo", "Solo/Duo LP")), value: ss(format!("{} LP", signed(g as i64))), sub: ss(tf!("depuis le {}", "since {}", date_short(lp[0].t))), path: ss(spark(&v, 300.0, 60.0)), tone: good(g >= 0.0), delta: ss("") });
    }
    out.lines = ms(lines);
    let mut days: Vec<AnBar> = (0..14)
        .filter_map(|k| {
            let t = crate::text::midnight_ms() - k * DAY;
            let l: Vec<&Fact> = all.iter().filter(|x| x.at >= t && x.at < t + DAY).copied().collect();
            (!l.is_empty()).then(|| group_bar(&date_short(t), &l))
        })
        .collect();
    days.reverse();
    if days.len() > 1 {
        out.blocks = ms(vec![block(tr!("Tes derniers jours", "Your last few days"), "", days)]);
    }
    let mut tables = vec![season_table(&season(&c.f, &c.st.lp))];
    if own {
        let goal = goal_saved();
        let cards = goal_cards(goal.as_ref(), &c.st.facts);
        if let Some(g) = goal {
            out.cards = ms(cards);
            let done = goal_table(&g, &c.st.facts, &c.st.who, &|id| c.champ(id));
            if slint::Model::row_count(&done.rows) > 0 {
                tables.insert(0, done);
            }
        } else {
            out.asks_title = ss(tr!("Choisis un seul objectif", "Pick a single goal"));
            out.asks = ms(cards);
        }
    }
    out.tables = ms(tables);
    let month: Vec<&Fact> = all.iter().filter(|x| now_ms() - x.at < 30 * DAY).copied().collect();
    if !month.is_empty() {
        out.tiles = ms(vec![
            stat(month.len().to_string(), tr!("parties en 30 jours", "games in 30 days"), 0),
            stat(crate::history::minutes_text(month.iter().map(|x| x.secs).sum()), tr!("de jeu", "played"), 0),
            stat(pct0(wr(&month)), tf!("de victoires ({})", "win rate ({})", vd(&month)), good(wr(&month) >= 0.5)),
            stat(month.iter().filter(|x| bilan::hour(x.at) >= 23 || bilan::hour(x.at) < 5).count().to_string(), tr!("parties la nuit", "games at night"), 0),
        ]);
    }
    out.records = ms(records(c));
    const LEVELS: [Tr; 5] = [Tr("À débloquer", "Locked"), Tr("Bronze", "Bronze"), Tr("Argent", "Silver"), Tr("Or", "Gold"), Tr("Légendaire", "Legendary")];
    let mut goals = bilan::goals(&c.f);
    goals.sort_by_key(|g| std::cmp::Reverse(g.level()));
    let show = |v: f64| if v.fract() == 0.0 { format!("{v}") } else { d1(v) };
    out.more = ms(goals
        .iter()
        .map(|g| {
            let l = g.level();
            let part = if l == 4 { 1.0 } else { g.value / g.steps[l] };
            let mut k = card(&LEVELS[l], g.name, if l == 4 { tr!("Terminé", "Done").to_string() } else { tf!("Prochain palier : {}", "Next tier: {}", show(g.steps[l])) }, show(g.value), "", [4, 0, 0, 3, 1][l]);
            k.icon = ss(crate::page_profile::score_arc((part * 100.0) as i64));
            k
        })
        .collect());
}

fn records(c: &Ctx) -> Vec<AnCard> {
    let rec = |label: &str, f: &dyn Fn(&Fact) -> f64, fmt: &dyn Fn(f64) -> String| {
        let b = c.f.iter().max_by(|a, b| f(a).total_cmp(&f(b))).filter(|b| f(b) > -1e8 && f(b) != 0.0)?;
        Some(AnCard { icon: ss(img_champ(c.d, b.champ)), route: ss(c.route(b)), ..card("", label, ago(b.at), fmt(f(b)), "", 3) })
    };
    let int = |v: f64| crate::text::fr(v.round() as i64);
    [
        rec(tr!("Meilleure note", "Best grade"), &|x| x.note.unwrap_or(0) as f64, &int),
        rec(tr!("Meilleur KDA", "Best KDA"), &|x| kda(&x.me.stats), &d2),
        rec("Kills", &|x| x.stat("kills"), &int),
        rec("Assists", &|x| x.stat("assists"), &int),
        rec("CS", &|x| crate::history::cs(&x.me.stats), &int),
        rec(tr!("Dégâts", "Damage"), &|x| x.stat("totalDamageDealtToChampions"), &int),
        rec("Vision", &|x| x.stat("visionScore"), &int),
        rec(tr!("Victoire la plus rapide", "Fastest win"), &|x| if x.win { -x.min() } else { -1e9 }, &|v| crate::text::mmss(-v * 60.0)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn champions(c: &Ctx, out: &mut AnData) {
    let pool = bilan::pool(&c.f, now_ms());
    let total = c.f.len();
    let magic = {
        let (mut m, mut p) = (0.0, 0.0);
        for x in &c.f {
            m += x.stat("magicDamageDealtToChampions");
            p += x.stat("physicalDamageDealtToChampions");
        }
        (m + p > 0.0).then(|| m / (m + p))
    };
    let main = &pool[0];
    let share = main.games as f64 / total as f64;
    let mut tiles = vec![stat(pool.len().to_string(), if pool.len() > 1 { tr!("champions joués", "champions played") } else { tr!("champion joué", "champion played") }, 0), stat(pct0(share), tf!("sur {}", "on {}", c.name(main.champ)), 3)];
    let role = bilan::main_role(&c.f);
    if !role.is_empty() {
        tiles.push(stat(pct0(c.f.iter().filter(|x| x.role == role).count() as f64 / total as f64), tf!("en {}", "as {}", role_name(&role)), 0));
    }
    if let Some(m) = magic {
        tiles.push(stat(pct0(m), tr!("de dégâts magiques", "magic damage"), 0));
    }
    out.tiles = ms(tiles);
    let mut best: Vec<&bilan::Pool> = pool.iter().filter(|p| p.games >= 3).collect();
    best.sort_by(|a, b| {
        let s = |p: &bilan::Pool| (p.wins as f64 + 5.0) / (p.games as f64 + 10.0) + p.games as f64 / total as f64 * 0.1;
        s(b).total_cmp(&s(a))
    });
    out.picks = ms(best
        .iter()
        .take(3)
        .map(|p| {
            let mut k = card("", c.name(p.champ), format!("{}, KDA {}", plural(p.games, tr!("partie", "game")), d2(p.kda)), pct0(p.wr()), "", good(p.wr() >= 0.5));
            k.icon = ss(c.d.champs.get(&p.champ).map(|x| img_splash(&x.id)).unwrap_or_default());
            k.bar = p.wr() as f32;
            k.route = ss(format!("champion/{}", p.champ));
            k
        })
        .collect());
    let mut foes: HashMap<i64, Vec<&Fact>> = HashMap::new();
    c.f.iter().filter_map(|x| x.opp.as_ref().map(|o| (o.champion_id, x))).for_each(|(k, x)| foes.entry(k).or_default().push(x));
    let mut foes: Vec<_> = foes.into_iter().filter(|x| x.1.len() >= 2).collect();
    foes.sort_by(|a, b| wr(&a.1).total_cmp(&wr(&b.1)).then(b.1.len().cmp(&a.1.len())).then(a.0.cmp(&b.0)));
    if !foes.is_empty() {
        out.blocks = ms(vec![block(tr!("Tes adversaires les plus durs", "Your toughest opponents"), tr!("Tes victoires face à eux", "Your wins against them"), foes.iter().take(8).map(|(k, l)| AnBar { icon: ss(img_champ(c.d, *k)), ..group_bar(&c.name(*k), l) }).collect())]);
    }
    let rows = pool
        .iter()
        .map(|p| {
            let (v, t) = bilan::verdict(p, total);
            row(
                vec![
                    c.champ(p.champ),
                    txt(role_name(&p.role)),
                    txt(p.games.to_string()),
                    toned(pct0(p.wr()), if p.games < 3 { 4 } else { good(p.wr() >= 0.5) }),
                    txt(d2(p.kda)),
                    txt(d1(p.cs)),
                    note_cell(p.note.map(|n| n.round() as i64)),
                    txt(if p.month > 0 { tf!("{} V - {} D", "{}W - {}L", p.month_wins, p.month - p.month_wins) } else { "–".into() }),
                    toned(v, t),
                ],
                format!("champion/{}", p.champ),
            )
        })
        .collect();
    let mut tables = vec![table(
        tr!("Tous tes champions", "All your champions"),
        "",
        vec![col("Champion", 0.0), col(tr!("Poste", "Role"), 80.0), col(tr!("Parties", "Games"), 70.0), col(tr!("Victoires", "Wins"), 80.0), col("KDA", 64.0), col("CS/min", 70.0), col(tr!("Note", "Grade"), 70.0), col(tr!("30 jours", "30 days"), 100.0), col(tr!("Avis", "Verdict"), 150.0)],
        rows,
    )];
    tables.extend(contres(c, out));
    out.tables = ms(tables);
}

fn duo(c: &Ctx, out: &mut AnData) {
    let fulls: Vec<Arc<Game>> = c.f.iter().filter_map(|x| x.full.clone()).collect();
    let mates: Vec<_> = played_with(fulls.iter().map(|g| &**g), &c.st.who).into_iter().filter(|m| m.ally >= 2).collect();
    if mates.is_empty() {
        out.text = ss(if c.st.todo > 0 { tr!("Kairo lit tes parties…", "Kairo is reading your games…") } else { tr!("Aucun coéquipier croisé au moins deux fois dans tes parties récentes.", "No teammate met at least twice in your recent games.") });
        return;
    }
    let games = |puuid: &str| -> Vec<&Fact> { c.f.iter().filter(|x| x.full.as_ref().is_some_and(|g| g.find(puuid).is_some_and(|p| p.team_id == x.me.team_id))).collect() };
    let seen: Vec<&Fact> = c.f.iter().filter(|x| x.full.is_some()).collect();
    let (w, solo): (Vec<&Fact>, Vec<&Fact>) = seen.iter().partition(|x| x.friend);
    let mut list: Vec<(&crate::page_profile::Mate, Vec<&Fact>)> = mates.iter().map(|m| (m, games(&m.puuid))).filter(|x| x.1.len() >= 2).collect();
    list.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    let mut ranked: Vec<_> = list.iter().filter(|x| x.1.len() >= 3).collect();
    ranked.sort_by(|a, b| wr(&b.1).total_cmp(&wr(&a.1)));
    let mut tiles = vec![stat(if w.is_empty() { "–".into() } else { pct0(wr(&w)) }, tf!("avec un ami ({})", "with a friend ({})", plural(w.len(), tr!("partie", "game"))), if w.is_empty() { 4 } else { good(wr(&w) >= 0.5) }), stat(if solo.is_empty() { "–".into() } else { pct0(wr(&solo)) }, tf!("seul ({})", "solo ({})", plural(solo.len(), tr!("partie", "game"))), if solo.is_empty() { 4 } else { good(wr(&solo) >= 0.5) })];
    if let Some((m, l)) = ranked.first() {
        tiles.push(stat(m.name.split('#').next().unwrap_or_default(), tf!("meilleur duo, {}", "best duo, {}", pct0(wr(l))), 1));
    }
    if let Some((m, l)) = ranked.last().filter(|x| wr(&x.1) < wr(&ranked[0].1)) {
        tiles.push(stat(m.name.split('#').next().unwrap_or_default(), tf!("duo le moins bon, {}", "worst duo, {}", pct0(wr(l))), 2));
    }
    out.tiles = ms(tiles);
    let base = wr(&seen);
    let rows = list
        .iter()
        .take(30)
        .map(|(m, l)| {
            let last = l[0];
            let role = last.full.as_ref().and_then(|g| g.find(&m.puuid)).map(|p| (role_name(crate::live_draft::role_of(p)), p.champion_id)).unwrap_or(("–", 0));
            let gap = ((wr(l) - base) * 100.0).round() as i64;
            row(vec![txt(&m.name), txt(l.len().to_string()), toned(pct0(wr(l)), good(wr(l) >= 0.5)), txt(vd(l)), toned(format!("{} pts", signed(gap)), if l.len() < 3 || gap == 0 { 4 } else { good(gap > 0) }), txt(role.0), c.champ(role.1), toned(ago(last.at), 4)], format!("profil/{}", m.puuid))
        })
        .collect();
    out.tables = ms(vec![table(tr!("Tes coéquipiers", "Your teammates"), "", vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Ensemble", "Together"), 90.0), col(tr!("Victoires", "Wins"), 90.0), col(tr!("Bilan", "Record"), 110.0), col(tr!("Synergie", "Synergy"), 90.0), col(tr!("Poste", "Role"), 80.0), col(tr!("Dernier champion", "Last champion"), 170.0), col(tr!("Vu", "Seen"), 110.0)], rows)]);
}

fn pool_for(c: &[Fact]) -> (Vec<bilan::Pool>, String) {
    let role = bilan::main_role(c);
    let l: Vec<Fact> = c.iter().filter(|x| x.role == role).cloned().collect();
    (bilan::pool(&l, now_ms()).into_iter().take(8).collect(), role)
}

fn contres(c: &Ctx, out: &mut AnData) -> Option<AnTable> {
    let (pool, role) = pool_for(&c.f);
    let foe = c.st.foe;
    let mut champs: Vec<(i64, String)> = c.d.champs.iter().map(|(k, v)| (*k, v.name.clone())).collect();
    champs.sort_by_key(|x| crate::text::fold(&x.1));
    out.pick_label = ss(if foe == 0 { tr!("Choisis l'adversaire", "Pick the opponent").into() } else { c.name(foe) });
    out.pick = ms(champs.iter().map(|(k, n)| opt(format!("an-foe:{k}"), n, *k == foe)).collect());
    if foe == 0 {
        return None;
    }
    let mut rows: Vec<(f64, crate::TRow, AnCard)> = pool
        .iter()
        .filter(|p| p.champ != foe)
        .map(|p| {
            let mine: Vec<&Fact> = c.f.iter().filter(|x| x.champ == p.champ && x.opp.as_ref().is_some_and(|o| o.champion_id == foe)).collect();
            let v = c.st.versus.get(&(p.champ, foe)).filter(|v| v.0 > 0).map(|v| (v.1 as f64 / v.0 as f64, v.0));
            let s = v.map(|v| v.0).unwrap_or(0.48) + ((p.wins as f64 + 5.0) / (p.games as f64 + 10.0) - 0.5) * 0.4;
            let mut k = card("", c.name(p.champ), v.map(|v| tf!("{} de victoires contre {} chez tous les joueurs.", "{} win rate against {} across all players.", pct0(v.0), c.name(foe))).unwrap_or_else(|| tr!("Trop peu de parties de ce duel pour conclure.", "Too few games of this matchup to conclude.").into()), tf!("Toi : {} de victoires sur {}.", "You: {} win rate over {}.", pct0(p.wr()), plural(p.games, tr!("partie", "game"))), "", 3);
            k.icon = ss(img_champ(c.d, p.champ));
            k.route = ss(format!("matchups/{}/{}/{foe}", p.champ, match role.as_str() { "middle" => "mid", "bottom" => "adc", "utility" => "support", r => r }));
            let r = row(vec![c.champ(p.champ), v.map(|v| toned(pct0(v.0), good(v.0 >= 0.5))).unwrap_or_else(|| toned("–", 4)), txt(v.map(|v| crate::text::fr(v.1)).unwrap_or_else(|| "–".into())), toned(pct0(p.wr()), good(p.wr() >= 0.5)), txt(p.games.to_string()), txt(if mine.is_empty() { tr!("jamais joué", "never played").into() } else { vd(&mine) })], k.route.as_str());
            (s, r, k)
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    if c.st.asked != foe || pool.iter().any(|p| p.champ != foe && !c.st.versus.contains_key(&(p.champ, foe))) {
        out.busy = ss(tr!("Recherche des résultats de chaque duel…", "Looking up the results of each matchup…"));
    } else {
        out.cards = ms(rows.iter().take(3).enumerate().map(|(i, x)| AnCard { tag: ss([tr!("Premier choix", "Top pick"), tr!("Deuxième choix", "Second pick"), tr!("Troisième choix", "Third pick")][i]), ..x.2.clone() }).collect());
    }
    Some(table(&tf!("Tes champions contre {}", "Your champions against {}", c.name(foe)), "", vec![col(tr!("Ton champion", "Your champion"), 0.0), col(tr!("Contre lui", "Against them"), 110.0), col(tr!("Parties", "Games"), 100.0), col(tr!("Tes victoires", "Your wins"), 110.0), col(tr!("Tes parties", "Your games"), 100.0), col(tr!("Vos duels", "Your matchups"), 130.0)], rows.into_iter().map(|x| x.1).collect()))
}

fn ask_foe(a: &mut App) {
    let (foe, run) = (a.an.foe, a.an.run);
    let Some(d) = a.d.clone() else { return };
    if foe == 0 || a.an.asked == foe {
        return;
    }
    a.an.asked = foe;
    let list: Vec<Fact> = a.an.facts.iter().filter(|f| a.an.keeps(f)).cloned().collect();
    let (pool, role) = pool_for(&list);
    let filter = (a.an.ranked, a.an.role.clone());
    let pos = match role.as_str() {
        "middle" | "" => "mid",
        "bottom" => "adc",
        "utility" => "support",
        r => r,
    }
    .to_string();
    let key = move |id: i64| d.champs.get(&id).map(|c| crate::meta_tabs::board_key(&c.id)).unwrap_or_default();
    for p in pool.into_iter().filter(|p| p.champ != foe) {
        let args = json!({"my_champion": key(p.champ), "opponent_champion": key(foe), "position": pos, "lang": crate::lang::riot()});
        let filter = filter.clone();
        spawn(async move {
            let v = crate::opgg::call("lol_get_lane_matchup_guide", args).await.unwrap_or(Value::Null);
            let hit = crate::page_matchups::parse_foes(&v["data"]["counters"]).into_iter().find(|f| f.champ == foe).map(|f| (f.play, f.win)).unwrap_or((0, 0));
            on_ui(move |a| {
                if a.an.run == run && (a.an.ranked, &a.an.role) == (filter.0, &filter.1) {
                    a.an.versus.insert((p.champ, foe), hit);
                    render(a);
                }
            });
        });
    }
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "an-ranked" {
        a.an.ranked = !a.an.ranked;
        a.an.forget_duels();
    } else if let Some(r) = key.strip_prefix("an-role:") {
        a.an.role = if a.an.role == r { String::new() } else { r.into() };
        a.an.forget_duels();
    } else if let Some(k) = key.strip_prefix("an-foe:") {
        a.an.foe = k.parse().unwrap_or(0);
        a.an.asked = 0;
    } else if let Some(k) = key.strip_prefix("an-open:") {
        let k = bilan::patterns(&a.an.facts).iter().map(|p| p.key).find(|x| *x == k);
        a.an.open = if a.an.open == k { None } else { k };
    } else {
        return false;
    }
    render(a);
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn change_follows_the_sign() {
        assert_eq!(super::change(-200.0, -500.0), 60.0);
        assert_eq!(super::change(300.0, -300.0), 200.0);
        assert_eq!(super::change(5.0, 10.0), -50.0);
        assert_eq!(super::change(5.0, 0.0), 0.0);
    }
}
