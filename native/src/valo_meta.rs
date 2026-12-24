use crate::lang::Tr;
use crate::opgg;
use crate::page_profile::{col, iconed, row, sort_col, toned, txt};
use crate::text::*;
use crate::valo_api::*;
use crate::{good, ms, on_ui, opt, spawn, ss, stat, App};
use crate::{Ability, Opt, VAgentPage, VAgentsData, VArms, VCallout, VCollData, VComp, VMapCard, VMapPage, VMapsData, VSkin};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::Mutex;

const REGIONS: [(&str, Tr); 6] = [("eu", Tr("Europe", "Europe")), ("na", Tr("Amérique du Nord", "North America")), ("latam", Tr("Amérique latine", "Latin America")), ("br", Tr("Brésil", "Brazil")), ("kr", Tr("Corée", "Korea")), ("ap", Tr("Asie-Pacifique", "Asia-Pacific"))];
const RARITY: [(&str, &str, u32); 5] = [
    ("12683d76-48d7-84a3-4e09-6985794f0445", "Select", 0x5a9fe2),
    ("0cebb8be-46d7-c12a-d306-e9907bfc5a25", "Deluxe", 0x1fc7a0),
    ("60bca009-4182-7998-dee7-b8a2558dc369", "Premium", 0xd1548d),
    ("e046854e-406c-37f4-6607-19a9ba8426fc", "Exclusive", 0xf5955b),
    ("411e4a55-4e59-7757-41f0-86a53f101bb5", "Ultra", 0xfad663),
];
const LETTER: [&str; 5] = ["–", "S", "A", "B", "C"];
const STEP: usize = 120;

#[derive(Clone, Default, Debug)]
pub struct AgentRow {
    pub id: String,
    pub games: i64,
    pub wr: f64,
    pub pick: f64,
    pub kd: f64,
    pub acs: f64,
    pub hs: f64,
    pub fkfd: f64,
    pub tier: i64,
}

type ByMap = HashMap<String, Vec<AgentRow>>;

#[derive(Default)]
pub struct MetaState {
    pub agents: Vec<AgentRow>,
    pub by_map: Arc<ByMap>,
    pub patch: String,
    pub tab: String,
    pub map: String,
    pub role: String,
    pub sort: String,
    pub desc: bool,
    pub region: String,
    pub comps: Vec<Comp>,
    pub board: Vec<Value>,
    pub note: String,
    pub busy: bool,
    pub id: String,
    pub arm_kind: String,
    pub arm_sort: String,
    pub arm_desc: bool,
    pub owned: Option<HashSet<String>>,
    pub own: String,
    pub weapon: String,
    pub rarity: String,
    pub q: String,
    pub shown: usize,
}

#[derive(Clone, Default, Debug)]
pub struct Comp {
    pub agents: Vec<String>,
    pub picks: i64,
    pub wr: f64,
}

pub fn parse_agents(r: &Value) -> Vec<AgentRow> {
    let list = r["data"].as_array().cloned().unwrap_or_default();
    let f = |x: &Value, k: &str| x[k].as_f64().unwrap_or(0.0);
    let picks = list.iter().map(|x| f(x, "gameCount")).sum::<f64>().max(1.0);
    let mut out: Vec<AgentRow> = list
        .iter()
        .map(|x| AgentRow {
            id: x["characterId"].as_str().unwrap_or_default().to_lowercase(),
            games: f(x, "gameCount") as i64,
            wr: f(x, "wins") / (f(x, "gameCount") - f(x, "draws")).max(1.0),
            pick: f(x, "gameCount") / picks,
            kd: f(x, "kills") / f(x, "deaths").max(1.0),
            acs: f(x, "acs"),
            hs: f(x, "headShots") / (f(x, "headShots") + f(x, "bodyShots") + f(x, "legShots")).max(1.0),
            fkfd: f(x, "firstKills") / f(x, "firstDeaths").max(1.0),
            tier: 0,
        })
        .collect();
    let mut idx: Vec<usize> = (0..out.len()).collect();
    idx.sort_by(|p, q| out[*q].wr.total_cmp(&out[*p].wr));
    let len = out.len() as f64;
    for (i, k) in idx.into_iter().enumerate() {
        let r = i as f64;
        out[k].tier = if r < len * 0.15 {
            1
        } else if r < len * 0.4 {
            2
        } else if r < len * 0.75 {
            3
        } else {
            4
        };
    }
    out
}

pub fn parse_comps(r: &Value) -> Vec<Comp> {
    r["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let f = |k: &str| x[k].as_f64().unwrap_or(0.0);
            Comp { agents: x["characterIds"].as_array().into_iter().flatten().filter_map(|i| i.as_str()).map(str::to_lowercase).collect(), picks: f("pickCount") as i64, wr: f("wins") / (f("wins") + f("defeats")).max(1.0) }
        })
        .collect()
}

