use crate::lang::Tr;
use crate::build_data::*;
use crate::history::{cs, kda, win, Game};
use crate::jungle;
use crate::lol::*;
use crate::net;
use crate::opgg::*;
use crate::page_profile::{col, iconed, row, sort_col, toned, txt};
use crate::store::{self, save_settings, settings};
use crate::text::*;
use crate::{good, ms, on_ui, opt, spawn, ss, stat, App};
use crate::{BuildsData, Cell, ChampionsData, Chip, CounterCell, DmgBar, GridChamp, IOpt, IOptRow, ItemStep, ItemsPlain, JungleData, JungleStep, LiveData, LiveTile, Opt, PlayerCard, RuneCell, RuneSlot, RuneTree, SkillCell, SkillRow, SkillVariant, Stat, TierData};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

pub fn fav_champs() -> Vec<i64> {
    store::load("rw-fav-champs").unwrap_or_default()
}

pub fn toggle_fav(id: i64) {
    let mut f = fav_champs();
    if f.contains(&id) {
        f.retain(|x| *x != id);
    } else {
        f.insert(0, id);
    }
    store::save("rw-fav-champs", &f);
}

#[derive(Default)]
pub struct TierState {
    pub rows: Option<Vec<MetaRow>>,
    pub err: String,
    pub pos: String,
    pub q: String,
    pub fav_only: bool,
    pub sort: String,
    pub desc: bool,
    pub tab: String,
    pub trick: i64,
    pub region: String,
    pub rank: String,
    pub ranked: Option<(Vec<MetaRow>, usize)>,
    pub rank_err: String,
}

pub fn rerender_tier(a: &mut App) {
    if a.data().get_view() == "tierlist" {
        render_tier(a);
    }
}

const TIER_RANK: &str = "rw-tier-rank";

fn tier_rank() -> String {
    let kept = store::get(TIER_RANK).unwrap_or_else(|| settings().rank_filter);
    if RANK_FILTERS.iter().any(|x| x.0 == kept) { kept } else { LIST_RANK.into() }
}

fn load_rank(a: &mut App) {
    a.tier.ranked = None;
    a.tier.rank_err.clear();
    render_tier(a);
    let Some(d) = a.d.clone().filter(|_| a.tier.rank != LIST_RANK) else { return };
    let (gen, rank) = (a.gen, a.tier.rank.clone());
    spawn(async move {
        let r = meta_by_rank(&d, &rank).await;
        on_ui(move |a| {
            if a.gen != gen || a.tier.rank != rank {
                return;
            }
            match r {
                Ok(x) => a.tier.ranked = Some(x),
                Err(e) => a.tier.rank_err = crate::text::friendly_error(&e),
            }
            rerender_tier(a);
        });
    });
}

pub fn open_tier(a: &mut App) {
    a.tier = TierState { pos: "all".into(), sort: "tier".into(), tab: "champions".into(), region: "euw".into(), rank: tier_rank(), ..Default::default() };
    a.data().set_tier_q(ss(""));
    a.data().set_tier(TierData { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let r: Result<_, String> = async {
            let d = ddragon().await?;
            let rows = meta(&d).await?;
            Ok((d, rows))
        }
        .await;
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match r {
                Ok((d, rows)) => {
                    a.d = Some(d);
                    a.tier.rows = Some(rows);
                    load_rank(a);
                }
                Err(e) => a.data().set_tier(TierData { error: ss(crate::text::friendly_error(&e)), ..Default::default() }),
            }
        });
    });
}

fn tier_cell(t: i64) -> Cell {
    let mut c = txt(tier_label(t));
    c.kind = 1;
    c.tone = t.clamp(1, 4) as i32;
    c
}

fn feed(model: std::rc::Rc<slint::VecModel<crate::TRow>>, mut part: Vec<crate::TRow>) {
    if part.is_empty() {
        return;
    }
    slint::Timer::single_shot(std::time::Duration::from_millis(16), move || {
        let rest = part.split_off(part.len().min(60));
        model.extend(part);
        feed(model, rest);
    });
}

fn render_tier(a: &mut App) {
    let Some(d) = a.d.clone() else { return };
    let st = &a.tier;
    let Some(rows) = &st.rows else { return };
    let tabs: Vec<Opt> = crate::meta_tabs::TABS.iter().map(|(k, l)| opt(format!("ttab:{k}"), l, st.tab == *k)).collect();
    let mut roles: Vec<Opt> = vec![opt("tpos:all", tr!("Tous", "All"), st.pos == "all")];
    for (k, l) in POS_LABEL {
        let mut o = opt(format!("tpos:{k}"), l, st.pos == k);
        o.icon = ss(img_role(k));
        roles.push(o);
    }
    if st.tab != "champions" {
        let o = crate::meta_tabs::render(a, &st.tab, rows, &st.pos, st.trick, &st.region);
        let empty = !o.loading && o.rows.is_empty();
        a.data().set_tier(TierData {
            tabs: ms(tabs),
            tab: ss(&a.tier.tab),
            roles: ms(roles),
            busy: o.loading,
            note: ss(o.note),
            cols: ms(o.cols),
            rows: ms(o.rows),
            champ_opts: ms(o.champ_opts),
            champ_label: ss(o.champ_label),
            region_opts: ms(o.region_opts),
            empty_title: ss(if empty { tr!("Rien à montrer", "Nothing to show") } else { "" }),
            empty_text: ss(if empty { tr!("OP.GG n'a pas renvoyé de données pour ce choix.", "OP.GG returned no data for this selection.") } else { "" }),
            ..Default::default()
        });
        return;
    }
    let ranks: Vec<Opt> = RANK_FILTERS.iter().map(|(k, l)| opt(format!("trank:{k}"), l, st.rank == *k)).collect();
    let listed = st.rank == LIST_RANK;
    let rank_name = RANK_FILTERS.iter().find(|x| x.0 == st.rank).map(|x| x.1.get()).unwrap_or_default();
    let (rows, missing) = match &st.ranked {
        _ if listed => (rows, 0),
        Some((r, missing)) => (r, *missing),
        None => {
            let failed = !st.rank_err.is_empty();
            a.data().set_tier(TierData {
                busy: !failed,
                tabs: ms(tabs),
                tab: ss("champions"),
                roles: ms(roles),
                ranks: ms(ranks),
                fav: ms(vec![opt("tfav", tr!("Favoris", "Favorites"), st.fav_only)]),
                note: ss(if failed { "" } else { tr!("Lecture des chiffres de ce rang, champion par champion. Quelques secondes la première fois.", "Reading the numbers for this rank, champion by champion. A few seconds the first time.") }),
                empty_title: ss(if failed { tr!("OP.GG ne répond pas", "OP.GG isn't responding") } else { "" }),
                empty_text: ss(if failed { tf!("{} Clique de nouveau sur {rank_name} pour réessayer.", "{} Click {rank_name} again to retry.", st.rank_err) } else { String::new() }),
                ..Default::default()
            });
            return;
        }
    };
    let rate = |x: f64| if listed { pct1(x) } else { pct0(x) };
    let mut note = if listed { String::new() } else { tr!("Pour ce rang, OP.GG arrondit les winrates au point près.", "For this rank, OP.GG rounds win rates to the nearest point.").to_string() };
    if missing > 0 {
        note += &tf!(" Champions sans réponse : {missing}.", " Champions with no answer: {missing}.");
    }
    let favs = fav_champs();
    let q = fold(st.q.trim());
    let mut list: Vec<&MetaRow> = rows.iter().filter(|r| (!st.fav_only || favs.contains(&r.champ)) && (st.pos == "all" || r.position == st.pos) && fold(&r.name).contains(&q)).collect();
    list.sort_by(|x, y| {
        let c = match st.sort.as_str() {
            "tier" => x.tier.cmp(&y.tier).then(x.rank.cmp(&y.rank)),
            "winRate" => x.win_rate.total_cmp(&y.win_rate),
            "pickRate" => x.pick_rate.total_cmp(&y.pick_rate),
            "banRate" => x.ban_rate.total_cmp(&y.ban_rate),
            "play" => x.play.cmp(&y.play),
            _ => x.kda.total_cmp(&y.kda),
        };
        if st.desc {
            c.reverse()
        } else {
            c
        }
    });
    let moves = list.iter().filter(|r| r.rank_prev != 0 && r.rank_prev != r.rank).count() * 5 > list.len();
    let th = |k: &str, l: &str, px: f32| sort_col(l, px, format!("tsort:{k}"), st.sort == k, st.desc);
    let mut cols = vec![col("#", 44.0), col(tr!("Rôle", "Role"), 110.0), col("Champion", 0.0), th("tier", "Tier", 80.0), th("winRate", tr!("Winrate", "Win rate"), 90.0), th("pickRate", "Pick", 80.0), th("banRate", "Ban", 80.0), th("kda", "KDA", 70.0), th("play", tr!("Parties", "Games"), 100.0)];
    if moves {
        cols.push(col(tr!("Évolution", "Trend"), 90.0));
    }
    let mut out: Vec<crate::TRow> = list
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let name = d.champs.get(&r.champ).map(|c| c.name.clone()).unwrap_or_else(|| r.name.clone());
            let mut role = txt(pos_label(&r.position));
            role.kind = 4;
            role.icon = ss(img_role(&r.position));
            let mut star = txt("");
            star.kind = 3;
            star.on = favs.contains(&r.champ);
            star.key = ss(format!("fav:{}", r.champ));
            let delta = if r.rank_prev != 0 { r.rank_prev - r.rank } else { 0 };
            let mut cells = vec![toned((i + 1).to_string(), 4), role, iconed(name, img_champ(&d, r.champ)), tier_cell(r.tier), toned(rate(r.win_rate), if !listed && r.win_rate == 0.5 { 0 } else { good(r.win_rate >= 0.5) }), txt(pct0(r.pick_rate)), txt(pct0(r.ban_rate)), txt(d2(r.kda)), txt(fr(r.play))];
            cells.insert(3, star);
            if moves {
                cells.push(if delta != 0 {
                    let mut c = toned(delta.abs().to_string(), if delta > 0 { 1 } else { 2 });
                    c.kind = 6;
                    c
                } else {
                    toned("–", 4)
                });
            }
            let route = if r.champ != 0 { format!("champion/{}/{}", r.champ, r.position) } else { String::new() };
            row(cells, route)
        })
        .collect();
    cols.insert(3, col("", 42.0));
    let empty_title = if !list.is_empty() {
        ""
    } else if st.fav_only && favs.is_empty() {
        tr!("Aucun favori", "No favorites")
    } else {
        tr!("Aucun champion", "No champions")
    };
    let empty_text = if st.fav_only && favs.is_empty() { tr!("Clique sur l'étoile d'un champion pour le retrouver ici et dans la recherche.", "Click a champion's star to find it here and in the search.") } else { tr!("Change de rôle ou de recherche.", "Change the role or the search.") };
    let fav_label = if favs.is_empty() { tr!("Favoris", "Favorites").to_string() } else { tf!("Favoris ({})", "Favorites ({})", favs.len()) };
    let was = a.data().get_tier();
    let rest = if was.loading || was.busy { out.split_off(out.len().min(30)) } else { vec![] };
    let model = std::rc::Rc::new(slint::VecModel::from(out));
    feed(model.clone(), rest);
    a.data().set_tier(TierData {
        loading: false,
        error: ss(""),
        q_opts: ms(vec![]),
        fav: ms(vec![opt("tfav", fav_label, st.fav_only)]),
        ranks: ms(ranks),
        note: ss(note),
        roles: ms(roles),
        cols: ms(cols),
        rows: slint::ModelRc::from(model),
        empty_title: ss(empty_title),
        empty_text: ss(empty_text),
        tabs: ms(tabs),
        tab: ss("champions"),
        ..Default::default()
    });
}

