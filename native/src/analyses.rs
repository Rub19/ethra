use crate::bilan::{self, Fact};
use crate::history::{is_remake, kda, Game};
use crate::lol::*;
use crate::page_profile::{col, iconed, keep_games, lp_delta, played_with, row, spark, toned, txt, LpPt};
use crate::text::{ago, d1, d2, date_long, date_short, now_ms, pct0, signed};
use crate::{good, ms, on_ui, opt, spawn, ss, stat, AnBar, AnBlock, AnCard, AnData, AnLine, AnTable, App, Cell, Stat};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const TABS: [(&str, &str); 12] = [
    ("resume", "Résumé"),
    ("debrief", "Débrief"),
    ("patterns", "Patterns"),
    ("progression", "Progression"),
    ("champions", "Champions"),
    ("adn", "ADN"),
    ("stats", "Stats"),
    ("duo", "Duo"),
    ("contres", "Contres"),
    ("suivi", "Suivi"),
    ("bande", "La bande"),
    ("coach", "Coach"),
];

pub fn icon(tab: &str) -> &'static str {
    match tab {
        "resume" => "M5 3H3.5v11h9V3H11M5.500 1.800h5v2.400h-5zM6 7.500h4M6 10.500h4",
        "debrief" => "M2.500 3h11v7.500H8L4.500 13.500v-3h-2z",
        "patterns" => "M8 13.500a5.500 5.500 0 1 0 0-11a5.500 5.500 0 1 0 0 11M8 1v3M8 12v3M1 8h3M12 8h3",
        "progression" => "M2 11.500l4-4 3 3 5-6M10.500 4.500H14V8",
        "champions" => "M8 2l6 3-6 3-6-3zM2 8l6 3 6-3M2 11l6 3 6-3",
        "adn" => "M5 1.500c0 4 6 5 6 9v4M11 1.500c0 4-6 5-6 9v4M5.500 4h5M5.500 12h5",
        "duo" => "M6 7.500a2.500 2.500 0 1 0 0-5a2.500 2.500 0 1 0 0 5M1.500 13.500c0-5 9-5 9 0M11 3a2.300 2.300 0 0 1 0 4.500M12.500 9.500c1.500.6 2 2 2 4",
        "suivi" => "M8 13.500a5.500 5.500 0 1 0 0-11a5.500 5.500 0 1 0 0 11M8 5v3.200l2.200 1.500",
        "bande" => "M8 8a2.500 2.500 0 1 0 0-5a2.500 2.500 0 1 0 0 5M3 13.500c0-5 10-5 10 0",
        "coach" => "M8 2c.6 3 2 4.400 5 5c-3 .6-4.400 2-5 5c-.6-3-2-4.400-5-5c3-.6 4.400-2 5-5z",
        "contres" => crate::VERSUS,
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
        _ => "Autre",
    }
}

fn own(a: &App, puuid: &str) -> bool {
    a.self_.as_ref().is_some_and(|s| s.puuid == puuid)
}