async fn by_map(d: &VD) -> Result<Arc<ByMap>, String> {
    static KEPT: Mutex<Option<Arc<ByMap>>> = Mutex::const_new(None);
    let mut kept = KEPT.lock().await;
    if let Some(m) = kept.as_ref() {
        return Ok(m.clone());
    }
    let jobs: Vec<_> = d
        .places
        .keys()
        .cloned()
        .map(|id| {
            tokio::spawn(async move {
                let r = opgg::call("valorant_list_agent_statistics", json!({"map_id": id.to_uppercase()})).await;
                (id, r)
            })
        })
        .collect();
    let mut out = ByMap::new();
    let mut whole = true;
    for j in jobs {
        let Ok((id, Ok(r))) = j.await else {
            whole = false;
            continue;
        };
        let rows = parse_agents(&r);
        if !rows.is_empty() {
            out.insert(id, rows);
        }
    }
    if out.is_empty() {
        return Err(tr!("OP.GG ne donne aucune carte", "OP.GG returned no maps").to_string());
    }
    let out = Arc::new(out);
    if whole {
        *kept = Some(out.clone());
    }
    Ok(out)
}

fn with_meta(a: &mut App, then: fn(&mut App), fail: fn(&mut App, String)) {
    let gen = a.gen;
    spawn(async move {
        let (d, r) = tokio::join!(vdata(), opgg::call("valorant_list_agent_statistics", json!({})));
        let (d, r) = match (d, r) {
            (Ok(d), Ok(r)) => (d, r),
            (Err(e), _) | (_, Err(e)) => {
                on_ui(move |a| {
                    if a.gen == gen {
                        fail(a, friendly_error(&e));
                    }
                });
                return;
            }
        };
        let maps = d.clone();
        on_ui(move |a| {
            a.valo.d = Some(d);
            a.valo.meta.agents = parse_agents(&r);
            a.valo.meta.patch = r["meta"]["gameVersion"].as_str().map(String::from).or(r["meta"]["gameVersion"].as_f64().map(|x| x.to_string())).unwrap_or_default();
            if a.gen == gen {
                then(a);
            }
        });
        match by_map(&maps).await {
            Ok(m) => on_ui(move |a| {
                if m.len() >= a.valo.meta.by_map.len() {
                    a.valo.meta.by_map = m;
                }
                if a.gen == gen {
                    then(a);
                }
            }),
            Err(e) => on_ui(move |a| {
                if a.gen == gen && a.page() == "v-cartes" && a.valo.meta.by_map.is_empty() {
                    fail(a, friendly_error(&e));
                }
            }),
        }
    });
}

fn rotation(d: &VD, m: &ByMap) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = m.keys().filter_map(|id| d.places.get(id).map(|p| (id.clone(), p.name.clone()))).collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

fn tier_cell(t: i64) -> crate::Cell {
    let mut c = txt(LETTER[t.clamp(0, 4) as usize]);
    c.kind = 1;
    c.tone = t as i32;
    c
}

pub fn open_agents(a: &mut App) {
    let m = &mut a.valo.meta;
    m.tab = "agents".into();
    m.map.clear();
    m.role.clear();
    m.sort = "wr".into();
    m.desc = true;
    if m.region.is_empty() {
        m.region = "eu".into();
    }
    a.data().set_vagents(VAgentsData { loading: true, tab: ss("agents"), ..Default::default() });
    with_meta(a, render_agents, |a, e| a.data().set_vagents(VAgentsData { error: ss(e), ..Default::default() }));
}

fn load_comps(a: &mut App) {
    let id = a.valo.meta.map.clone();
    a.valo.meta.busy = true;
    a.valo.meta.comps.clear();
    let gen = a.gen;
    spawn(async move {
        let r = opgg::call("valorant_list_agent_compositions_for_map", json!({"map_id": id.to_uppercase()})).await;
        on_ui(move |a| {
            if a.gen != gen || a.valo.meta.map != id {
                return;
            }
            a.valo.meta.busy = false;
            a.valo.meta.comps = r.as_ref().map(parse_comps).unwrap_or_default();
            a.valo.meta.note = if r.is_err() { tr!("OP.GG ne répond pas pour cette carte.", "OP.GG isn't responding for this map.").into() } else { String::new() };
            if a.page() == "v-carte" {
                render_map(a);
            } else {
                render_agents(a);
            }
        });
    });
}