const CLASSES: [(&str, Tr); 7] = [("", Tr("Tous", "All")), ("Assassin", Tr("Assassins", "Assassins")), ("Fighter", Tr("Combattants", "Fighters")), ("Mage", Tr("Mages", "Mages")), ("Marksman", Tr("Tireurs", "Marksmen")), ("Support", Tr("Supports", "Supports")), ("Tank", Tr("Tanks", "Tanks"))];

#[derive(Default)]
pub struct ChampsState {
    pub games: Option<Vec<Game>>,
    pub q: String,
    pub cls: String,
    pub lane: String,
    pub lanes: HashMap<i64, Vec<String>>,
    pub played: bool,
    pub sort: String,
    pub desc: bool,
}

#[derive(Clone, Default)]
struct CRow {
    id: i64,
    name: String,
    g: f64,
    w: f64,
    k: f64,
    cs: f64,
    last: i64,
}

pub fn open_champs(a: &mut App) {
    a.champs = ChampsState { played: true, sort: "g".into(), desc: true, ..Default::default() };
    a.data().set_champ_q(ss(""));
    a.data().set_champions(ChampionsData { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let d = ddragon().await;
        on_ui(move |a| {
            let fail = d.as_ref().err().map(|e| crate::text::friendly_error(e));
            a.d = d.ok().or(a.d.take());
            if a.gen != gen {
                return;
            }
            match fail {
                Some(e) if a.d.is_none() => a.data().set_champions(ChampionsData { text: ss(e), ..Default::default() }),
                _ => render_champs(a),
            }
        });
        if let Ok((d, rows)) = async { let d = ddragon().await?; meta(&d).await.map(|r| (d, r)) }.await {
            let mut lanes: HashMap<i64, Vec<String>> = HashMap::new();
            rows.iter().for_each(|r| lanes.entry(r.champ).or_default().push(r.position.clone()));
            on_ui(move |a| {
                a.d.get_or_insert(d);
                if a.gen == gen {
                    a.champs.lanes = lanes;
                    render_champs(a);
                }
            });
        }
        let games: Vec<Game> = match me().await {
            Ok(s) => history(&s.puuid, 100).await.unwrap_or_default().into_iter().filter(|g| !crate::history::is_remake(g)).collect(),
            Err(_) => vec![],
        };
        on_ui(move |a| {
            if a.gen == gen {
                a.champs.games = Some(games);
                render_champs(a);
            }
        });
    });
}

fn render_champs(a: &mut App) {
    let Some(d) = a.d.clone() else { return };
    let st = &a.champs;
    let mut stats: HashMap<i64, CRow> = HashMap::new();
    for g in st.games.iter().flatten() {
        let p = g.me();
        let r = stats.entry(p.champion_id).or_insert_with(|| CRow { id: p.champion_id, name: d.champs.get(&p.champion_id).map(|c| c.name.clone()).unwrap_or_else(|| "?".into()), ..Default::default() });
        r.g += 1.0;
        r.w += if win(p) { 1.0 } else { 0.0 };
        r.k += kda(&p.stats);
        r.cs += cs(&p.stats) / (g.game_duration as f64 / 60.0).max(0.01);
        r.last = r.last.max(g.game_creation);
    }
    let show_played = st.played && !stats.is_empty();
    let q = fold(st.q.trim());
    let mut rows: Vec<CRow> = d
        .champs
        .iter()
        .map(|(id, c)| stats.get(id).cloned().unwrap_or(CRow { id: *id, name: c.name.clone(), ..Default::default() }))
        .filter(|r| (!show_played || r.g > 0.0) && (st.lane.is_empty() || st.lanes.get(&r.id).is_some_and(|l| l.contains(&st.lane))) && (st.cls.is_empty() || d.champs[&r.id].tags.contains(&st.cls)) && fold(&r.name).contains(&q))
        .collect();
    if show_played {
        rows.sort_by(|x, y| {
            let val = |r: &CRow| match st.sort.as_str() {
                "wr" => r.w / r.g.max(1.0),
                "k" => r.k / r.g.max(1.0),
                "cs" => r.cs / r.g.max(1.0),
                "last" => r.last as f64,
                _ => r.g,
            };
            let c = if st.sort == "name" { fold(&x.name).cmp(&fold(&y.name)) } else { val(x).total_cmp(&val(y)) };
            if st.desc {
                c.reverse()
            } else {
                c
            }
        });
    } else {
        rows.sort_by_key(|r| fold(&r.name));
    }
    let th = |k: &str, l: &str, px: f32| sort_col(l, px, format!("csort:{k}"), st.sort == k, st.desc);
    let cols = vec![col("#", 44.0), th("name", "Champion", 0.0), col(tr!("Classe", "Class"), 120.0), th("g", tr!("Parties", "Games"), 100.0), th("wr", tr!("Winrate", "Win rate"), 90.0), th("k", "KDA", 80.0), th("cs", "CS/min", 80.0), th("last", tr!("Dernière", "Last"), 130.0)];
    let maxg = rows.iter().map(|r| r.g).fold(1.0, f64::max);
    let trows = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let class = CLASSES.iter().find(|(k, _)| Some(*k) == d.champs[&r.id].tags.first().map(String::as_str)).map(|x| x.1.get()).unwrap_or("");
            let mut g = txt((r.g as i64).to_string());
            g.bar = (r.g / maxg) as f32;
            row(
                vec![toned((i + 1).to_string(), 4), iconed(&r.name, img_champ(&d, r.id)), toned(class, 4), g, toned(pct0(r.w / r.g.max(1.0)), good(r.w / r.g.max(1.0) >= 0.5)), txt(d2(r.k / r.g.max(1.0))), txt(d1(r.cs / r.g.max(1.0))), toned(ago(r.last), 4)],
                format!("champion/{}", r.id),
            )
        })
        .collect();
    let grid = rows
        .iter()
        .map(|r| GridChamp { icon: ss(img_champ(&d, r.id)), name: ss(&r.name), sub: ss(if r.g > 0.0 { tf!("{} sur {} parties", "{} of {} games", pct0(r.w / r.g), r.g) } else { String::new() }), route: ss(format!("champion/{}", r.id)) })
        .collect();
    let text = match &st.games {
        None => tr!("Analyse de tes 100 dernières parties…", "Analyzing your last 100 games…").to_string(),
        Some(g) if !g.is_empty() => tf!("Tes stats sur {}. Clique sur un champion pour voir et importer son build.", "Your stats over {}. Click a champion to see and import its build.", if g.len() == 1 { tr!("ta dernière partie", "your last game").to_string() } else { tf!("tes {} dernières parties", "your last {} games", g.len()) }),
        _ => tr!("Clique sur un champion pour voir son build méta. Lance le client League pour ajouter tes stats personnelles.", "Click a champion to see its meta build. Start the League client to add your personal stats.").to_string(),
    };
    a.data().set_champions(ChampionsData {
        loading: false,
        text: ss(text),
        lanes: ms(std::iter::once(opt("clane:", tr!("Toutes", "All"), st.lane.is_empty()))
            .chain([("top", "Top"), ("jungle", "Jungle"), ("mid", "Mid"), ("adc", "ADC"), ("support", "Support")].iter().map(|(k, l)| {
                let mut o = opt(format!("clane:{k}"), l, st.lane == *k);
                o.icon = ss(img_role(k));
                o
            }))
            .collect()),
        class_label: ss(CLASSES.iter().find(|c| c.0 == st.cls && !c.0.is_empty()).map(|c| c.1.get()).unwrap_or(tr!("Toutes les classes", "All classes"))),
        classes: ms(CLASSES.iter().map(|(k, l)| opt(format!("ccls:{k}"), l, st.cls == *k)).collect()),
        played: ms(if stats.is_empty() { vec![] } else { vec![opt("cplayed:1", tr!("Joués", "Played"), st.played), opt("cplayed:0", tr!("Tous", "All"), !st.played)] }),
        show_table: show_played,
        cols: ms(cols),
        rows: ms(trows),
        grid: ms(grid),
    });
}