fn build(puuid: &str, games: &[Game], deep: &HashMap<i64, (Arc<Game>, Vec<Value>)>) -> Vec<Fact> {
    let mut out: Vec<Fact> = games
        .iter()
        .filter(|g| !is_remake(g) && g.map_id == 11)
        .map(|g| {
            let d = deep.get(&g.game_id);
            let mut f = bilan::fact(g, puuid, d.map(|x| x.0.clone()), d.map(|x| &x.1[..]).unwrap_or(&[]));
            f.lp = lp_delta(puuid, g, games);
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
    if let (None, Some(s), Some(_)) = (&puuid, a.self_.clone(), &a.d) {
        let kept: Vec<Game> = crate::store::load(&format!("rw-games-{}", s.puuid)).unwrap_or_default();
        a.an.facts = build(&s.puuid, &kept, &HashMap::new());
        a.an.who = s.puuid.clone();
        a.an.sum = s;
        a.an.todo = 1;
        if !a.an.facts.is_empty() {
            render(a);
        }
    }
    spawn(async move {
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
            Ok((s, r.unwrap_or_default(), h, dd?))
        }
        .await;
        on_ui(move |a| {
            if a.an.run != run {
                return;
            }
            match r {
                Ok((s, ranks, h, dd)) => {
                    let games = if puuid.is_some() && !own(a, &s.puuid) { h } else { keep_games(&s.puuid, h) };
                    a.d = Some(dd);
                    a.an.lp = crate::store::load(&format!("rw-lp-{}", s.puuid)).unwrap_or_default();
                    a.an.who = s.puuid.clone();
                    a.an.sum = s;
                    a.an.ranks = ranks;
                    a.an.at = now_ms();
                    a.an.facts = build(&a.an.who, &games, &HashMap::new());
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
                            d.busy = ss(format!("Lecture détaillée : {seen} parties sur {}", a.an.todo));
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
    let t = r.split('/').nth(1).unwrap_or("resume").to_string();
    if TABS.iter().any(|x| x.0 == t) { t } else { "resume".into() }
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
    format!("{w} V - {} D", f.len() - w)
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n > 1 { "s" } else { "" })
}

fn kda_all(f: &[&Fact]) -> f64 {
    f.iter().map(|x| x.stat("kills") + x.stat("assists")).sum::<f64>() / f.iter().map(|x| x.stat("deaths")).sum::<f64>().max(1.0)
}

fn bar(label: impl AsRef<str>, value: f64, text: impl AsRef<str>, sub: impl AsRef<str>, tone: i32) -> AnBar {
    AnBar { label: ss(label), value: value.clamp(0.0, 1.0) as f32, text: ss(text), sub: ss(sub), tone }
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
        return bar(label, 0.0, "–", "aucune partie", 4);
    }
    let w = wr(f);
    bar(label, w, pct0(w), plural(f.len(), "partie"), if f.len() < 3 { 4 } else { good(w >= 0.5) })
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
    fn game_row(&self, f: &Fact, extra: Vec<Cell>) -> crate::TRow {
        let mut c = vec![self.champ(f.champ), toned(if f.win { "Victoire" } else { "Défaite" }, good(f.win)), txt(format!("{}/{}/{}", f.stat("kills"), f.stat("deaths"), f.stat("assists")))];
        c.extend(extra);
        c.push(toned(ago(f.at), 4));
        row(c, self.route(f))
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
    let mut filters = vec![opt("an-ranked", "Classées seulement", st.ranked)];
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
        busy: ss(if st.todo > 0 { "Lecture détaillée de tes parties…" } else { "" }),
        tab: ss(&tab),
        ..Default::default()
    };
    if cx.f.is_empty() {
        out.title = ss("Aucune partie à analyser");
        out.text = ss("Il faut au moins une partie sur la Faille de l'invocateur. Change les filtres ou joue une partie.");
    } else {
        match tab.as_str() {
            "debrief" => debrief(&cx, &mut out),
            "patterns" => patterns(&cx, &mut out),
            "progression" => progression(&cx, &mut out),
            "champions" => champions(&cx, &mut out),
            "adn" => adn(&cx, &mut out),
            "stats" => stats(&cx, &mut out),
            "duo" => duo(&cx, &mut out),
            "contres" => contres(&cx, &mut out),
            "bande" => crate::bande::bande(&cx.f, &st.who, &d, st.todo > 0, &mut out),
            "coach" => crate::bande::coach(&cx.f, &d, &mut out),
            "suivi" => suivi(&cx, own(a, &st.who), &mut out),
            _ => resume(&cx, &mut out),
        }
    }
    a.data().set_an(out);
    crate::tabs::render(a);
    if tab == "contres" {
        ask_foe(a);
    }
}

fn base_tiles(f: &[&Fact]) -> Vec<Stat> {
    let mut v = vec![
        stat(pct0(wr(f)), format!("de victoires ({})", vd(f)), good(wr(f) >= 0.5)),
        stat(d2(kda_all(f)), "KDA", if kda_all(f) >= 3.0 { 1 } else { 0 }),
        stat(d1(avg(f.iter().map(|x| x.cs_min())).unwrap_or(0.0)), "CS par minute", 0),
    ];
    if let Some(x) = avg(f.iter().filter_map(|x| x.vision_min())) {
        v.push(stat(d2(x), "vision par minute", if x >= 1.0 { 1 } else { 0 }));
    }
    if let Some(x) = avg(f.iter().filter_map(|x| x.note.map(|n| n as f64))) {
        let n = x.round() as i64;
        v.push(stat(format!("{} {n}", bilan::letter(n)), "note moyenne sur 100", bilan::letter_tone(n)));
    }
    v
}

fn streak(f: &[Fact]) -> (bool, usize) {
    let w = f[0].win;
    (w, f.iter().take_while(|x| x.win == w).count())
}

fn resume(c: &Ctx, out: &mut AnData) {
    let all: Vec<&Fact> = c.f.iter().collect();
    let last: Vec<&Fact> = all.iter().take(20).copied().collect();
    let (w, n) = streak(&c.f);
    let role = bilan::main_role(&c.f);
    let pool = bilan::pool(&c.f, now_ms());
    let mut line = format!("Sur {}, ", plural(last.len(), "partie"));
    line += &format!("{} de victoires, surtout {} et {}.", pct0(wr(&last)), if role.is_empty() { "sur plusieurs postes".into() } else { format!("en {}", role_name(&role)) }, pool.first().map(|p| c.name(p.champ)).unwrap_or_default());
    if n >= 3 {
        line += &format!(" {n} {} d'affilée.", if w { "victoires" } else { "défaites" });
    }
    out.title = ss("Lecture du profil");
    out.text = ss(line);
    out.strip = ms(last.iter().rev().map(|x| x.win).collect());
    let mut tiles = base_tiles(&last);
    if let Some(q) = c.st.ranks.get("RANKED_SOLO_5x5").filter(|q| has_rank(Some(q))) {
        tiles.insert(0, stat(rank_label(Some(q)), "Solo/Duo", 3));
    }
    out.tiles = ms(tiles);
    let deaths = avg(last.iter().map(|x| x.stat("deaths"))).unwrap_or(0.0);
    let mut cards = vec![card("Morts", if deaths > 7.0 { "Trop élevé" } else if deaths > 5.0 { "Correct" } else { "Bon" }, format!("{} morts par partie en moyenne.", d1(deaths)), "", "", if deaths > 7.0 { 2 } else if deaths > 5.0 { 0 } else { 1 })];
    if let Some(v) = avg(last.iter().filter_map(|x| x.vision_min())) {
        cards.push(card("Vision", if v >= 1.0 { "Bon" } else if v >= 0.7 { "Correct" } else { "Trop faible" }, format!("{} par minute. Repère : 1 par minute.", d2(v)), "", "", if v >= 1.0 { 1 } else if v >= 0.7 { 0 } else { 2 }));
    }
    let ahead: Vec<&Fact> = last.iter().filter(|x| x.at15.is_some_and(|l| l.gold >= 300.0)).copied().collect();
    if ahead.len() >= 3 {
        let r = wr(&ahead);
        cards.push(card("Conversion", if r >= 0.65 { "Bon" } else { "À travailler" }, format!("{} de victoires quand tu mènes à 15 minutes.", pct0(r)), vd(&ahead), "", good(r >= 0.65)));
    }
    out.cards = ms(cards);
    let roles: Vec<AnBar> = ["top", "jungle", "middle", "bottom", "utility"]
        .iter()
        .filter_map(|r| {
            let l: Vec<&Fact> = all.iter().filter(|x| x.role == *r).copied().collect();
            (!l.is_empty()).then(|| {
                let mut b = group_bar(role_name(r), &l);
                b.sub = ss(format!("{} sur {}, {} morts", l.iter().filter(|x| x.win).count(), l.len(), d1(avg(l.iter().map(|x| x.stat("deaths"))).unwrap_or(0.0))));
                b
            })
        })
        .collect();
    let now: Vec<AnBar> = bilan::pool(&c.f.iter().filter(|x| now_ms() - x.at < 30 * DAY).cloned().collect::<Vec<_>>(), now_ms())
        .iter()
        .take(6)
        .map(|p| bar(c.name(p.champ), p.wr(), pct0(p.wr()), if p.games < 3 { format!("{}, trop peu pour juger", plural(p.games, "partie")) } else { plural(p.games, "partie") }, if p.games < 3 { 4 } else { good(p.wr() >= 0.5) }))
        .collect();
    out.blocks = ms(vec![block("Postes joués", "Victoires par poste", roles), block("Champions du moment", "30 derniers jours", now)]);
    let rows = last.iter().take(8).map(|f| c.game_row(f, vec![note_cell(f.note), f.opp.as_ref().map(|o| c.champ(o.champion_id)).unwrap_or_else(|| txt("–")), txt(f.lp.map(signed).unwrap_or_else(|| "–".into()))])).collect();
    out.tables = ms(vec![table("Dernières parties", "Note de Kairo : ta place parmi les 10 joueurs sur six critères, plus 10 points en cas de victoire.", vec![col("Champion", 0.0), col("Résultat", 100.0), col("K/D/A", 100.0), col("Note", 90.0), col("Face à", 0.0), col("LP", 70.0), col("Quand", 120.0)], rows)]);
}

fn plan(list: &[bilan::Pattern]) -> Vec<AnCard> {
    list.iter()
        .filter(|p| p.gap() < 0.0)
        .take(3)
        .enumerate()
        .map(|(i, p)| card(&format!("Priorité {}", i + 1), p.advice, format!("{} te coûte environ {} victoires sur 20 parties.", p.title, d1(-p.cost())), format!("{} avec, {} sans. {}.", pct0(p.with.0 as f64 / p.with.1 as f64), pct0(p.without.0 as f64 / p.without.1 as f64), p.trust()), "", 3))
        .collect()
}

fn suivi(c: &Ctx, own: bool, out: &mut AnData) {
    use crate::suivi::*;
    let (weeks, months) = (mental(&c.f), season(&c.f, &c.st.lp));
    out.title = ss(if own { "Ton suivi" } else { "Son suivi" });
    out.text = ss(format!("L'évolution mois par mois et semaine par semaine, sur {}.", plural(c.f.len(), "partie")));
    let mut lines = season_lines(&months);
    lines.extend(mental_lines(&weeks));
    out.lines = ms(lines);
    let mut tables = vec![season_table(&months), mental_table(&weeks)];
    if own {
        let goal = goal_saved();
        out.cards = ms(goal_cards(goal.as_ref(), &c.st.facts));
        if let Some(t) = goal.map(|g| goal_table(&g, &c.st.facts, &c.st.who, &|id| c.champ(id))) {
            tables.insert(0, t);
        }
    }
    out.tables = ms(tables);
}

fn debrief(c: &Ctx, out: &mut AnData) {
    let x = &c.f[0];
    let before: Vec<&Fact> = c.f.iter().skip(1).filter(|o| o.role == x.role).take(20).collect();
    out.title = ss(format!("Ta dernière partie : {} avec {}", if x.win { "victoire" } else { "défaite" }, c.name(x.champ)));
    out.text = ss(format!("{}, {} minutes. Comparée à tes {} parties précédentes au même poste. Ce débrief suit des règles fixes, sans IA : chaque phrase vient d'un chiffre.", ago(x.at), (x.min()).round(), before.len()));
    out.tiles = ms(vec![
        stat(format!("{}/{}/{}", x.stat("kills"), x.stat("deaths"), x.stat("assists")), "K/D/A", 0),
        stat(x.note.map(|n| format!("{} {n}", bilan::letter(n))).unwrap_or_else(|| "–".into()), "note sur 100", x.note.map(bilan::letter_tone).unwrap_or(4)),
        stat(d1(x.cs_min()), "CS par minute", 0),
        stat(x.kp.map(pct0).unwrap_or_else(|| "–".into()), "participation", 0),
        stat(x.lp.map(signed).unwrap_or_else(|| "–".into()), "LP", x.lp.map(|v| good(v >= 0)).unwrap_or(4)),
    ]);
    let mut cards = vec![];
    let mut cmp = |label: &str, me: Option<f64>, f: &dyn Fn(&Fact) -> Option<f64>, low: bool, fmt: fn(f64) -> String, todo: &str| {
        let (Some(me), Some(m)) = (me, avg(before.iter().filter_map(|b| f(b)))) else { return };
        if m <= 0.0 || (me / m - 1.0).abs() < 0.12 {
            return;
        }
        let better = (me > m) != low;
        cards.push(card(if better { "À garder" } else { "À corriger" }, label, format!("{} cette fois, {} d'habitude.", fmt(me), fmt(m)), "", if better { "" } else { todo }, good(better)));
    };
    cmp("Morts", Some(x.stat("deaths")), &|b| Some(b.stat("deaths")), true, d1, "Revois tes deux premières morts dans la chronologie de la partie.");
    cmp("CS par minute", Some(x.cs_min()), &|b| Some(b.cs_min()), false, d1, "Prends la vague la plus proche après chaque combat.");
    cmp("Vision par minute", x.vision_min(), &|b| b.vision_min(), false, d2, "Une balise de contrôle à chaque retour à la base.");
    cmp("Participation aux kills", x.kp, &|b| b.kp, false, pct0, "Rejoins les objectifs dès que ta vague est poussée.");
    cmp("Dégâts par minute", Some(x.stat("totalDamageDealtToChampions") / x.min()), &|b| Some(b.stat("totalDamageDealtToChampions") / b.min()), false, |v| crate::text::fr(v.round() as i64), "Frappe la cible la plus proche sans attendre l'ouverture parfaite.");
    if let Some(l) = x.at15 {
        cards.push(card(if l.gold >= 0.0 { "À garder" } else { "À corriger" }, "Ta voie à 15 minutes", format!("{} or et {} CS face à {}.", signed(l.gold as i64), signed(l.cs as i64), x.opp.as_ref().map(|o| c.name(o.champion_id)).unwrap_or_default()), "", "", good(l.gold >= 0.0)));
    }
    if cards.is_empty() {
        cards.push(card("Stable", "Une partie dans ta moyenne", "Aucun écart important avec tes parties précédentes.", "", "", 0));
    }
    let next = plan(&bilan::patterns(&c.f));
    out.cards = ms(cards);
    out.more_title = ss("Ton plan d'action");
    out.more_text = ss(if next.is_empty() { "Pas encore assez de parties pour dégager une priorité sûre : il en faut au moins 5 avec et 5 sans chaque habitude." } else { "Les trois habitudes qui te coûtent le plus de victoires, chiffrées sur tes propres parties." });
    out.more = ms(next);
    let now = now_ms();
    let week = |k: i64| -> Vec<&Fact> { c.f.iter().filter(|f| (k * 7 * DAY..(k + 1) * 7 * DAY).contains(&(now - f.at))).collect() };
    let (w0, w1) = (week(0), week(1));
    let r = |label: &str, f: &dyn Fn(&[&Fact]) -> String| row(vec![txt(label), txt(if w0.is_empty() { "–".into() } else { f(&w0) }), toned(if w1.is_empty() { "–".into() } else { f(&w1) }, 4)], "");
    out.tables = ms(vec![table(
        "Rapport de la semaine",
        "Les 7 derniers jours face aux 7 jours d'avant.",
        vec![col("", 0.0), col("Cette semaine", 150.0), col("Semaine d'avant", 150.0)],
        vec![
            r("Parties", &|l| l.len().to_string()),
            r("Victoires", &|l| format!("{} ({})", pct0(wr(l)), vd(l))),
            r("KDA", &|l| d2(kda_all(l))),
            r("CS par minute", &|l| d1(avg(l.iter().map(|x| x.cs_min())).unwrap_or(0.0))),
            r("Morts par partie", &|l| d1(avg(l.iter().map(|x| x.stat("deaths"))).unwrap_or(0.0))),
            r("Note moyenne", &|l| avg(l.iter().filter_map(|x| x.note.map(|n| n as f64))).map(|n| format!("{} {}", bilan::letter(n.round() as i64), n.round())).unwrap_or_else(|| "–".into())),
        ],
    )]);
}

fn patterns(c: &Ctx, out: &mut AnData) {
    let list = bilan::patterns(&c.f);
    let leak = list.iter().find(|p| p.gap() < 0.0);
    let zones: Vec<(&str, f64, f64)> = vec![("0 à 6 min", 0.0, 6.0), ("6 à 10 min", 6.0, 10.0), ("10 à 14 min", 10.0, 14.0), ("14 à 18 min", 14.0, 18.0), ("18 à 22 min", 18.0, 22.0), ("22 à 26 min", 22.0, 26.0), ("Après 26 min", 26.0, 1e9)];
    let timed: Vec<&Fact> = c.f.iter().filter(|x| x.deaths.is_some()).collect();
    let cost: Vec<(AnBar, f64)> = zones
        .iter()
        .map(|(l, a, b)| {
            let (w, wo): (Vec<&Fact>, Vec<&Fact>) = timed.iter().filter(|x| x.min() > *a).partition(|x| x.deaths.as_ref().is_some_and(|d| d.iter().any(|t| t >= a && t < b)));
            if w.len() < bilan::MIN_GROUP || wo.len() < bilan::MIN_GROUP {
                return (bar(l, 0.0, "–", "pas assez de parties", 4), 0.0);
            }
            let g = wr(&w) - wr(&wo);
            (bar(l, g.abs() * 1.5, format!("{} pts", signed((g * 100.0).round() as i64)), format!("{} de victoires avec une mort, {} sans", pct0(wr(&w)), pct0(wr(&wo))), good(g >= 0.0)), g)
        })
        .collect();
    let red = cost.iter().filter(|x| x.1 < 0.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0.label.to_string());
    out.title = ss("Ce qui te fait gagner ou perdre");
    out.text = ss(format!("Kairo compare tes victoires avec et sans chaque habitude, sur {}. Une habitude apparaît à partir de 5 parties de chaque côté et 10 points d'écart.", plural(c.f.len(), "partie")));
    out.tiles = ms(vec![
        stat(leak.map(|p| format!("{} pts", signed((p.gap() * 100.0).round() as i64))).unwrap_or_else(|| "–".into()), "plus grosse fuite", 2),
        stat(leak.map(|p| d1(-p.cost())).unwrap_or_else(|| "–".into()), "victoires à gagner sur 20 parties", 1),
        stat(red.unwrap_or_else(|| "–".into()), "moment le plus dangereux", 0),
        stat(list.len().to_string(), if list.len() > 1 { "habitudes repérées" } else { "habitude repérée" }, 3),
    ]);
    out.cards = ms(list
        .iter()
        .map(|p| {
            let g = p.gap();
            let mut k = card(p.family, p.title, format!("{} de victoires avec ({} V - {} D), {} sans ({} V - {} D).", pct0(p.with.0 as f64 / p.with.1 as f64), p.with.0, p.with.1 - p.with.0, pct0(p.without.0 as f64 / p.without.1 as f64), p.without.0, p.without.1 - p.without.0), format!("{} pts. {}.", signed((g * 100.0).round() as i64), p.trust()), if g < 0.0 || matches!(p.key, "avance" | "sang") { p.advice } else { "" }, good(g > 0.0));
            k.key = ss(format!("an-open:{}", p.key));
            k.button = ss(if c.st.open == Some(p.key) { "Masquer les parties" } else { "Voir les parties" });
            k
        })
        .collect());
    if list.is_empty() {
        out.cards = ms(vec![card("Pas encore de preuve", "Rien d'assez net pour l'instant", "Continue à jouer : les habitudes apparaissent quand l'écart est assez grand pour ne pas être dû au hasard.", "", "", 0)]);
    }
    let long = |a: f64, b: f64| -> Vec<&Fact> { c.f.iter().filter(|x| x.min() >= a && x.min() < b).collect() };
    out.blocks = ms(vec![
        block("Coût d'une mort selon le moment", if timed.is_empty() { "Il faut ouvrir le client League une fois : lui seul donne la chronologie de tes parties." } else { "Écart de victoires quand tu meurs dans cette tranche" }, cost.into_iter().map(|x| x.0).collect()),
        block("Victoires selon la durée", "Durée de la partie", vec![group_bar("Moins de 24 min", &long(0.0, 24.0)), group_bar("24 à 29 min", &long(24.0, 29.0)), group_bar("29 à 34 min", &long(29.0, 34.0)), group_bar("34 min et plus", &long(34.0, 1e9))]),
    ]);
    if let Some(p) = c.st.open.and_then(|k| list.iter().find(|p| p.key == k)) {
        out.tables = ms(vec![table(p.title, "Les parties concernées", vec![col("Champion", 0.0), col("Résultat", 100.0), col("K/D/A", 100.0), col("Note", 90.0), col("Quand", 120.0)], c.f.iter().filter(|f| p.ids.contains(&f.id)).map(|f| c.game_row(f, vec![note_cell(f.note)])).collect())]);
    }
}

fn change(now: f64, old: f64) -> f64 {
    if old.abs() < 1e-9 { 0.0 } else { (now - old) / old.abs() * 100.0 }
}

fn progression(c: &Ctx, out: &mut AnData) {
    let all: Vec<&Fact> = c.f.iter().collect();
    let half = (all.len() / 2).min(20);
    let (now, old): (Vec<&Fact>, Vec<&Fact>) = (all.iter().take(half.max(1)).copied().collect(), all.iter().skip(half.max(1)).take(half.max(1)).copied().collect());
    out.title = ss("Ta progression");
    out.text = ss(format!("Tes {} dernières parties face aux {} d'avant.", now.len(), old.len()));
    let line = |title: &str, f: &dyn Fn(&Fact) -> Option<f64>, fmt: fn(f64) -> String, low: bool| {
        let vals: Vec<f64> = all.iter().take(40).rev().filter_map(|x| f(x)).collect();
        let smooth: Vec<f64> = vals.windows(5.min(vals.len().max(1))).map(|w| w.iter().sum::<f64>() / w.len() as f64).collect();
        let (a, b) = (avg(now.iter().filter_map(|x| f(x)))?, avg(old.iter().filter_map(|x| f(x))));
        let gap = b.map(|b| change(a, b)).unwrap_or(0.0);
        Some(AnLine { title: ss(title), value: ss(fmt(a)), sub: ss(b.map(|b| format!("{} avant", fmt(b))).unwrap_or_default()), path: ss(spark(&smooth, 300.0, 60.0)), tone: if gap.abs() < 3.0 { 4 } else { good((gap > 0.0) != low) }, delta: ss(if gap.abs() < 3.0 { "stable".into() } else { format!("{} %", signed(gap.round() as i64)) }) })
    };
    let mut lines: Vec<AnLine> = [
        line("Victoires", &|x| Some(x.win as i32 as f64), pct0, false),
        line("KDA", &|x| Some(kda(&x.me.stats)), d2, false),
        line("Morts", &|x| Some(x.stat("deaths")), d1, true),
        line("CS par minute", &|x| Some(x.cs_min()), d1, false),
        line("Vision par minute", &|x| x.vision_min(), d2, false),
        line("Note", &|x| x.note.map(|n| n as f64), |v| v.round().to_string(), false),
        line("Or à 10 min face à l'adversaire", &|x| x.at10.map(|l| l.gold), |v| signed(v.round() as i64), false),
        line("Or à 15 min face à l'adversaire", &|x| x.at15.map(|l| l.gold), |v| signed(v.round() as i64), false),
    ]
    .into_iter()
    .flatten()
    .collect();
    for l in lines.iter_mut().filter(|l| l.title.starts_with("Or à")) {
        l.delta = ss("");
    }
    if c.st.lp.len() > 1 {
        let v: Vec<f64> = c.st.lp.iter().map(|p| p.v as f64).collect();
        let g = v[v.len() - 1] - v[0];
        lines.insert(0, AnLine { title: ss("LP en Solo/Duo"), value: ss(format!("{} LP", signed(g as i64))), sub: ss(format!("depuis le {}", date_short(c.st.lp[0].t))), path: ss(spark(&v, 300.0, 60.0)), tone: good(g >= 0.0), delta: ss("") });
    }
    out.lines = ms(lines);
    let days: Vec<AnBar> = (0..14)
        .filter_map(|k| {
            let t = crate::text::midnight_ms() - k * DAY;
            let l: Vec<&Fact> = all.iter().filter(|x| x.at >= t && x.at < t + DAY).copied().collect();
            let lp: Vec<i64> = l.iter().filter_map(|x| x.lp).collect();
            (!l.is_empty()).then(|| bar(date_long(t), wr(&l), if lp.is_empty() { pct0(wr(&l)) } else { format!("{} LP", signed(lp.iter().sum())) }, vd(&l), good(if lp.is_empty() { wr(&l) >= 0.5 } else { lp.iter().sum::<i64>() >= 0 })))
        })
        .collect();
    let list = bilan::patterns(&c.f);
    let tilt: Vec<AnBar> = [0usize, 1, 2, 3]
        .iter()
        .map(|k| {
            let l: Vec<&Fact> = c.f.iter().enumerate().filter(|(i, _)| c.f[i + 1..].iter().take_while(|x| !x.win).count().min(3) == *k && i + 1 < c.f.len()).map(|x| x.1).collect();
            group_bar(["Après une victoire", "Après 1 défaite", "Après 2 défaites", "Après 3 défaites ou plus"][*k], &l)
        })
        .collect();
    let mut blocks = vec![block("Tes 14 derniers jours", "Jours joués", days), block("Après une défaite", list.iter().find(|p| p.key == "tilt" && p.gap() < 0.0).map(|p| p.advice).unwrap_or("Tes victoires selon les défaites juste avant"), tilt)];
    blocks.retain(|b| slint::Model::row_count(&b.bars) > 0);
    out.blocks = ms(blocks);
    const LEVELS: [&str; 5] = ["À débloquer", "Bronze", "Argent", "Or", "Légendaire"];
    let mut goals = bilan::goals(&c.f);
    goals.sort_by_key(|g| std::cmp::Reverse(g.level()));
    let show = |v: f64| if v.fract() == 0.0 { format!("{v}") } else { d1(v) };
    out.more_title = ss("Succès");
    out.more_text = ss("Quatre paliers par succès, comptés sur les parties gardées par Kairo.");
    out.more = ms(goals
        .iter()
        .map(|g| {
            let l = g.level();
            let mut k = card(LEVELS[l], g.name, format!("{} {}", show(g.value), g.unit), g.family, "", [4, 0, 0, 3, 1][l]);
            k.bar = if l == 4 { 1.0 } else { (g.value / g.steps[l]) as f32 };
            k.proof = ss(if l == 4 { "Dernier palier atteint".to_string() } else { format!("Prochain palier : {}", show(g.steps[l])) });
            k
        })
        .collect());
    let month: Vec<&Fact> = all.iter().filter(|x| now_ms() - x.at < 30 * DAY).copied().collect();
    if !month.is_empty() {
        let p = bilan::pool(&month.iter().map(|x| (*x).clone()).collect::<Vec<_>>(), now_ms());
        let best = month.iter().max_by_key(|x| x.note.unwrap_or(0)).unwrap();
        let secs: i64 = month.iter().map(|x| x.secs).sum();
        let night = month.iter().filter(|x| bilan::hour(x.at) >= 23 || bilan::hour(x.at) < 5).count();
        let r = |a: &str, b: String| row(vec![txt(a), txt(b)], "");
        out.tables = ms(vec![table(
            "Récap des 30 derniers jours",
            "",
            vec![col("", 0.0), col("", 320.0)],
            vec![
                r("Parties", format!("{}, {}", month.len(), vd(&month))),
                r("Temps de jeu", crate::history::minutes_text(secs)),
                r("Champion le plus joué", p.first().map(|p| format!("{}, {}", c.name(p.champ), plural(p.games, "partie"))).unwrap_or_default()),
                r("Meilleure partie", format!("{} {}/{}/{}{}", c.name(best.champ), best.stat("kills"), best.stat("deaths"), best.stat("assists"), best.note.map(|n| format!(", note {n}")).unwrap_or_default())),
                r("Parties la nuit", format!("{night} après 23 h")),
            ],
        )]);
    }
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
    out.title = ss("Ton champion pool");
    let main = &pool[0];
    let share = main.games as f64 / total as f64;
    out.text = ss(format!(
        "{} {}. {}",
        c.name(main.champ),
        format!("représente {} de tes parties", pct0(share)),
        if share > 0.5 { "Prépare un deuxième choix solide pour les parties où il est banni." } else if pool.len() > 12 && share < 0.2 { "Tu joues beaucoup de champions : garde-en trois pour progresser plus vite." } else { "Ton pool est équilibré." }
    ));
    let mut tiles = vec![stat(pool.len().to_string(), "champions joués", 0), stat(pct0(share), format!("sur {}", c.name(main.champ)), 3)];
    let role = bilan::main_role(&c.f);
    if !role.is_empty() {
        tiles.push(stat(pct0(c.f.iter().filter(|x| x.role == role).count() as f64 / total as f64), format!("en {}", role_name(&role)), 0));
    }
    if let Some(m) = magic {
        tiles.push(stat(pct0(m), "de dégâts magiques", 0));
    }
    out.tiles = ms(tiles);
    let mut best: Vec<&bilan::Pool> = pool.iter().filter(|p| p.games >= 3).collect();
    best.sort_by(|a, b| {
        let s = |p: &bilan::Pool| (p.wins as f64 + 5.0) / (p.games as f64 + 10.0) + p.games as f64 / total as f64 * 0.1;
        s(b).total_cmp(&s(a))
    });
    out.cards = ms(best
        .iter()
        .take(3)
        .map(|p| {
            let mut k = card("À garder", c.name(p.champ), format!("{} de victoires sur {}, KDA {}.", pct0(p.wr()), plural(p.games, "partie"), d2(p.kda)), bilan::verdict(p, total).0, "", 3);
            k.icon = ss(img_champ(c.d, p.champ));
            k.route = ss(format!("champion/{}", p.champ));
            k
        })
        .collect());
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
                    txt(p.cs10.map(|x| x.round().to_string()).unwrap_or_else(|| "–".into())),
                    note_cell(p.note.map(|n| n.round() as i64)),
                    txt(if p.month > 0 { format!("{} V - {} D", p.month_wins, p.month - p.month_wins) } else { "–".into() }),
                    toned(v, t),
                ],
                format!("champion/{}", p.champ),
            )
        })
        .collect();
    out.tables = ms(vec![table(
        "Tous tes champions",
        "Avant 10 parties, Kairo ne tire aucune conclusion.",
        vec![col("Champion", 0.0), col("Poste", 80.0), col("Parties", 70.0), col("Victoires", 80.0), col("KDA", 64.0), col("CS/min", 70.0), col("CS à 10", 70.0), col("Note", 70.0), col("30 jours", 100.0), col("Avis", 150.0)],
        rows,
    )]);
}

fn adn(c: &Ctx, out: &mut AnData) {
    let d = bilan::dna(&c.f);
    let known: Vec<(usize, f64)> = d.iter().enumerate().filter_map(|(i, v)| v.map(|v| (i, v))).collect();
    let with = c.f.iter().filter(|x| x.opp.is_some()).count();
    if known.len() < 3 {
        out.title = ss("Ton ADN de joueur");
        out.text = ss(if c.st.todo > 0 { "Kairo lit tes parties…" } else { "Il faut au moins 5 parties détaillées avec un adversaire direct pour lire ton style." });
        return;
    }
    let (p, mixed) = bilan::profile(&d);
    out.title = ss(p.name);
    out.text = ss(format!("{}{}", p.line, if mixed { " Ton profil est mixte : un autre style est presque aussi proche." } else { "" }));
    let mut order = known.clone();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.tiles = ms(vec![
        stat(bilan::FAMILIES[order[0].0], "ta plus grande force", 1),
        stat(bilan::FAMILIES[order[order.len() - 1].0], "ton plus gros frein", 2),
        stat(with.to_string(), "parties comparées", 0),
        stat(if with >= 20 { "Bonne" } else { "Moyenne" }, "fiabilité", if with >= 20 { 1 } else { 0 }),
    ]);
    out.blocks = ms(vec![block("Tes six familles", "50 veut dire à égalité avec ton adversaire direct", known.iter().map(|(i, v)| bar(bilan::FAMILIES[*i], v / 100.0, v.round().to_string(), if *v >= 58.0 { "au-dessus de tes adversaires" } else if *v <= 42.0 { "en dessous de tes adversaires" } else { "à leur niveau" }, if *v >= 58.0 { 1 } else if *v <= 42.0 { 2 } else { 3 })).collect())]);
    out.cards = ms(vec![card("Observé", "Ce que tu fais bien", format!("{} : {} sur 100.", bilan::FAMILIES[order[0].0], order[0].1.round()), "", "", 1), card("Piège", "Ce qui peut te coûter", p.trap, "", "", 2), card("À tester", "Ton plan de jeu", p.plan, "", "", 3)]);
    out.copy = ss(format!("Mon ADN Kairo : {}. {}", p.name, known.iter().map(|(i, v)| format!("{} {}", bilan::FAMILIES[*i], v.round())).collect::<Vec<_>>().join(", ")));
    out.more_title = ss("Les 12 profils");
    out.more = ms(bilan::PROFILES.iter().map(|q| card(if q.name == p.name { "Toi" } else { "" }, q.name, q.line, "", "", if q.name == p.name { 3 } else { 4 })).collect());
}

fn stats(c: &Ctx, out: &mut AnData) {
    let all: Vec<&Fact> = c.f.iter().collect();
    out.title = ss("Tes statistiques");
    out.text = ss(format!("{} sur la Faille, depuis le {}.", plural(all.len(), "partie"), date_long(all[all.len() - 1].at)));
    out.tiles = ms(base_tiles(&all));
    let rec = |label: &str, f: &dyn Fn(&Fact) -> f64, fmt: &dyn Fn(f64) -> String| {
        let b = all.iter().max_by(|a, b| f(a).total_cmp(&f(b))).unwrap();
        row(vec![txt(label), toned(fmt(f(b)), 3), c.champ(b.champ), toned(ago(b.at), 4)], c.route(b))
    };
    let int = |v: f64| crate::text::fr(v.round() as i64);
    let mut rows = vec![
        rec("Meilleur KDA", &|x| kda(&x.me.stats), &d2),
        rec("Plus de kills", &|x| x.stat("kills"), &int),
        rec("Plus d'assists", &|x| x.stat("assists"), &int),
        rec("Plus de CS", &|x| crate::history::cs(&x.me.stats), &int),
        rec("Plus de dégâts", &|x| x.stat("totalDamageDealtToChampions"), &int),
    ];
    if all.iter().any(|x| x.stat("visionScore") > 0.0) {
        rows.push(rec("Meilleure vision", &|x| x.stat("visionScore"), &int));
    }
    if all.iter().any(|x| x.win) {
        rows.push(rec("Victoire la plus rapide", &|x| if x.win { -x.min() } else { -1e9 }, &|v| crate::text::mmss(-v * 60.0)));
    }
    let part = |a: u32, b: u32| -> Vec<&Fact> { all.iter().filter(|x| (a..b).contains(&bilan::hour(x.at))).copied().collect() };
    let mut foes: HashMap<i64, Vec<&Fact>> = HashMap::new();
    all.iter().filter_map(|x| x.opp.as_ref().map(|o| (o.champion_id, *x))).for_each(|(k, x)| foes.entry(k).or_default().push(x));
    let mut foes: Vec<_> = foes.into_iter().filter(|x| x.1.len() >= 2).collect();
    foes.sort_by(|a, b| wr(&a.1).total_cmp(&wr(&b.1)).then(b.1.len().cmp(&a.1.len())));
    let foe_bars: Vec<AnBar> = foes.iter().take(6).map(|(k, l)| group_bar(&c.name(*k), l)).collect();
    let mut blocks = vec![block("Selon le moment", "Heure de lancement de la partie", vec![group_bar("Matin, 5 h à 12 h", &part(5, 12)), group_bar("Après-midi, 12 h à 18 h", &part(12, 18)), group_bar("Soirée, 18 h à 23 h", &part(18, 23)), group_bar("Nuit, 23 h à 5 h", &[part(23, 24), part(0, 5)].concat())])];
    if !foe_bars.is_empty() {
        blocks.push(block("Tes adversaires les plus durs", "En face de toi, au moins 2 parties", foe_bars));
    }
    out.blocks = ms(blocks);
    let lanes: Vec<_> = c.f.iter().filter(|x| x.at10.is_some()).take(20).map(|x| {
        let g = |l: Option<bilan::Lane>, k: fn(bilan::Lane) -> f64| l.map(|l| toned(signed(k(l).round() as i64), good(k(l) >= 0.0))).unwrap_or_else(|| toned("–", 4));
        c.game_row(x, vec![x.opp.as_ref().map(|o| c.champ(o.champion_id)).unwrap_or_else(|| txt("–")), g(x.at10, |l| l.gold), g(x.at10, |l| l.cs), g(x.at15, |l| l.gold), g(x.at15, |l| l.cs)])
    }).collect();
    let mut tables = vec![table("Records personnels", "Clique sur un record pour ouvrir la partie.", vec![col("Record", 0.0), col("Valeur", 120.0), col("Champion", 0.0), col("Quand", 120.0)], rows)];
    if !lanes.is_empty() {
        tables.push(table("Ta voie, partie par partie", "Écart avec ton adversaire direct.", vec![col("Champion", 0.0), col("Résultat", 90.0), col("K/D/A", 90.0), col("Face à", 0.0), col("Or à 10", 76.0), col("CS à 10", 76.0), col("Or à 15", 76.0), col("CS à 15", 76.0), col("Quand", 110.0)], lanes));
    }
    out.tables = ms(tables);
}

fn duo(c: &Ctx, out: &mut AnData) {
    let fulls: Vec<Arc<Game>> = c.f.iter().filter_map(|x| x.full.clone()).collect();
    let mates: Vec<_> = played_with(fulls.iter().map(|g| &**g), &c.st.who).into_iter().filter(|m| m.ally >= 2).collect();
    out.title = ss("Avec qui tu gagnes");
    if mates.is_empty() {
        out.text = ss(if c.st.todo > 0 { "Kairo lit tes parties…" } else { "Aucun coéquipier croisé au moins deux fois dans tes parties récentes." });
        return;
    }
    let games = |puuid: &str| -> Vec<&Fact> { c.f.iter().filter(|x| x.full.as_ref().is_some_and(|g| g.find(puuid).is_some_and(|p| p.team_id == x.me.team_id))).collect() };
    let seen: Vec<&Fact> = c.f.iter().filter(|x| x.full.is_some()).collect();
    let (w, solo): (Vec<&Fact>, Vec<&Fact>) = seen.iter().partition(|x| x.friend);
    out.text = ss(format!("Un coéquipier compte comme un ami à partir de 3 parties ensemble, sur tes {} parties détaillées.", seen.len()));
    let mut list: Vec<(&crate::page_profile::Mate, Vec<&Fact>)> = mates.iter().map(|m| (m, games(&m.puuid))).filter(|x| x.1.len() >= 2).collect();
    list.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    let mut ranked: Vec<_> = list.iter().filter(|x| x.1.len() >= 3).collect();
    ranked.sort_by(|a, b| wr(&b.1).total_cmp(&wr(&a.1)));
    let mut tiles = vec![stat(if w.is_empty() { "–".into() } else { pct0(wr(&w)) }, format!("avec un ami ({})", plural(w.len(), "partie")), if w.is_empty() { 4 } else { good(wr(&w) >= 0.5) }), stat(if solo.is_empty() { "–".into() } else { pct0(wr(&solo)) }, format!("seul ({})", plural(solo.len(), "partie")), if solo.is_empty() { 4 } else { good(wr(&solo) >= 0.5) })];
    if let Some((m, l)) = ranked.first() {
        tiles.push(stat(m.name.split('#').next().unwrap_or_default(), format!("meilleur duo, {}", pct0(wr(l))), 1));
    }
    if let Some((m, l)) = ranked.last().filter(|x| wr(&x.1) < wr(&ranked[0].1)) {
        tiles.push(stat(m.name.split('#').next().unwrap_or_default(), format!("duo le moins bon, {}", pct0(wr(l))), 2));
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
    out.tables = ms(vec![table("Tes coéquipiers", "La synergie compare vos victoires ensemble à ta moyenne.", vec![col("Joueur", 0.0), col("Ensemble", 90.0), col("Victoires", 90.0), col("Bilan", 110.0), col("Synergie", 90.0), col("Poste", 80.0), col("Dernier champion", 170.0), col("Vu", 110.0)], rows)]);
}

fn pool_for(c: &[Fact]) -> (Vec<bilan::Pool>, String) {
    let role = bilan::main_role(c);
    let l: Vec<Fact> = c.iter().filter(|x| x.role == role).cloned().collect();
    (bilan::pool(&l, now_ms()).into_iter().take(8).collect(), role)
}

fn contres(c: &Ctx, out: &mut AnData) {
    let (pool, role) = pool_for(&c.f);
    let foe = c.st.foe;
    let mut champs: Vec<(i64, String)> = c.d.champs.iter().map(|(k, v)| (*k, v.name.clone())).collect();
    champs.sort_by_key(|x| crate::text::fold(&x.1));
    out.pick_label = ss(if foe == 0 { "Choisis l'adversaire".into() } else { c.name(foe) });
    out.pick = ms(champs.iter().map(|(k, n)| opt(format!("an-foe:{k}"), n, *k == foe)).collect());
    out.title = ss("Qui prendre contre lui ?");
    out.text = ss(format!("Choisis le champion adverse : Kairo classe ceux que tu joues déjà en {}, avec les résultats de tous les joueurs et les tiens.", role_name(&role)));
    if foe == 0 {
        return;
    }
    let mut rows: Vec<(f64, crate::TRow, AnCard)> = pool
        .iter()
        .filter(|p| p.champ != foe)
        .map(|p| {
            let mine: Vec<&Fact> = c.f.iter().filter(|x| x.champ == p.champ && x.opp.as_ref().is_some_and(|o| o.champion_id == foe)).collect();
            let v = c.st.versus.get(&(p.champ, foe)).filter(|v| v.0 > 0).map(|v| (v.1 as f64 / v.0 as f64, v.0));
            let s = v.map(|v| v.0).unwrap_or(0.48) + ((p.wins as f64 + 5.0) / (p.games as f64 + 10.0) - 0.5) * 0.4;
            let mut k = card("", c.name(p.champ), v.map(|v| format!("{} de victoires contre {} chez tous les joueurs.", pct0(v.0), c.name(foe))).unwrap_or_else(|| "Trop peu de parties de ce duel pour conclure.".into()), format!("Toi : {} de victoires sur {}.", pct0(p.wr()), plural(p.games, "partie")), "", 3);
            k.icon = ss(img_champ(c.d, p.champ));
            k.route = ss(format!("matchups/{}/{}/{foe}", p.champ, match role.as_str() { "middle" => "mid", "bottom" => "adc", "utility" => "support", r => r }));
            let r = row(vec![c.champ(p.champ), v.map(|v| toned(pct0(v.0), good(v.0 >= 0.5))).unwrap_or_else(|| toned("–", 4)), txt(v.map(|v| crate::text::fr(v.1)).unwrap_or_else(|| "–".into())), toned(pct0(p.wr()), good(p.wr() >= 0.5)), txt(p.games.to_string()), txt(if mine.is_empty() { "jamais joué".into() } else { vd(&mine) })], k.route.as_str());
            (s, r, k)
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    if c.st.asked != foe || pool.iter().any(|p| p.champ != foe && !c.st.versus.contains_key(&(p.champ, foe))) {
        out.busy = ss("Recherche des résultats de chaque duel…");
    } else {
        out.cards = ms(rows.iter().take(3).enumerate().map(|(i, x)| AnCard { tag: ss(["Premier choix", "Deuxième choix", "Troisième choix"][i]), ..x.2.clone() }).collect());
    }
    out.tables = ms(vec![table("Ton pool contre ce champion", "", vec![col("Ton champion", 0.0), col("Contre lui", 110.0), col("Parties", 100.0), col("Tes victoires", 110.0), col("Tes parties", 100.0), col("Vos duels", 130.0)], rows.into_iter().map(|x| x.1).collect())]);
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
        let args = json!({"my_champion": key(p.champ), "opponent_champion": key(foe), "position": pos, "lang": "fr_FR"});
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
    } else if key == "an-copy" {
        let t = a.data().get_an().copy.to_string();
        crate::page_profile::copy_text(a, &t, "Ton ADN");
        return true;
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