fn load_board(a: &mut App) {
    let region = a.valo.meta.region.clone();
    a.valo.meta.busy = true;
    a.valo.meta.board.clear();
    let gen = a.gen;
    spawn(async move {
        let r = opgg::call("valorant_list_leaderboard", json!({"region": region, "desired_output_fields": ["data[].{competitiveTier,gameName,leaderboardRank,mostCharacters[],numberOfWins,rankedRating,tagLine}"]})).await;
        on_ui(move |a| {
            if a.gen != gen || a.valo.meta.region != region {
                return;
            }
            a.valo.meta.busy = false;
            a.valo.meta.note = if r.is_err() { tr!("OP.GG ne répond pas pour cette région.", "OP.GG isn't responding for this region.").into() } else { String::new() };
            a.valo.meta.board = r.ok().and_then(|r| r["data"].as_array().cloned()).unwrap_or_default();
            render_agents(a);
        });
    });
}

fn sorted(rows: &[AgentRow], key: &str, desc: bool) -> Vec<AgentRow> {
    let val = |x: &AgentRow| match key {
        "pick" => x.pick,
        "kd" => x.kd,
        "acs" => x.acs,
        "hs" => x.hs,
        "fkfd" => x.fkfd,
        "games" => x.games as f64,
        _ => x.wr,
    };
    let mut list = rows.to_vec();
    list.sort_by(|x, y| if desc { val(y).total_cmp(&val(x)) } else { val(x).total_cmp(&val(y)) });
    list
}

fn agent_rows(d: &VD, list: &[AgentRow]) -> Vec<crate::TRow> {
    list.iter()
        .filter_map(|x| d.agents.get(&x.id).map(|ag| (x, ag)))
        .enumerate()
        .map(|(i, (x, ag))| {
            let mut name = iconed(&ag.name, &ag.icon);
            name.sub = ss(&ag.role);
            row(
                vec![toned((i + 1).to_string(), 4), name, tier_cell(x.tier), toned(pct1(x.wr), good(x.wr >= 0.5)), txt(pct1(x.pick)), txt(d2(x.kd)), txt((x.acs.round() as i64).to_string()), txt(pct1(x.hs)), toned(d2(x.fkfd), good(x.fkfd >= 1.0)), txt(fr(x.games))],
                format!("v-agent/{}", x.id),
            )
        })
        .collect()
}

fn agent_cols(sort: Option<(&str, bool)>) -> Vec<crate::Col> {
    let th = |k: &str, l: &str, px: f32| match sort {
        Some((s, desc)) => sort_col(l, px, format!("vsort:{k}"), s == k, desc),
        None => col(l, px),
    };
    vec![col("#", 44.0), col("Agent", 0.0), col("Tier", 70.0), th("wr", tr!("Winrate", "Win rate"), 90.0), th("pick", tr!("Part des choix", "Pick share"), 120.0), th("kd", "K/D", 70.0), th("acs", "ACS", 70.0), th("hs", "HS", 70.0), th("fkfd", "FK/FD", 80.0), th("games", tr!("Parties", "Games"), 100.0)]
}