#[derive(Default)]
pub struct BuildsState {
    pub champ: i64,
    pub role: String,
    pub src: String,
    pub mode: String,
    pub rank: String,
    pub b: Option<Build>,
    pub loaded: bool,
    pub msg: String,
    pub sb: usize,
    pub compact: bool,
    pub jteam: String,
    pub jstart: String,
    pub gen: u64,
    pub tab: String,
    pub region: String,
    pub armed: i64,
}

pub fn open_builds(a: &mut App, champ: i64, role: String, compact: bool, mode: &str) {
    let role = opgg_pos(&role).map(String::from).unwrap_or_else(|| if pos_label(&role).is_empty() { String::new() } else { role.clone() });
    a.builds = BuildsState { champ, role, src: "opgg".into(), mode: mode.into(), rank: settings().rank_filter, compact, jteam: "blue".into(), jstart: if settings().jungle_route == "blue" { "blue".into() } else { "red".into() }, ..Default::default() };
    load_builds(a);
}

pub fn load_builds(a: &mut App) {
    if let Some(id) = crate::mes_builds::id_of(&a.builds.src) {
        if !crate::mes_builds::get(id).is_some_and(|s| s.aram == (a.builds.mode == "aram")) {
            a.builds.src = "opgg".into();
        }
    }
    a.builds.gen += 1;
    a.builds.loaded = false;
    a.builds.msg.clear();
    a.builds.sb = 0;
    render_builds(a);
    let gen = (a.gen, a.builds.gen);
    let (champ, src, mode, role, rank) = (a.builds.champ, a.builds.src.clone(), a.builds.mode.clone(), a.builds.role.clone(), a.builds.rank.clone());
    spawn(async move {
        let Ok(d) = ddragon().await else {
            on_ui(move |a| {
                if (a.gen, a.builds.gen) == gen {
                    a.builds.b = None;
                    a.builds.loaded = true;
                    a.data().set_builds(BuildsData { none: true, compact: a.builds.compact, ctab: ss("build"), ..Default::default() });
                }
            });
            return;
        };
        let map = if mode == "aram" { 12 } else { 11 };
        let (b, picked_role): (Result<Option<Build>, String>, Option<String>) = match src.as_str() {
            "opgg" if mode == "aram" => (opgg_build(&d, champ, Some("mid"), "aram", "all").await, None),
            "opgg" => {
                let p = if role.is_empty() { main_position(&d, champ).await.ok() } else { Some(role.clone()) };
                (opgg_build(&d, champ, p.as_deref(), "ranked", &rank).await, p)
            }
            "otp" if mode == "aram" => (Ok(None), None),
            "otp" => {
                let p = if role.is_empty() { main_position(&d, champ).await.ok() } else { Some(role.clone()) };
                (Ok(crate::otp::build(&d, champ, p.as_deref().unwrap_or_default()).await), p)
            }
            "toi" => (my_build(&d, champ, map).await, None),
            s if s.starts_with("perso:") => (Ok(crate::mes_builds::id_of(s).and_then(crate::mes_builds::get).map(|s| crate::mes_builds::build(&s))), None),
            _ => {
                let pos = if mode == "aram" { "NONE" } else { riot_pos(&role) };
                (Ok(riot_build(champ, pos, map).await), None)
            }
        };
        on_ui(move |a| {
            if (a.gen, a.builds.gen) != gen {
                return;
            }
            a.d = Some(d);
            if let Some(p) = picked_role {
                if a.builds.role.is_empty() {
                    a.builds.role = p;
                }
            }
            match b {
                Ok(Some(x)) => {
                    if !x.players.is_empty() {
                        a.builds.msg = tf!("Rune principale seulement, pas importée. Joueurs : {}", "Keystone only, not imported. Players: {}", x.players.join(", "));
                    }
                    a.builds.b = Some(x);
                    a.builds.loaded = true;
                    render_builds(a);
                }
                _ => match a.builds.src.as_str() {
                    "otp" => {
                        a.builds.src = "opgg".into();
                        load_builds(a);
                        a.builds.msg = tr!("Pas assez de parties de spécialistes trouvées : voici la méta OP.GG.", "Not enough specialist games found: here is the OP.GG meta.").into();
                    }
                    "opgg" => {
                        a.builds.src = "toi".into();
                        load_builds(a);
                    }
                    "toi" => {
                        a.builds.src = "riot".into();
                        load_builds(a);
                    }
                    _ => {
                        a.builds.b = None;
                        a.builds.loaded = true;
                        render_builds(a);
                    }
                },
            }
        });
    });
}

fn riot_pos(r: &str) -> &'static str {
    match r {
        "top" => "TOP",
        "jungle" => "JUNGLE",
        "mid" => "MIDDLE",
        "adc" => "BOTTOM",
        "support" => "UTILITY",
        _ => "NONE",
    }
}

fn steps(d: &DD, ids: &[i64], arrows: bool) -> slint::ModelRc<ItemStep> {
    ms(ids.iter().enumerate().map(|(i, id)| ItemStep { icon: ss(img_item(d, *id)), arrow: arrows && i > 0, name: ss(d.items.get(id).map(|x| x.name.clone()).unwrap_or_default()) }).collect())
}

fn iopt_rows(d: &DD, label: &str, opts: &[&Opt2], arrows: bool) -> IOptRow {
    let list: Vec<IOpt> = opts.iter().enumerate().map(|(i, o)| IOpt { items: steps(d, &o.ids, arrows), win: ss(pct1(o.win)), tone: good(o.win >= 0.5), pick: ss(tf!("{} des parties", "{} of games", pct1(o.pick))), best: i == 0 }).collect();
    let chunks: Vec<slint::ModelRc<IOpt>> = list.chunks(2).map(|c| ms(c.to_vec())).collect();
    IOptRow { label: ss(label), rows: ms(chunks) }
}

type Opt2 = crate::opgg::Opt;

fn chip(text: impl AsRef<str>, tone: i32) -> Chip {
    Chip { text: ss(text), tone, pill: false }
}

fn jungle_data(a: &App, d: &DD) -> JungleData {
    let st = &a.builds;
    let r = jungle::route(&st.jteam, &st.jstart);
    let last = r.steps.len() - 1;
    let mut path = String::new();
    for (i, s) in r.steps.iter().enumerate() {
        let (x, y) = jungle::pt(s.1);
        path += &format!("{}{x:.1} {y:.1} ", if i == 0 { "M" } else { "L" });
    }
    let leash = if (st.jteam == "blue") == (st.jstart == "red") { "bot" } else { "top" };
    JungleData {
        show: true,
        teams: ms(vec![opt("jteam:blue", tr!("Équipe bleue", "Blue side"), st.jteam == "blue"), opt("jteam:red", tr!("Équipe rouge", "Red side"), st.jteam == "red")]),
        starts: ms(vec![opt("jstart:red", tr!("Départ rouge", "Red start"), st.jstart == "red"), opt("jstart:blue", tr!("Départ bleu", "Blue start"), st.jstart == "blue")]),
        map: ss(format!("https://ddragon.leagueoflegends.com/cdn/{}/img/map/map11.png", d.v)),
        path: ss(path),
        steps: ms(r
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let (x, y) = jungle::pt(s.1);
                JungleStep {
                    n: ss(if i == last { "C".to_string() } else { (i + 1).to_string() }),
                    name: ss(s.0),
                    note: ss(if i == 0 {
                        tr!("apparition 1:30", "spawns at 1:30")
                    } else if i == last {
                        tr!("apparition 3:30", "spawns at 3:30")
                    } else {
                        ""
                    }),
                    x: x as f32,
                    y: y as f32,
                    crab: i == last,
                }
            })
            .collect()),
        text: ss(tf!("Full clear classique qui finit côté {} : prépare ton premier gank {}, puis prends le crabe de cette rivière. Le départ {} demande en général un leash de ta lane {leash}.", "Standard full clear ending {} side: set up your first gank {}, then take the scuttle in that river. The {} start usually needs a leash from your {leash} lane.",
            r.side,
            if r.side == "top" { tr!("sur le top ou le mid", "top or mid") } else { tr!("sur le bot ou le mid", "bot or mid") },
            if st.jstart == "red" { tr!("rouge", "red") } else { tr!("bleu", "blue") },
        )),
    }
}