fn comps_view(d: &VD, list: &[Comp], n: usize) -> Vec<VComp> {
    list.iter()
        .take(n)
        .map(|c| {
            let ag: Vec<&Agent> = c.agents.iter().filter_map(|i| d.agents.get(i)).collect();
            VComp { icons: ms(ag.iter().map(|x| ss(&x.icon)).collect()), names: ss(ag.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ")), win: ss(pct1(c.wr)), tone: good(c.wr >= 0.5), games: ss(tf!("{} parties", "{} games", fr(c.picks))) }
        })
        .collect()
}

fn board_row(d: &VD, x: &Value) -> crate::TRow {
    let s = |k: &str| x[k].as_str().map(String::from).or(x[k].as_i64().map(|v| v.to_string())).unwrap_or_default();
    let n = |k: &str| x[k].as_i64().unwrap_or(0);
    let mut name = txt(if s("gameName").is_empty() { tr!("Joueur masqué", "Hidden player").into() } else { s("gameName") });
    if !s("tagLine").is_empty() {
        name.sub = ss(format!("#{}", s("tagLine")));
    }
    let icons = |list: Vec<String>| {
        let mut c = txt("");
        c.kind = 2;
        c.icons = ms(list.iter().map(ss).collect());
        c
    };
    let tier = d.tiers.get(&n("competitiveTier")).map(|t| t.icon.clone()).into_iter().collect();
    let played = x["mostCharacters"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).filter_map(|c| d.agents.get(&c.to_lowercase())).map(|c| c.icon.clone()).collect();
    row(vec![toned(n("leaderboardRank").to_string(), if n("leaderboardRank") <= 3 { 3 } else { 4 }), name, icons(tier), txt(fr(n("rankedRating"))), txt(n("numberOfWins").to_string()), icons(played)], "")
}

pub fn render_agents(a: &mut App) {
    let Some(d) = a.valo.d.clone() else { return };
    let m = &a.valo.meta;
    let maps = rotation(&d, &m.by_map);
    let tab = m.tab.as_str();
    let mut map_opts = if tab == "comps" { vec![] } else { vec![opt("vmap:", tr!("Toutes les cartes", "All maps"), m.map.is_empty())] };
    map_opts.extend(maps.iter().map(|(id, n)| opt(format!("vmap:{id}"), n, m.map == *id)));
    let mut roles: Vec<(String, String)> = d.agents.values().filter(|x| !x.role.is_empty()).map(|x| (x.role.clone(), x.role_icon.clone())).collect();
    roles.sort();
    roles.dedup_by(|x, y| x.0 == y.0);
    let mut role_opts = vec![opt("vrole:", tr!("Tous", "All"), m.role.is_empty())];
    role_opts.extend(roles.iter().map(|(r, icon)| Opt { icon: ss(icon), ..opt(format!("vrole:{r}"), r, m.role == *r) }));
    let base = m.by_map.get(&m.map).unwrap_or(&m.agents);
    let list: Vec<AgentRow> = sorted(base, &m.sort, m.desc).into_iter().filter(|x| d.agents.get(&x.id).is_some_and(|y| m.role.is_empty() || y.role == m.role)).collect();
    let (cols, rows) = match tab {
        "agents" => (agent_cols(Some((&m.sort, m.desc))), agent_rows(&d, &list)),
        "classement" => (vec![col("#", 60.0), col(tr!("Joueur", "Player"), 0.0), col(tr!("Rang", "Rank"), 80.0), col("RR", 90.0), col(tr!("Victoires", "Wins"), 100.0), col(tr!("Agents joués", "Agents played"), 150.0)], m.board.iter().map(|x| board_row(&d, x)).collect()),
        _ => (vec![], vec![]),
    };
    let note = match tab {
        _ if !m.note.is_empty() => m.note.as_str(),
        "comps" => tr!("Les équipes de cinq agents les plus jouées en compétition sur la carte choisie.", "The most played five-agent comps in competitive on the selected map."),
        "classement" => tr!("Les meilleurs joueurs du classement de la région.", "The best players of the region's leaderboard."),
        _ => tr!("Le tier vient du winrate : les 15 % meilleurs agents sont en S. Clique sur un agent pour sa fiche.", "The tier comes from the win rate: the top 15% of agents are S. Click an agent for their page."),
    };
    let on_map = d.places.get(&m.map).filter(|_| tab != "classement").map(|p| format!(", {}", p.name)).unwrap_or_default();
    a.data().set_vagents(VAgentsData {
        loading: false,
        busy: m.busy,
        error: ss(""),
        sub: ss(tf!("Compétition{}{on_map}", "Competitive{}{on_map}", if m.patch.is_empty() { String::new() } else { format!(", patch {}", m.patch) })),
        note: ss(note),
        tab: ss(tab),
        tabs: ms([("agents", "Agents"), ("comps", tr!("Compositions", "Comps")), ("classement", tr!("Classement", "Leaderboard"))].iter().map(|(k, l)| opt(format!("vmeta:{k}"), l, tab == *k)).collect()),
        maps: ms(if maps.is_empty() { vec![] } else { map_opts }),
        regions: ms(REGIONS.iter().map(|(k, l)| opt(format!("vregion:{k}"), l, m.region == *k)).collect()),
        roles: ms(role_opts),
        cols: ms(cols),
        rows: ms(rows),
        comps: ms(comps_view(&d, &m.comps, 12)),
    });
}

pub fn open_agent(a: &mut App, id: String) {
    a.valo.meta.id = id.to_lowercase();
    a.data().set_vagent(VAgentPage { loading: true, ..Default::default() });
    with_meta(a, render_agent, |a, e| a.data().set_vagent(VAgentPage { error: ss(e), ..Default::default() }));
}

fn render_agent(a: &mut App) {
    let Some(d) = a.valo.d.clone() else { return };
    let m = &a.valo.meta;
    let Some(ag) = d.agents.get(&m.id) else {
        a.data().set_vagent(VAgentPage { error: ss(tr!("Cet agent n'existe pas.", "This agent doesn't exist.")), ..Default::default() });
        return;
    };
    let quick = match m.agents.iter().find(|x| x.id == m.id) {
        Some(x) => vec![
            stat(LETTER[x.tier.clamp(0, 4) as usize], "Tier", if x.tier <= 2 { 3 } else { 0 }),
            stat(pct1(x.wr), tr!("Winrate", "Win rate"), good(x.wr >= 0.5)),
            stat(pct1(x.pick), tr!("Part des choix", "Pick share"), 0),
            stat(d2(x.kd), "K/D", 0),
            stat((x.acs.round() as i64).to_string(), "ACS", 0),
            stat(pct1(x.hs), "Headshots", 0),
        ],
        None => vec![],
    };
    let mut on_maps: Vec<(&MapInfo, &str, &AgentRow, usize)> = m
        .by_map
        .iter()
        .filter_map(|(k, rows)| {
            let x = rows.iter().find(|x| x.id == m.id)?;
            let place = rows.iter().filter(|y| y.wr > x.wr).count() + 1;
            Some((d.places.get(k)?, k.as_str(), x, place))
        })
        .collect();
    on_maps.sort_by(|x, y| y.2.wr.total_cmp(&x.2.wr));
    let rows = on_maps
        .iter()
        .map(|(p, k, x, place)| {
            row(
                vec![iconed(&p.name, &p.icon), tier_cell(x.tier), toned(pct1(x.wr), good(x.wr >= 0.5)), txt(format!("{place}{}", if *place == 1 { "er" } else { "e" })), txt(pct1(x.pick)), txt(d2(x.kd)), txt((x.acs.round() as i64).to_string()), txt(fr(x.games))],
                format!("v-carte/{k}"),
            )
        })
        .collect();
    let mine = crate::page_valo::my_stats(a, |_, p| p.character_id.eq_ignore_ascii_case(&m.id));
    a.data().set_vagent(VAgentPage {
        loading: false,
        error: ss(""),
        name: ss(&ag.name),
        role: ss(&ag.role),
        role_icon: ss(&ag.role_icon),
        text: ss(&ag.text),
        portrait: ss(&ag.portrait),
        back: ss(&ag.back),
        tint: hex_color(&ag.tint),
        quick: ms(quick),
        mine: ms(mine),
        abilities: ms(ag.abilities.iter().map(|(k, n, t, i)| Ability { tier: 0, icon: ss(i), key: ss(k), name: ss(n), meta: ss(""), text: ss(crate::champ_tabs::clean(t)) }).collect()),
        cols: ms(vec![col(tr!("Carte", "Map"), 0.0), col("Tier", 60.0), col(tr!("Winrate", "Win rate"), 80.0), col(tr!("Place", "Position"), 70.0), col(tr!("Choix", "Pick rate"), 80.0), col("K/D", 70.0), col("ACS", 70.0), col(tr!("Parties", "Games"), 100.0)]),
        rows: ms(rows),
    });
}

pub fn open_maps(a: &mut App) {
    a.data().set_vmaps(VMapsData { loading: true, ..Default::default() });
    with_meta(a, render_maps, |a, e| a.data().set_vmaps(VMapsData { error: ss(e), ..Default::default() }));
}

fn render_maps(a: &mut App) {
    let Some(d) = a.valo.d.clone() else { return };
    let by = &a.valo.meta.by_map;
    let mut list: Vec<(&String, &MapInfo)> = d.places.iter().collect();
    list.sort_by(|x, y| x.1.name.cmp(&y.1.name));
    let card = |(id, p): (&String, &MapInfo)| {
        let best = by.get(id).map(|r| sorted(r, "wr", true)).unwrap_or_default();
        VMapCard { route: ss(format!("v-carte/{id}")), name: ss(&p.name), pic: ss(&p.splash), sub: ss(&p.sites), icons: ms(best.iter().filter_map(|x| d.agents.get(&x.id)).take(4).map(|x| ss(&x.icon)).collect()), mine: ss(crate::page_valo::map_record(a, &p.url)) }
    };
    let (on, off): (Vec<_>, Vec<_>) = list.into_iter().partition(|x| by.contains_key(x.0));
    a.data().set_vmaps(VMapsData { loading: by.is_empty(), error: ss(""), maps: ms(on.into_iter().map(card).collect()), others: ms(off.into_iter().map(card).collect()) });
}

pub fn open_map(a: &mut App, id: String) {
    a.valo.meta.map = id.to_lowercase();
    a.valo.meta.note.clear();
    a.data().set_vmap(VMapPage { loading: true, ..Default::default() });
    with_meta(a, render_map, |a, e| a.data().set_vmap(VMapPage { error: ss(e), ..Default::default() }));
    load_comps(a);
}

fn render_map(a: &mut App) {
    let Some(d) = a.valo.d.clone() else { return };
    let m = &a.valo.meta;
    let Some(p) = d.places.get(&m.map) else {
        a.data().set_vmap(VMapPage { error: ss(tr!("Cette carte n'existe pas.", "This map doesn't exist.")), ..Default::default() });
        return;
    };
    let rows = m.by_map.get(&m.map).map(|r| sorted(r, "wr", true)).unwrap_or_default();
    let mine = crate::page_valo::my_stats(a, |g, _| g.match_info.map_id == p.url);
    a.data().set_vmap(VMapPage {
        loading: false,
        error: ss(""),
        name: ss(&p.name),
        sub: ss(&p.sites),
        splash: ss(&p.splash),
        mini: ss(&p.mini),
        off: !m.by_map.is_empty() && rows.is_empty(),
        mine: ms(mine),
        callouts: ms(p.callouts.iter().map(|(x, y, n)| VCallout { x: *x as f32, y: *y as f32, name: ss(n) }).collect()),
        cols: ms(agent_cols(None)),
        rows: ms(agent_rows(&d, &rows)),
        comps_busy: m.busy,
        comps: ms(comps_view(&d, &m.comps, 6)),
    });
}

pub fn open_arms(a: &mut App) {
    let m = &mut a.valo.meta;
    m.arm_kind.clear();
    m.arm_sort = "cost".into();
    m.arm_desc = false;
    a.data().set_varms(VArms { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let d = vdata().await;
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match d {
                Ok(d) => {
                    a.valo.d = Some(d);
                    render_arms(a);
                }
                Err(e) => a.data().set_varms(VArms { error: ss(friendly_error(&e)), ..Default::default() }),
            }
        });
    });
}