pub fn render_builds(a: &mut App) {
    let Some(d) = a.d.clone() else { return };
    let cfg = settings();
    let st = &a.builds;
    let c = d.champs.get(&st.champ);
    let aram = st.mode == "aram";
    let o = st.b.as_ref().and_then(|b| b.extra.as_deref());
    let mut roles = vec![];
    let perso = crate::mes_builds::id_of(&st.src).and_then(crate::mes_builds::get);
    if st.src != "toi" && perso.is_none() && !aram {
        for (k, l) in POS_LABEL {
            let mut x = opt(format!("brole:{k}"), l, st.role == k);
            x.icon = ss(img_role(k));
            roles.push(x);
        }
    }
    let mut sources = vec![opt("bsrc:opgg", tr!("Méta OP.GG", "OP.GG meta"), st.src == "opgg"), opt("bsrc:toi", tr!("Tes parties", "Your games"), st.src == "toi"), opt("bsrc:riot", tr!("Reco Riot", "Riot picks"), st.src == "riot")];
    if !aram {
        sources.insert(1, opt("bsrc:otp", tr!("Spécialistes", "Specialists"), st.src == "otp"));
    }
    let ranks = if st.src == "opgg" && !aram { RANK_FILTERS.iter().map(|(k, l)| opt(format!("brank:{k}"), l, st.rank == *k)).collect() } else { vec![] };
    let (saved_opts, saved_label) = crate::mes_builds::choices(st.champ, aram, &st.src);
    let mut data = BuildsData {
        loading: !st.loaded,
        none: st.loaded && st.b.is_none(),
        compact: st.compact,
        champ: ss(img_champ(&d, st.champ)),
        name: ss(c.map(|x| x.name.clone()).unwrap_or_default()),
        tags: ss(c.map(|x| x.tags.join(", ")).unwrap_or_default()),
        splash: ss(c.map(|x| img_splash(&x.id)).unwrap_or_default()),
        route: ss(format!("champion/{}/{}", st.champ, st.role)),
        sources: ms(sources),
        modes: ms(vec![opt("bmode:ranked", tr!("Faille", "Rift"), !aram), opt("bmode:aram", "ARAM", aram)]),
        roles: ms(roles),
        ranks: ms(ranks),
        msg: ss(&st.msg),
        can_apply: st.b.is_some(),
        can_save: st.b.is_some() && perso.is_none(),
        saved_opts: ms(saved_opts),
        saved_label: ss(saved_label),
        auto_runes: cfg.auto_runes,
        auto_spells: cfg.auto_spells,
        auto_items: cfg.auto_items,
        ..Default::default()
    };
    if let Some(x) = o {
        data.has_stats = !st.compact;
        data.tier = ss(tier_label(x.tier));
        data.tier_tone = x.tier.min(3) as i32;
        data.stats = ms(vec![stat(pct1(x.win_rate), tr!("Winrate", "Win rate"), good(x.win_rate >= 0.5)), stat(pct1(x.pick_rate), "Pick", 0), stat(pct1(x.ban_rate), "Ban", 0), stat(fr(st.b.as_ref().map(|b| b.games).unwrap_or(0)), tr!("Parties", "Games"), 0)]);
    }
    if let Some(b) = &st.b {
        data.rune_chips = ms(if let Some(x) = o {
            vec![chip(tf!("{} victoires", "{} wins", pct1(x.rune_win)), good(x.rune_win >= 0.5)), chip(tf!("{} des joueurs", "{} of players", pct1(x.rune_pick)), 4), chip(tf!("{} parties", "{} games", fr(x.rune_play)), 4)]
        } else if b.games > 0 {
            let w = b.wins as f64 / b.games as f64;
            let mut v = vec![chip(tf!("{} victoires", "{} wins", pct0(w)), good(w >= 0.5))];
            if b.source == "otp" {
                v.extend([chip(tf!("{} parties classées, {} spécialistes", "{} ranked games, {} specialists", b.games, b.players.len()), 4)]);
            } else {
                v.push(chip(tf!("{} de tes parties", "{} of your games", b.games), 4));
            }
            v
        } else if let Some(s) = &perso {
            vec![chip(crate::mes_builds::origin_line(s), 4)]
        } else {
            vec![chip(tr!("Recommandation Riot", "Riot recommendation"), 4)]
        });
        data.page_name = ss(page_name(&d, st.champ, b, &st.role, aram));
        let mut trees = vec![];
        for (i, sid) in [b.primary, b.sub].iter().enumerate() {
            let Some(style) = d.styles.iter().find(|s| s.rune.id == *sid) else { continue };
            let slots = style
                .slots
                .iter()
                .skip(if i > 0 { 1 } else { 0 })
                .enumerate()
                .map(|(k, sl)| RuneSlot { keys: k == 0 && i == 0, runes: ms(sl.iter().map(|r| RuneCell { icon: ss(if b.perks.contains(&r.id) { img_rune(&d, r.id) } else { format!("gray:{}", img_rune(&d, r.id)) }), on: b.perks.contains(&r.id), name: ss(&r.name) }).collect()) })
                .collect();
            trees.push(RuneTree { icon: ss(img_rune(&d, *sid)), name: ss(&style.rune.name), slots: ms(slots) });
        }
        data.trees = ms(trees);
        data.shards = ms(if b.perks.len() >= 9 { b.perks[6..9].iter().map(|id| ss(img_rune(&d, *id))).collect() } else { vec![] });
        data.spells = ms(b.spells.iter().map(|s| ss(img_spell(&d, *s))).collect());
        data.spell_chips = ms(match o {
            Some(x) if x.spell_play > 0 => vec![chip(tf!("{} victoires", "{} wins", pct1(x.spell_win)), good(x.spell_win >= 0.5)), chip(tf!("{} des joueurs", "{} of players", pct1(x.spell_pick)), 4)],
            _ => vec![],
        });
        if let Some(x) = o {
            let mut rows = vec![];
            if let Some(v) = &x.start_opt {
                rows.push(iopt_rows(&d, tr!("Départ", "Starter"), &[v], false));
            }
            if let Some(v) = &x.core_opt {
                rows.push(iopt_rows(&d, tr!("Build principal", "Main build"), &[v], true));
            }
            if let Some(v) = &x.boots_opt {
                rows.push(iopt_rows(&d, tr!("Bottes", "Boots"), &[v], false));
            }
            for (l, list) in [(tr!("4e objet", "4th item"), &x.fourth), (tr!("5e objet", "5th item"), &x.fifth), (tr!("6e objet", "6th item"), &x.sixth)] {
                if !list.is_empty() {
                    rows.push(iopt_rows(&d, l, &list.iter().collect::<Vec<_>>(), false));
                }
            }
            data.opts = ms(rows);
        } else {
            let mut plain = vec![];
            let last = if perso.is_some() { tr!("Objets suivants", "Next items") } else { tr!("Objets finis les plus joués", "Most played finished items") };
            for (t, ids, arrows) in [(tr!("Objets de départ", "Starting items"), &b.start, false), (tr!("Ordre d'achat", "Build order"), &b.order, true), (tr!("Bottes", "Boots"), &b.boots, false), (last, &b.core, false)] {
                if !ids.is_empty() {
                    plain.push(ItemsPlain { title: ss(t), items: steps(&d, ids, arrows) });
                }
            }
            data.plain = ms(plain);
        }
        data.riot_note = b.source == "riot";
        let pick = o.and_then(|x| x.skill_builds.get(st.sb));
        let slot = |k: &String| match k.as_str() {
            "Q" => 1,
            "W" => 2,
            "E" => 3,
            "R" => 4,
            _ => 0,
        };
        let order: Vec<i64> = pick.map(|p| p.order.iter().map(slot).collect()).unwrap_or_else(|| b.skills.clone());
        data.has_skills = b.skills.iter().any(|s| *s != 0);
        data.max_line = ss(match (pick, o) {
            (Some(p), _) => format!("Max {}", p.max.join(" › ")),
            (None, Some(x)) if !x.max_order.is_empty() => format!("Max {}", x.max_order.join(" › ")),
            _ => String::new(),
        });
        if let Some(x) = o {
            data.variants = ms(x
                .skill_builds
                .iter()
                .enumerate()
                .map(|(i, v)| SkillVariant { first: ss(v.order.iter().take(3).cloned().collect::<Vec<_>>().join(" ")), max: ss(format!("Max {}", v.max.join(" › "))), win: ss(pct1(v.win)), tone: good(v.win >= 0.5), pick: ss(pct1(v.pick)), on: i == st.sb, key: ss(format!("bsb:{i}")) })
                .collect());
        }
        if let Some(cc) = c {
            data.skills = ms(["Q", "W", "E", "R"]
                .iter()
                .enumerate()
                .map(|(sl, k)| SkillRow { icon: ss(img_ability(&cc.id, k)), key: ss(k), cells: ms(order.iter().map(|s| SkillCell { on: *s == sl as i64 + 1, key: ss(if *s == sl as i64 + 1 { *k } else { "" }) }).collect()) })
                .collect());
        }
        data.levels = ms((1..=order.len()).map(|i| ss(i.to_string())).collect());
        if let Some(x) = o {
            data.has_counters = !x.weak.is_empty() || !x.strong.is_empty();
            let cell = |k: &Counter, gd: bool| CounterCell { icon: ss(img_champ(&d, k.champ)), win: ss(pct1(k.my_win)), good: gd, name: ss(d.champs.get(&k.champ).map(|c| c.name.clone()).unwrap_or_else(|| k.name.clone())), route: ss(format!("champion/{}/{}", k.champ, st.role)) };
            data.weak = ms(x.weak.iter().map(|k| cell(k, false)).collect());
            data.strong = ms(x.strong.iter().map(|k| cell(k, true)).collect());
        }
    }
    if !aram && st.role == "jungle" {
        data.jungle = jungle_data(a, &d);
    }
    if !st.compact {
        crate::champ_tabs::fill(a, &d, &mut data);
    }
    let fav = (a.page() == "champion" && !data.name.is_empty()).then(|| crate::favs::Fav {
        kind: "build".into(),
        route: data.route.to_string(),
        title: data.name.to_string(),
        sub: if aram { tr!("Build ARAM", "ARAM build").into() } else { tf!("Build {}", "{} build", pos_label(&a.builds.role)) },
        icon: data.champ.to_string(),
    });
    a.data().set_builds(data);
    crate::favs::offer(a, fav);
}