pub fn shots(hp: f64, dmg: f64) -> i64 {
    if dmg > 0.0 {
        (hp / dmg).ceil() as i64
    } else {
        0
    }
}

fn render_arms(a: &mut App) {
    let Some(d) = a.valo.d.clone() else { return };
    let m = &a.valo.meta;
    let kills = crate::page_valo::my_weapon_kills(a);
    let guns: Vec<&Arm> = d.arms.iter().filter(|x| !x.ranges.is_empty()).collect();
    let mut kinds: Vec<&str> = guns.iter().map(|x| x.kind.as_str()).collect();
    kinds.sort();
    kinds.dedup();
    let mut tabs = vec![opt("varm:", tr!("Toutes", "All"), m.arm_kind.is_empty())];
    tabs.extend(kinds.iter().map(|k| opt(format!("varm:{k}"), k, m.arm_kind == *k)));
    let first = |x: &Arm| x.ranges.first().copied().unwrap_or_default();
    let last = |x: &Arm| x.ranges.last().copied().unwrap_or_default();
    let mine = |x: &Arm| kills.get(&x.id).copied().unwrap_or(0);
    let val = |x: &Arm| match m.arm_sort.as_str() {
        "head" => first(x).2,
        "body" => first(x).3,
        "rate" => x.rate,
        "mag" => x.mag as f64,
        "reload" => x.reload,
        "mine" => mine(x) as f64,
        _ => x.cost as f64,
    };
    let mut list: Vec<&Arm> = guns.into_iter().filter(|x| m.arm_kind.is_empty() || x.kind == m.arm_kind).collect();
    list.sort_by(|x, y| if m.arm_desc { val(y).total_cmp(&val(x)) } else { val(x).total_cmp(&val(y)) }.then(x.name.cmp(&y.name)));
    let th = |k: &str, l: &str, px: f32| sort_col(l, px, format!("varmsort:{k}"), m.arm_sort == k, m.arm_desc);
    let num = |v: f64| if (v - v.round()).abs() < 0.05 { format!("{v:.0}") } else { crate::lang::dec(format!("{v:.1}")) };
    let dmg = |x: &Arm, near: f64, far: f64| {
        let mut c = txt(if (near - far).abs() < 0.5 { num(near) } else { format!("{} → {}", num(near), num(far)) });
        let n = shots(150.0, near);
        c.sub = ss(format!("{n} {}{}", if matches!(x.kind.as_str(), "Fusils à pompe" | "Shotguns") || x.name == "Shorty" { tr!("tir", "shot") } else { tr!("balle", "bullet") }, crate::lang::s(n as usize)));
        c
    };
    let rows = list
        .iter()
        .map(|x| {
            let mut c = iconed(&x.name, &x.pic);
            c.kind = 7;
            c.sub = ss(&x.kind);
            let (f, l) = (first(x), last(x));
            row(vec![c, txt(if x.cost == 0 { tr!("Gratuit", "Free").into() } else { fr(x.cost) }), dmg(x, f.2, l.2), dmg(x, f.3, l.3), txt(format!("{} /s", num(x.rate))), txt(x.mag.to_string()), txt(format!("{} s", num(x.reload))), txt(if mine(x) > 0 { mine(x).to_string() } else { "–".into() })], "")
        })
        .collect();
    let cols = vec![col(tr!("Arme", "Weapon"), 0.0), th("cost", tr!("Prix", "Price"), 80.0), th("head", tr!("Tête", "Head"), 120.0), th("body", tr!("Corps", "Body"), 120.0), th("rate", tr!("Cadence", "Fire rate"), 90.0), th("mag", tr!("Chargeur", "Magazine"), 100.0), th("reload", tr!("Recharge", "Cooldown"), 100.0), th("mine", tr!("Tes frags", "Your kills"), 100.0)];
    a.data().set_varms(VArms { loading: false, error: ss(""), tabs: ms(tabs), cols: ms(cols), rows: ms(rows) });
}