fn apply_click(a: &mut App) {
    let Some(b) = a.builds.b.clone() else { return };
    let Some(d) = a.d.clone() else { return };
    let (champ, role, aram, gen) = (a.builds.champ, a.builds.role.clone(), a.builds.mode == "aram", a.builds.gen);
    spawn(async move {
        let phase = net::get("/lol-gameflow/v1/gameflow-phase").await.ok();
        let in_cs = phase.as_ref().and_then(|p| p.as_str()) == Some("ChampSelect");
        let r = apply_build(&d, champ, &b, ApplyOpts { runes: true, spells: in_cs, items: true, flash_left: settings().flash_left, role: &role, aram }).await;
        on_ui(move |a| {
            if a.builds.gen != gen {
                return;
            }
            a.builds.msg = match r {
                Ok(done) => tf!("Importé : {}", "Imported: {}", done.join(", ")),
                Err(e) => tf!("Erreur : {e}", "Error: {e}"),
            };
            render_builds(a);
        });
    });
}

#[derive(Clone, Default)]
pub struct Slot {
    pub puuid: String,
    pub champion: i64,
    pub position: String,
    pub name: String,
    pub me: bool,
    pub cell: i64,
}

#[derive(Clone, Default)]
pub struct PlayerInfo {
    pub q: Option<Queue>,
    pub games: Vec<Game>,
    pub mastered: Option<HashMap<i64, i64>>,
}

#[derive(Default)]
pub struct LiveState {
    pub teams: [Vec<Slot>; 2],
    pub info: HashMap<String, PlayerInfo>,
    pub asked: std::collections::HashSet<String>,
    pub aram: bool,
    pub bans: Vec<i64>,
    pub bench: Vec<i64>,
    pub pool: Vec<i64>,
    pub trades: HashMap<i64, (i64, String)>,
    pub mine: (i64, String),
    pub running: bool,
}

const LIVE: [&str; 4] = ["ChampSelect", "InProgress", "Reconnect", "GameStart"];

fn pos_fr(p: &str) -> String {
    match p {
        "top" => "Top",
        "jungle" => "Jungle",
        "middle" => "Mid",
        "bottom" => "ADC",
        "utility" => "Support",
        x => x,
    }
    .to_string()
}

pub fn open_live(a: &mut App) {
    a.live.teams = Default::default();
    a.live.mine = (0, "NONE".into());
    render_live(a);
    load_live(a);
}

fn load_live(a: &App) {
    let phase = a.phase.clone().unwrap_or_default();
    if !LIVE.contains(&phase.as_str()) {
        return;
    }
    let gen = a.gen;
    spawn(async move {
        let mut aram = false;
        let mut bans = vec![];
        let mut bench = vec![];
        let mut pool = vec![];
        let mut trades = HashMap::new();
        let mut teams: [Vec<Slot>; 2] = Default::default();
        if phase == "ChampSelect" {
            let Ok(s) = net::get("/lol-champ-select/v1/session").await else { return };
            if let Ok(f) = net::get("/lol-gameflow/v1/session").await {
                aram = f["map"]["id"].as_i64().or(f["gameData"]["queue"]["mapId"].as_i64()) == Some(12);
            }
            bans = crate::live_draft::bans(&s);
            bench = bench_of(&s);
            pool = s["benchChampions"].as_array().into_iter().flatten().filter_map(|x| x["championId"].as_i64()).filter(|x| *x > 0).collect();
            trades = trades_of(&s);
            let cell = s["localPlayerCellId"].as_i64();
            let slot = |m: &serde_json::Value| Slot {
                puuid: m["puuid"].as_str().unwrap_or_default().into(),
                champion: m["championId"].as_i64().filter(|x| *x != 0).or(m["championPickIntent"].as_i64()).unwrap_or(0),
                position: m["assignedPosition"].as_str().unwrap_or_default().to_lowercase(),
                name: m["gameName"].as_str().unwrap_or_default().into(),
                me: m["cellId"].as_i64() == cell,
                cell: m["cellId"].as_i64().unwrap_or(-1),
            };
            teams[0] = s["myTeam"].as_array().into_iter().flatten().map(slot).collect();
            teams[1] = s["theirTeam"].as_array().into_iter().flatten().map(slot).collect();
        } else {
            let (s, me_) = tokio::join!(net::get("/lol-gameflow/v1/session"), net::get("/lol-summoner/v1/current-summoner"));
            let Ok(s) = s else { return };
            let my = me_.ok().and_then(|m| m["puuid"].as_str().map(String::from)).unwrap_or_default();
            let slot = |m: &serde_json::Value| {
                let pu = m["puuid"].as_str().unwrap_or_default().to_string();
                Slot { me: pu == my && !pu.is_empty(), puuid: pu, champion: m["championId"].as_i64().unwrap_or(0), position: m["selectedPosition"].as_str().unwrap_or_default().to_lowercase(), name: crate::ov_extra::given_name(m), cell: -1 }
            };
            let x: Vec<Slot> = s["gameData"]["teamOne"].as_array().into_iter().flatten().map(slot).collect();
            let y: Vec<Slot> = s["gameData"]["teamTwo"].as_array().into_iter().flatten().map(slot).collect();
            teams = if y.iter().any(|p| p.me) { [y, x] } else { [x, y] };
        }
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            let was_cs = a.live.mine.clone();
            a.live.aram = aram;
            a.live.bans = bans;
            a.live.bench = bench;
            a.live.pool = pool;
            a.live.trades = trades;
            if aram {
                crate::aram::ask(&a.live.bench);
            }
            if let Some(me_) = teams[0].iter().find(|x| x.me).filter(|x| x.champion != 0) {
                a.live.mine = (me_.champion, position_key(&me_.position).to_string());
            }
            a.live.teams = teams;
            let mut wanted = vec![];
            for s in a.live.teams.iter().flatten() {
                if !s.puuid.is_empty() && a.live.asked.insert(s.puuid.clone()) {
                    wanted.push(s.puuid.clone());
                }
            }
            for pu in wanted {
                fetch_player(gen, pu);
            }
            if a.page() == "partie" && a.phase.as_deref() == Some("ChampSelect") && a.live.mine.0 != 0 && (a.live.mine != was_cs || a.builds.champ != a.live.mine.0) {
                let (c, r) = a.live.mine.clone();
                let mode = if aram { "aram" } else { "ranked" };
                open_builds(a, c, r, true, mode);
            }
            crate::live_draft::maybe_fetch(a);
            render_live(a);
        });
    });
}

pub fn trades_of(s: &serde_json::Value) -> HashMap<i64, (i64, String)> {
    s["trades"].as_array().into_iter().flatten().filter_map(|t| Some((t["cellId"].as_i64()?, (t["id"].as_i64()?, t["state"].as_str()?.to_string())))).collect()
}

fn trade_word(state: &str) -> (&'static str, &'static str) {
    match state {
        "AVAILABLE" => ("request", tr!("Échanger", "Trade")),
        "RECEIVED" => ("accept", tr!("Accepter", "Accept")),
        "SENT" => ("cancel", tr!("Annuler", "Cancel")),
        _ => ("", ""),
    }
}

fn aram_tiles(a: &App, d: &DD) -> (Vec<LiveTile>, Vec<LiveTile>) {
    let tile = |id: i64| {
        let (letter, rank) = crate::aram::letter_of(id);
        LiveTile { icon: ss(if id > 0 { img_champ(d, id) } else { String::new() }), name: ss(d.champs.get(&id).map(|c| c.name.clone()).unwrap_or_default()), letter: ss(letter), tone: rank as i32, ..Default::default() }
    };
    let team = a.live.teams[0]
        .iter()
        .map(|s| {
            let (verb, word) = a.live.trades.get(&s.cell).filter(|_| !s.me).map(|t| trade_word(&t.1)).unwrap_or_default();
            let key = a.live.trades.get(&s.cell).filter(|_| !verb.is_empty()).map(|t| format!("aram-trade:{}:{verb}", t.0)).unwrap_or_default();
            LiveTile { me: s.me, act: ss(if s.me { tr!("Toi", "You") } else { word }), key: ss(key), hot: verb == "accept", ..tile(s.champion) }
        })
        .collect();
    let mut bench: Vec<LiveTile> = a.live.pool.iter().map(|id| LiveTile { key: ss(format!("aram-bench:{id}")), act: ss(tr!("Prendre", "Take")), ..tile(*id) }).collect();
    bench.resize(bench.len().max(10), LiveTile::default());
    (team, bench)
}

fn aram_send(path: String, ok: &'static str) {
    spawn(async move {
        let r = net::lcu("POST", &path, None).await;
        on_ui(move |a| {
            a.toast(match r {
                Ok(_) => ok.to_string(),
                Err(e) if e == "LECTURE_SEULE" => tr!("Mode lecture seule : rien n'est envoyé au client", "Read-only mode: nothing is sent to the client").to_string(),
                Err(_) => tr!("Le client a refusé cet échange", "The client refused this trade").to_string(),
            });
            load_live(a);
        });
    });
}

pub fn bench_of(s: &serde_json::Value) -> Vec<i64> {
    let cell = s["localPlayerCellId"].as_i64();
    let ids = |l: &serde_json::Value| l.as_array().into_iter().flatten().filter_map(|x| x["championId"].as_i64()).collect::<Vec<_>>();
    let mine = s["myTeam"].as_array().into_iter().flatten().filter(|m| m["cellId"].as_i64() == cell).filter_map(|m| m["championId"].as_i64());
    let mut out: Vec<i64> = mine.chain(ids(&s["benchChampions"])).chain(ids(&s["myTeam"])).filter(|x| *x > 0).collect();
    let mut seen = std::collections::HashSet::new();
    out.retain(|x| seen.insert(*x));
    out
}

pub async fn player_info(puuid: &str) -> Option<PlayerInfo> {
    let mastery = format!("/lol-champion-mastery/v1/{puuid}/champion-mastery");
    let (r, h, m) = tokio::join!(ranked(puuid), history(puuid, 20), net::get(&mastery));
    if r.is_err() && h.is_err() {
        return None;
    }
    Some(PlayerInfo {
        q: r.ok().and_then(|mut m| m.remove("RANKED_SOLO_5x5")),
        games: h.unwrap_or_default().into_iter().filter(|g| !crate::history::is_remake(g)).collect(),
        mastered: m.ok().and_then(|v| v.as_array().map(|l| l.iter().filter_map(|x| Some((x["championId"].as_i64()?, x["championPoints"].as_i64().unwrap_or(0)))).collect())),
    })
}

fn fetch_player(gen: u64, puuid: String) {
    spawn(async move {
        let Some(info) = player_info(&puuid).await else { return };
        on_ui(move |a| {
            a.live.info.insert(puuid, info);
            if a.gen == gen {
                crate::live_draft::maybe_fetch(a);
                render_live(a);
            }
        });
    });
}

pub fn player_tags(info: &PlayerInfo, champ: i64) -> Vec<String> {
    let g = &info.games;
    let on_champ = g.iter().filter(|x| x.me().champion_id == champ).count();
    let first = g.first().map(|x| win(x.me()));
    let streak = first.map(|w| g.iter().take_while(|x| win(x.me()) == w).count()).unwrap_or(0);
    let mut tags = vec![];
    if on_champ >= 12 {
        tags.push("OTP".to_string());
    }
    if streak >= 3 {
        tags.push(if first == Some(true) { format!("{streak} wins") } else { tf!("{streak} défaites", "{streak} losses") });
    }
    if champ != 0 && !g.is_empty() && on_champ == 0 {
        let first = info.mastered.as_ref().is_some_and(|m| !m.contains_key(&champ));
        tags.push(if first { tr!("1re sur ce champ", "1st on this champ") } else { tr!("Pas joué récemment", "Not played recently") }.to_string());
    }
    tags
}

fn damage(team: &[Slot], d: &DD, label: &str) -> DmgBar {
    let (mut ad, mut ap) = (0.0, 0.0);
    for s in team {
        if let Some(i) = d.champs.get(&s.champion) {
            ad += i.attack / (i.attack + i.magic).max(1.0);
            ap += i.magic / (i.attack + i.magic).max(1.0);
        }
    }
    let tot: f64 = ad + ap;
    if tot == 0.0 {
        return DmgBar::default();
    }
    DmgBar { label: ss(label), ad: (ad / tot) as f32, ap: (ap / tot) as f32, ad_text: ss(format!("{}% AD", (ad / tot * 100.0).round())), ap_text: ss(format!("{}% AP", (ap / tot * 100.0).round())), show: true }
}

fn team_parties(a: &App, team: &[Slot], ally: bool) -> crate::history::Marks {
    let list: Vec<(String, Vec<i64>)> = team.iter().map(|s| (s.puuid.clone(), a.live.info.get(&s.puuid).map(|i| i.games.iter().map(|g| g.game_id).collect()).unwrap_or_default())).collect();
    let me = team.iter().find(|s| s.me).map(|s| s.puuid.as_str()).unwrap_or_default();
    crate::history::party_marks(&crate::history::parties(&list, 0), me, ally)
}

fn top_champs(info: &PlayerInfo) -> Vec<(i64, i64)> {
    let mut l: Vec<(i64, i64)> = info.mastered.iter().flatten().map(|(c, p)| (*p, *c)).collect();
    l.sort_unstable_by(|x, y| y.cmp(x));
    l.into_iter().take(3).map(|(p, c)| (c, p)).collect()
}

fn slot_name(s: &Slot, a: &App) -> Option<String> {
    let own = a.self_.as_ref().filter(|_| s.me).map(|m| m.game_name.clone()).unwrap_or_default();
    [own, s.name.clone(), crate::ov_extra::name_shown(&s.puuid)].into_iter().find(|x| !x.is_empty())
}

fn slot_route(s: &Slot, a: &App) -> String {
    if s.puuid.is_empty() || slot_name(s, a).is_none() { String::new() } else { format!("profil/{}", s.puuid) }
}

fn player_card(s: &Slot, a: &App, d: &DD, party: Option<&(String, u32)>) -> PlayerCard {
    let info = a.live.info.get(&s.puuid);
    let g: &[Game] = info.map(|i| i.games.as_slice()).unwrap_or(&[]);
    let c = d.champs.get(&s.champion);
    let wins = g.iter().filter(|x| win(x.me())).count();
    let on: Vec<&Game> = g.iter().filter(|x| x.me().champion_id == s.champion).collect();
    let shown: Vec<&Game> = if on.is_empty() { g.iter().collect() } else { on.clone() };
    let count = shown.len().max(1) as f64;
    let sw = shown.iter().filter(|x| win(x.me())).count() as f64 / count;
    let sk = shown.iter().map(|x| kda(&x.me().stats)).sum::<f64>() / count;
    let q = info.and_then(|i| i.q.as_ref());
    let tier = q.filter(|q| TIERS.contains(&q.tier.as_str()));
    let plain = crate::lol::plain_color();
    let wr = if g.is_empty() { 0.0 } else { wins as f64 / g.len() as f64 };
    PlayerCard {
        art: ss(c.map(|x| img_loading(&x.id)).unwrap_or_default()),
        emblem: ss(info.map(|_| img_emblem(tier.map_or("unranked", |q| q.tier.as_str()))).unwrap_or_default()),
        form: ms(g.iter().take(10).rev().map(|x| win(x.me())).collect::<Vec<_>>()),
        party_color: crate::history::mark_color(party),
        party: crate::history::mark_label(party),
        tags: ms(info.map(|i| player_tags(i, s.champion)).unwrap_or_default().iter().map(ss).collect()),
        rank: ss(match tier {
            Some(q) => {
                let high = TIERS.iter().position(|t| *t == q.tier).unwrap_or(0) >= 7;
                format!("{} {}", title_tier(&q.tier), if high { "" } else { q.division.as_str() })
            }
            None if info.is_some() => tr!("Non classé", "Unranked").to_string(),
            None => String::new(),
        }),
        rank_color: tier.map(|q| tier_color(&q.tier)).unwrap_or(plain),
        record: ss(q.filter(|q| q.wins + q.losses > 0).map(|q| tf!("{}V - {}D", "{}W - {}L", q.wins, q.losses)).unwrap_or_default()),
        name: ss(slot_name(s, a).unwrap_or_else(|| crate::ov_extra::NO_NAME.get().to_string())),
        sub: ss(format!("{}{}", c.map(|x| x.name.as_str()).unwrap_or(tr!("Pas encore choisi", "Not picked yet")), if s.position.is_empty() { String::new() } else { format!(", {}", pos_fr(&s.position)) })),
        wr: ss(if g.is_empty() { String::new() } else { pct0(wr) }),
        wr_tone: good(wr >= 0.5),
        dmg: damage(std::slice::from_ref(s), d, ""),
        tops: ms(info.map(top_champs).unwrap_or_default().iter().map(|(id, p)| stat(img_champ(d, *id), crate::welcome::points(*p).replace(" points", ""), i32::from(*id == s.champion))).collect()),
        stats_title: ss(match c {
            Some(c) if !on.is_empty() => tf!("Avec {}", "With {}", c.name),
            _ if !g.is_empty() => tr!("Tous champions", "All champions").to_string(),
            _ => String::new(),
        }),
        stats: ms(if shown.is_empty() { vec![] } else { vec![stat(pct0(sw), tr!("victoires", "wins"), good(sw >= 0.5)), stat(d1(sk), "KDA", if sk >= 3.0 { 1 } else { 0 }), stat(shown.len().to_string(), if shown.len() > 1 { tr!("parties", "games") } else { tr!("partie", "game") }, 0)] }),
        route: ss(slot_route(s, a)),
        me: s.me,
    }
}