pub fn open_coll(a: &mut App) {
    let m = &mut a.valo.meta;
    m.owned = None;
    m.own = "0".into();
    m.weapon.clear();
    m.rarity.clear();
    m.q.clear();
    m.shown = STEP;
    a.data().set_vcoll_q(ss(""));
    a.data().set_vcoll(VCollData { loading: true, ..Default::default() });
    let (gen, me) = (a.gen, a.vself.clone());
    spawn(async move {
        let d = vdata().await;
        let own = match me {
            Some(p) => v_owned(&p).await.ok(),
            None => None,
        };
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match d {
                Ok(d) => {
                    a.valo.d = Some(d);
                    if own.is_none() {
                        a.valo.meta.own = "2".into();
                    }
                    a.valo.meta.owned = own;
                    render_coll(a);
                }
                Err(e) => a.data().set_vcoll(VCollData { error: ss(friendly_error(&e)), ..Default::default() }),
            }
        });
    });
}

pub fn rarity(t: &str) -> Option<(&'static str, u32, usize)> {
    RARITY.iter().position(|x| x.0 == t).map(|i| (RARITY[i].1, RARITY[i].2, i + 1))
}

fn rarity_rank(t: &str) -> usize {
    RARITY.iter().position(|x| x.0 == t).map(|i| i + 1).unwrap_or(0)
}