pub fn render_live(a: &mut App) {
    let phase = a.phase.clone().unwrap_or_default();
    if !LIVE.contains(&phase.as_str()) {
        a.data().set_live(LiveData { waiting: true, auto_accept: settings().auto_accept, ..Default::default() });
        return;
    }
    let Some(d) = a.d.clone() else { return };
    let cs_phase = phase == "ChampSelect";
    let t = &a.live.teams;
    let cards: [Vec<PlayerCard>; 2] = [0, 1].map(|i| {
        let p = team_parties(a, &t[i], i == 0);
        t[i].iter().map(|s| player_card(s, a, &d, p.get(&s.puuid))).collect()
    });
    let scout_rows = [0, 1].iter().flat_map(|i| t[*i].iter().zip(cards[*i].iter()).map(|(s, c)| crate::live_draft::scout_row(s, a.live.info.get(&s.puuid), &d, *i == 0, &c.name, slot_route(s, a)))).collect();
    let show_picks = cs_phase && !a.live.aram && t[0].iter().any(|s| s.me);
    let (picks_note, picks, sheet) = if show_picks { crate::live_draft::picks_view(a, &d) } else { Default::default() };
    if cs_phase && crate::overlay::selecting() {
        let me = a.live.mine.clone();
        let title = if a.live.aram { tr!("Champions de cette ARAM", "Champions in this ARAM").to_string() } else { tf!("Champions conseillés, {}", "Recommended champions, {}", pos_label(&a.draft.pos).to_lowercase()) };
        let picks: Vec<crate::OvPart> = picks.iter().take(5).map(|p| crate::OvPart { icon: p.icon.clone(), text: p.name.clone(), state: p.win.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0) }).collect();
        let picks = if a.live.aram { crate::aram::picks(&d, &a.live.bench).into_iter().take(8).map(|x| crate::OvPart { icon: x.icon, text: x.name, state: if x.letter.is_empty() { -5 } else { -(x.rank as i32) } }).collect() } else { picks };
        let (dd, aram, src) = (d.clone(), a.live.aram, settings().source);
        spawn(async move {
            let pos = position_key(&me.1);
            let b = if me.0 > 0 { best_build(&dd, me.0, pos, if aram { 12 } else { 11 }, &src).await } else { None };
            on_ui(move |a| {
                if a.phase.as_deref() != Some("ChampSelect") {
                    return;
                }
                let role = if aram { "ARAM" } else { opgg_pos(pos).map(pos_label).unwrap_or_default() };
                crate::overlay::show_select(b.map(|b| crate::ov_extra::runes_card(&dd, me.0, role, &b)).unwrap_or_default(), &title, picks);
            });
        });
    }
    let (aram_team, aram_bench) = if cs_phase && a.live.aram { aram_tiles(a, &d) } else { Default::default() };
    let styles = if cs_phase && a.live.aram { crate::aram::styles(a.live.mine.0) } else { vec![] };
    let now = if cs_phase { None } else { crate::overlay::now() }.unwrap_or_default();
    let now_items = now.items.iter().filter_map(|(id, why)| Some(crate::OvAug { icon: ss(crate::lol::img_item(&d, *id)), name: ss(&d.items.get(id)?.name), letter: ss(why), tone: i32::from(why == tr!("Déjà acheté", "Already bought")) })).collect::<Vec<_>>();
    let data = LiveData {
        note: ss(crate::saison::live_note()),
        now_note: ss(&now.note),
        now_items: ms(now_items),
        aram_team: ms(aram_team),
        aram_bench: ms(aram_bench),
        styles: ms(styles.into_iter().map(|(n, w, p)| Stat { value: ss(pct0(w)), label: ss(tf!("{n}, {} parties", "{n}, {} games", fr(p))), tone: good(w >= 0.5) }).collect()),
        waiting: false,
        auto_accept: settings().auto_accept,
        title: ss(if cs_phase { tr!("Sélection des champions", "Champion select") } else { tr!("Partie en cours", "Game in progress") }),
        tabs: ms(crate::live_draft::tabs(a, cs_phase)),
        tab: ss(if a.draft.tab.is_empty() { "draft" } else { a.draft.tab.as_str() }),
        show_build: cs_phase && a.live.mine.0 != 0,
        build_hint: cs_phase && a.live.mine.0 == 0,
        dmg1: damage(&t[0], &d, tr!("Dégâts de ton équipe (estimés)", "Your team's damage (estimated)")),
        dmg2: if t[1].iter().any(|x| x.champion != 0) { damage(&t[1], &d, tr!("Dégâts adverses (estimés)", "Enemy damage (estimated)")) } else { DmgBar::default() },
        show_picks,
        picks_title: ss(tf!("Picks conseillés · {}", "Recommended picks · {}", pos_label(&a.draft.pos))),
        picks_note: ss(picks_note),
        picks: ms(picks),
        sheet,
        scout_cols: ms(crate::live_draft::scout_cols()),
        scout_rows: ms(scout_rows),
        team1: ms(cards[0].clone()),
        team2: ms(cards[1].clone()),
    };
    a.data().set_live(data);
}

pub fn unanswered(check: &serde_json::Value) -> bool {
    check["state"] == "InProgress" && check["playerResponse"] == "None"
}