fn render_coll(a: &mut App) {
    let Some(d) = a.valo.d.clone() else { return };
    let m = &a.valo.meta;
    let has = |k: &Skin| m.owned.as_ref().is_some_and(|o| k.levels.iter().any(|l| o.contains(l)));
    let owned = d.skins.iter().filter(|k| has(k)).count();
    let q = fold(m.q.trim());
    let mut list: Vec<(&Skin, bool)> = d
        .skins
        .iter()
        .map(|k| (k, has(k)))
        .filter(|(_, h)| match m.own.as_str() {
            "0" => *h,
            "1" => !*h,
            _ => true,
        })
        .filter(|(k, _)| (m.weapon.is_empty() || k.weapon == m.weapon) && (m.rarity.is_empty() || k.tier == m.rarity) && (q.is_empty() || fold(&k.name).contains(&q)))
        .collect();
    list.sort_by(|x, y| rarity_rank(&y.0.tier).cmp(&rarity_rank(&x.0.tier)).then_with(|| x.0.name.cmp(&y.0.name)));
    let (total, all) = (list.len(), d.skins.len());
    let skins = list
        .iter()
        .take(m.shown)
        .map(|(k, h)| {
            let r = RARITY.iter().find(|r| r.0 == k.tier);
            VSkin { video: ss(if k.video { format!("skin-video:{}", k.id) } else { String::new() }), pic: ss(&k.pic), name: ss(&k.name), sub: ss(r.map(|r| r.1).unwrap_or("")), color: slint::Color::from_argb_encoded(0xff000000 | r.map(|r| r.2).unwrap_or(0x9d95a3)), owned: *h || m.owned.is_none() }
        })
        .collect();
    let mut weapons = vec![opt("vskin-w:", tr!("Toutes les armes", "All weapons"), m.weapon.is_empty())];
    let mut arms: Vec<&Arm> = d.arms.iter().collect();
    arms.sort_by(|x, y| x.name.cmp(&y.name));
    weapons.extend(arms.iter().map(|w| opt(format!("vskin-w:{}", w.id), &w.name, m.weapon == w.id)));
    let mut tiers = vec![opt("vskin-r:", tr!("Toutes les raretés", "All rarities"), m.rarity.is_empty())];
    tiers.extend(RARITY.iter().rev().map(|(k, l, _)| opt(format!("vskin-r:{k}"), l, m.rarity == *k)));
    let picked = |l: &[Opt]| l.iter().find(|o| o.on).map(|o| o.label.clone()).unwrap_or_default();
    a.data().set_vcoll(VCollData {
        loading: false,
        error: ss(""),
        head: ss(if m.owned.is_some() { tf!("{owned} skins sur {}, {} %", "{owned} skins of {}, {}%", fr(all as i64), (owned as f64 / all.max(1) as f64 * 100.0).round()) } else { format!("{} skins", fr(all as i64)) }),
        note: ss(if m.owned.is_none() { tr!("Ouvre VALORANT une première fois pour voir tes skins : Kairo les garde ensuite, même jeu fermé. En attendant, voici tout le catalogue.", "Open VALORANT once to see your skins: Kairo then keeps them, even with the game closed. Meanwhile, here is the full catalog.") } else { "" }),
        own: ms(if m.owned.is_some() { [("0", tr!("Possédés", "Owned")), ("1", tr!("Manquants", "Missing")), ("2", tr!("Tout", "All"))].iter().map(|(k, l)| opt(format!("vskin-o:{k}"), l, m.own == *k)).collect() } else { vec![] }),
        weapon_label: picked(&weapons),
        weapons: ms(weapons),
        tier_label: picked(&tiers),
        tiers: ms(tiers),
        empty: total == 0,
        skins: ms(skins),
        more: ss(if total > m.shown { tf!("Afficher {} skins de plus", "Show {} more skins", (total - m.shown).min(STEP)) } else { String::new() }),
    });
}