async fn accept_match() {
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    for _ in 0..3 {
        let Ok(check) = net::get("/lol-matchmaking/v1/ready-check").await else { return };
        if !unanswered(&check) || !settings().auto_accept {
            return;
        }
        if net::lcu("POST", "/lol-matchmaking/v1/ready-check/accept", None).await.is_ok() {
            on_ui(|a| a.toast(tr!("Partie acceptée automatiquement", "Game accepted automatically")));
            return;
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    on_ui(|a| a.toast(tr!("Kairo n'a pas pu accepter la partie : accepte-la dans le client", "Kairo couldn't accept the game: accept it in the client")));
}

pub fn on_phase(a: &mut App, p: Option<String>) {
    let old = a.phase.clone();
    a.phase = p.clone();
    if p.as_deref().is_some_and(|x| LIVE.contains(&x)) {
        crate::welcome::close(a);
    }
    let cfg = settings();
    if p.as_deref() == Some("ChampSelect") && old.as_deref() != Some("ChampSelect") {
        a.live.mine = (0, "NONE".into());
        a.live.teams = Default::default();
        if cfg.auto_open_live {
            a.switch_game("lol");
            a.go("partie");
        }
        crate::page_profile::record_lp();
    }
    if p.as_deref() == Some("EndOfGame") && old.as_deref() != Some("EndOfGame") {
        crate::page_profile::record_lp();
        slint::Timer::single_shot(std::time::Duration::from_secs(20), crate::page_profile::record_lp);
    }
    if p.as_deref() == Some("EndOfGame") && old.as_deref() != Some("EndOfGame") && cfg.auto_open_recap {
        {
            spawn(async move {
                let Ok(puuid) = crate::lol::me().await.map(|s| s.puuid) else { return };
                let Some(id) = net::get("/lol-end-of-game/v1/eog-stats-block").await.ok().filter(|v| v["gameMode"].as_str() != Some("TFT")).and_then(|v| v["gameId"].as_i64()).filter(|id| *id > 0) else { return };
                for _ in 0..6 {
                    if net::get(&format!("/lol-match-history/v1/games/{id}")).await.is_ok() {
                        on_ui(move |a| {
                            a.switch_game("lol");
                            a.go(&format!("match/{id}/{puuid}"));
                        });
                        return;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
            });
        }
    }
    if p.as_deref() == Some("ReadyCheck") && old.as_deref() != Some("ReadyCheck") && cfg.auto_accept {
        spawn(accept_match());
    }
    if p.as_deref() != Some("ChampSelect") {
        if old.as_deref() == Some("ChampSelect") {
            crate::overlay::end_select();
        }
        a.imported = 0;
        IMPORT_TRIES.store(0, Ordering::SeqCst);
    }
    if old != p {
        a.live.asked.clear();
        a.refresh_view();
        if a.page() == "partie" {
            render_live(a);
        }
    } else {
        a.render_tabs();
        a.render_shell();
    }
    let shown = a.page() == "partie" && a.key.starts_with("partie|");
    if shown || (a.page() != "partie" && p.as_deref() == Some("ChampSelect") && crate::overlay::selecting()) {
        a.live.running = !a.live.running;
        if a.live.running {
            load_live(a);
        }
    }
    if p.as_deref() == Some("ChampSelect") && (cfg.auto_runes || cfg.auto_spells || cfg.auto_items) {
        auto_import(a, cfg);
    }
}

static IMPORT_TRIES: AtomicU32 = AtomicU32::new(0);

fn auto_import(a: &mut App, s: crate::store::Settings) {
    let done = a.imported;
    spawn(async move {
        let champ = net::get("/lol-champ-select/v1/current-champion").await.ok().and_then(|v| v.as_i64()).unwrap_or(0);
        if champ == 0 || champ == done {
            return;
        }
        if done != 0 {
            IMPORT_TRIES.store(0, Ordering::SeqCst);
        }
        on_ui(move |a| a.imported = champ);
        let r: Result<String, String> = async {
            let dd = ddragon().await?;
            let sess = net::get("/lol-champ-select/v1/session").await?;
            let cell = sess["localPlayerCellId"].as_i64();
            let pos = sess["myTeam"].as_array().into_iter().flatten().find(|m| m["cellId"].as_i64() == cell).and_then(|m| m["assignedPosition"].as_str()).unwrap_or_default().to_string();
            let flow = net::get("/lol-gameflow/v1/session").await.unwrap_or_default();
            let map = flow["map"]["id"].as_i64().or(flow["gameData"]["queue"]["mapId"].as_i64()).unwrap_or(11);
            let key = position_key(&pos);
            let name = dd.champs.get(&champ).map(|c| c.name.clone()).unwrap_or_default();
            let Some(b) = best_build(&dd, champ, key, map, &s.source).await else {
                return Ok(tf!("Pas de build trouvé pour {name}", "No build found for {name}"));
            };
            let sent = apply_build(&dd, champ, &b, ApplyOpts { runes: s.auto_runes, spells: s.auto_spells, items: s.auto_items, flash_left: s.flash_left, role: if key == "NONE" { "" } else { key }, aram: map == 12 }).await;
            let list = match sent {
                Err(e) if e.contains(PARTIAL.get()) => return Ok(tf!("Import incomplet : {e}", "Import incomplete: {e}")),
                r => r?,
            };
            let origin = match b.source {
                "toi" => tf!("tes {} parties", "your {} games", b.games),
                "opgg" => tr!("méta OP.GG", "OP.GG meta").to_string(),
                "otp" if s.auto_runes && b.perks.len() >= 9 => tr!("spécialistes, runes de la source Auto", "specialists, runes from the Auto source").to_string(),
                "otp" => tr!("spécialistes", "specialists").to_string(),
                _ => tr!("reco Riot", "Riot picks").to_string(),
            };
            Ok(tf!("{name} : {} importés ({origin})", "{name}: {} imported ({origin})", list.join(", ")))
        }
        .await;
        if r.is_err() && IMPORT_TRIES.fetch_add(1, Ordering::SeqCst) < 2 {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            on_ui(move |a| {
                if a.imported == champ {
                    a.imported = 0;
                }
            });
            return;
        }
        let msg = r.unwrap_or_else(|e| tf!("Import impossible : {e}", "Import failed: {e}"));
        on_ui(move |a| {
            a.toast(msg);
            if s.focus_lock {
                crate::tray::show_window();
            }
        });
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    let cfg = settings;
    if crate::champ_tabs::action(a, key) {
        return true;
    }
    if let Some(id) = key.strip_prefix("aram-bench:").and_then(|x| x.parse::<i64>().ok()) {
        aram_send(format!("/lol-champ-select/v1/session/bench/swap/{id}"), tr!("Champion pris sur le banc", "Champion taken from the bench"));
    } else if let Some((id, verb)) = key.strip_prefix("aram-trade:").and_then(|x| x.split_once(':')).and_then(|(i, v)| Some((i.parse::<i64>().ok()?, v))) {
        let done = match verb {
            "accept" => tr!("Échange accepté", "Trade accepted"),
            "cancel" => tr!("Demande annulée", "Request canceled"),
            _ => tr!("Échange demandé", "Trade requested"),
        };
        aram_send(format!("/lol-champ-select/v1/session/champion-swaps/{id}/{verb}"), done);
    } else if let Some(k) = key.strip_prefix("tier-q:") {
        a.tier.q = k.into();
        render_tier(a);
    } else if key == "tfav" {
        a.tier.fav_only = !a.tier.fav_only;
        render_tier(a);
    } else if let Some(k) = key.strip_prefix("ttab:") {
        a.tier.tab = k.into();
        render_tier(a);
    } else if let Some(k) = key.strip_prefix("trank:") {
        a.tier.rank = k.into();
        store::set(TIER_RANK, k.into());
        load_rank(a);
    } else if let Some(k) = key.strip_prefix("ttrick:") {
        a.tier.trick = k.parse().unwrap_or(0);
        render_tier(a);
    } else if let Some(k) = key.strip_prefix("tregion:") {
        a.tier.region = k.into();
        render_tier(a);
    } else if let Some(k) = key.strip_prefix("tpos:") {
        a.tier.pos = k.into();
        render_tier(a);
    } else if let Some(k) = key.strip_prefix("tsort:") {
        let same = a.tier.sort == k;
        a.tier.desc = if same { !a.tier.desc } else { k != "tier" };
        a.tier.sort = k.into();
        render_tier(a);
    } else if let Some(k) = key.strip_prefix("fav:") {
        toggle_fav(k.parse().unwrap_or(0));
        render_tier(a);
    } else if let Some(k) = key.strip_prefix("champ-q:") {
        a.champs.q = k.into();
        render_champs(a);
    } else if let Some(k) = key.strip_prefix("ccls:") {
        a.champs.cls = k.into();
        render_champs(a);
    } else if let Some(k) = key.strip_prefix("clane:") {
        a.champs.lane = k.into();
        a.champs.played = false;
        render_champs(a);
    } else if let Some(k) = key.strip_prefix("cplayed:") {
        a.champs.played = k == "1";
        render_champs(a);
    } else if let Some(k) = key.strip_prefix("csort:") {
        let same = a.champs.sort == k;
        a.champs.desc = if same { !a.champs.desc } else { k != "name" };
        a.champs.sort = k.into();
        render_champs(a);
    } else if let Some(k) = key.strip_prefix("bsrc:") {
        a.builds.src = k.into();
        load_builds(a);
    } else if let Some(k) = key.strip_prefix("bmode:") {
        a.builds.mode = k.into();
        load_builds(a);
    } else if let Some(k) = key.strip_prefix("brole:") {
        a.builds.role = k.into();
        load_builds(a);
    } else if let Some(k) = key.strip_prefix("brank:") {
        a.builds.rank = k.into();
        let mut s = cfg();
        s.rank_filter = k.into();
        save_settings(&s);
        load_builds(a);
    } else if let Some(k) = key.strip_prefix("bsb:") {
        a.builds.sb = k.parse().unwrap_or(0);
        render_builds(a);
    } else if let Some(k) = key.strip_prefix("jteam:") {
        a.builds.jteam = k.into();
        render_builds(a);
    } else if let Some(k) = key.strip_prefix("jstart:") {
        a.builds.jstart = k.into();
        let mut s = cfg();
        s.jungle_route = k.into();
        save_settings(&s);
        render_builds(a);
    } else if let Some(k) = key.strip_prefix("auto:") {
        let mut s = cfg();
        match k {
            "autoRunes" => s.auto_runes = !s.auto_runes,
            "autoSpells" => s.auto_spells = !s.auto_spells,
            _ => s.auto_items = !s.auto_items,
        }
        save_settings(&s);
        render_builds(a);
    } else if key == "apply-build" {
        apply_click(a);
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn g(champ: i64, w: bool) -> Game {
        serde_json::from_value(json!({"participants": [{"championId": champ, "stats": {"win": w}}]})).unwrap()
    }

    #[test]
    fn accepts_only_unanswered() {
        let check = |state: &str, answer: &str| super::unanswered(&serde_json::json!({"state": state, "playerResponse": answer}));
        assert!(check("InProgress", "None"));
        assert!(!check("InProgress", "Declined"));
        assert!(!check("InProgress", "Accepted"));
        assert!(!check("Invalid", "None"));
    }

    #[test]
    fn tags() {
        let mut games: Vec<Game> = (0..12).map(|_| g(7, true)).collect();
        games.push(g(8, false));
        let mut info = PlayerInfo { games, mastered: Some([(7, 1), (8, 1)].into()), ..Default::default() };
        let t = player_tags(&info, 7);
        assert!(t.contains(&"OTP".to_string()));
        assert!(t.contains(&"12 wins".to_string()));
        assert_eq!(player_tags(&info, 99).iter().filter(|x| *x == "1re sur ce champ").count(), 1);
        info.mastered = None;
        assert!(player_tags(&info, 99).contains(&"Pas joué récemment".to_string()));
        assert_eq!(player_tags(&PlayerInfo::default(), 7), Vec::<String>::new());
    }

    #[test]
    fn trades_by_cell() {
        let t = trades_of(&json!({"trades": [{"id": 7, "cellId": 2, "state": "RECEIVED"}, {"id": 8, "cellId": 3, "state": "BUSY"}]}));
        assert_eq!(trade_word(&t[&2].1), ("accept", "Accepter"));
        assert_eq!((t[&2].0, trade_word(&t[&3].1)), (7, ("", "")));
    }

    #[test]
    fn damage_split() {
        let mut d = DD::default();
        d.champs.insert(1, Champ { attack: 8.0, magic: 2.0, ..Default::default() });
        let b = damage(&[Slot { champion: 1, ..Default::default() }], &d, "x");
        assert!(b.show);
        assert!((b.ad - 0.8).abs() < 0.01);
        assert!(!damage(&[], &d, "x").show);
    }
}