pub fn best_on(a: &App, url: &str) -> Vec<AgentRow> {
    let Some(d) = &a.valo.d else { return vec![] };
    let Some(id) = d.places.iter().find(|p| p.1.url == url).map(|p| p.0) else { return vec![] };
    a.valo.meta.by_map.get(id).map(|r| sorted(r, "wr", true)).unwrap_or_default()
}

pub fn warm(a: &App, then: fn(&mut App)) {
    if !a.valo.meta.by_map.is_empty() {
        return;
    }
    let gen = a.gen;
    spawn(async move {
        let Ok(d) = vdata().await else { return };
        if let Ok(m) = by_map(&d).await {
            on_ui(move |a| {
                a.valo.meta.by_map = m;
                if a.gen == gen {
                    then(a);
                }
            });
        }
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "vskin-more" {
        a.valo.meta.shown += STEP;
        render_coll(a);
        return true;
    }
    let Some((k, v)) = key.split_once(':') else { return false };
    let m = &mut a.valo.meta;
    match k {
        "vmeta" => {
            m.tab = v.into();
            m.note.clear();
            m.busy = false;
            if v == "comps" {
                if m.map.is_empty() {
                    m.map = a.valo.d.as_ref().and_then(|d| rotation(d, &m.by_map).first().map(|x| x.0.clone())).unwrap_or_default();
                }
                load_comps(a);
            } else if v == "classement" {
                load_board(a);
            }
            render_agents(a);
        }
        "vmap" => {
            m.map = v.into();
            if m.tab == "comps" {
                load_comps(a);
            }
            render_agents(a);
        }
        "vregion" => {
            m.region = v.into();
            load_board(a);
            render_agents(a);
        }
        "vrole" => {
            m.role = v.into();
            render_agents(a);
        }
        "vsort" => {
            m.desc = if m.sort == v { !m.desc } else { true };
            m.sort = v.into();
            render_agents(a);
        }
        "varm" => {
            m.arm_kind = v.into();
            render_arms(a);
        }
        "varmsort" => {
            m.arm_desc = if m.arm_sort == v { !m.arm_desc } else { true };
            m.arm_sort = v.into();
            render_arms(a);
        }
        "vskin-o" | "vskin-w" | "vskin-r" | "vskin-q" => {
            match k {
                "vskin-o" => m.own = v.into(),
                "vskin-w" => m.weapon = v.into(),
                "vskin-r" => m.rarity = v.into(),
                _ => m.q = v.into(),
            }
            m.shown = STEP;
            render_coll(a);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_tiers() {
        let list: Vec<Value> = (0..20).map(|i| json!({"characterId": format!("A{i}"), "gameCount": 100, "wins": 100 - i, "kills": 10, "deaths": 5, "headShots": 1, "bodyShots": 1, "legShots": 2, "firstKills": 3, "firstDeaths": 2, "acs": 200})).collect();
        let r = parse_agents(&json!({"data": list}));
        assert_eq!(r[0].id, "a0");
        assert_eq!(r[0].tier, 1);
        assert_eq!(r[19].tier, 4);
        assert_eq!(r[0].kd, 2.0);
        assert_eq!(r[0].hs, 0.25);
        assert_eq!(r[0].pick, 0.05);
        assert_eq!(sorted(&r, "wr", false)[0].id, "a19");
    }

    #[test]
    fn comps_and_shots() {
        let c = parse_comps(&json!({"data": [{"characterIds": ["AB", "CD"], "pickCount": 10, "wins": 6, "defeats": 2, "draws": 2}]}));
        assert_eq!((c[0].agents[0].as_str(), c[0].picks, c[0].wr), ("ab", 10, 0.75));
        assert_eq!((shots(150.0, 160.0), shots(150.0, 40.0), shots(150.0, 0.0)), (1, 4, 0));
    }
}
