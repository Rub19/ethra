use crate::lang::Tr;
use crate::lol::*;
use crate::opgg::{call, opgg_build, pos_label, tier_label, Build, MetaRow};
use crate::page_profile::{col, iconed, row, toned, txt};
use crate::text::{fr, pct1};
use crate::{good, ms, on_ui, opt, spawn, ss, App, Cell, Col, Opt, TRow};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const TABS: [(&str, Tr); 8] = [("champions", Tr("Champions", "Champions")), ("items", Tr("Objets", "Items")), ("runes", Tr("Runes", "Runes")), ("duos", Tr("Duos", "Duos")), ("tricks", Tr("One-tricks", "One-tricks")), ("stats", Tr("Stats", "Stats")), ("patch", Tr("Patch", "Patch")), ("neuf", Tr("Nouveautés", "What's new"))];
pub const REGIONS: [(&str, &str); 5] = [("euw", "EUW"), ("eune", "EUNE"), ("na", "NA"), ("kr", "KR"), ("br", "BR")];
const SAMPLE: usize = 6;

#[derive(Clone, Default)]
pub struct Duo {
    adc: i64,
    sup: i64,
    play: i64,
    win: f64,
    tier: i64,
}

#[derive(Clone, Default)]
pub struct Trick {
    rank: i64,
    name: String,
    tag: String,
    tier: String,
    lp: i64,
    play: i64,
    win: i64,
    kda: f64,
}

#[derive(Default)]
struct Cache {
    builds: Option<Vec<(i64, Build)>>,
    duos: Option<Vec<Duo>>,
    tricks: HashMap<String, Vec<Trick>>,
    fresh: Option<Vec<Fresh>>,
    busy: Vec<String>,
    gen: u64,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

pub fn forget() {
    *CACHE.lock().unwrap() = None;
}

fn with<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    f(CACHE.lock().unwrap().get_or_insert_with(Default::default))
}

impl Cache {
    fn forget_empty(&mut self, gen: u64) {
        if self.gen == gen {
            return;
        }
        self.gen = gen;
        self.builds.take_if(|v| v.is_empty());
        self.duos.take_if(|v| v.is_empty());
        self.fresh.take_if(|v| v.is_empty());
        self.tricks.retain(|_, v| !v.is_empty());
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fresh {
    pub kind: &'static str,
    pub name: String,
    pub icon: String,
    pub sub: String,
    pub route: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thing {
    id: Option<i64>,
    is_base: Option<bool>,
    name: Option<String>,
    #[serde(rename = "nameTRA")]
    name_tra: Option<String>,
    rarity: Option<String>,
    price_total: Option<i64>,
    tile_path: Option<String>,
    square_portrait_path: Option<String>,
    augment_small_icon_path: Option<String>,
    icon_path: Option<String>,
}

fn news(kind: &'static str, now: &[Thing], old: &[Thing]) -> Vec<Fresh> {
    let was: std::collections::HashSet<i64> = old.iter().filter_map(|x| x.id).collect();
    if was.is_empty() {
        return vec![];
    }
    let first = |l: &[&Option<String>]| l.iter().filter_map(|p| p.as_deref()).map(str::trim).find(|p| !p.is_empty()).unwrap_or_default().to_string();
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<Fresh> = now
        .iter()
        .filter(|x| x.id.is_some_and(|id| id > 0 && !was.contains(&id)) && x.is_base != Some(true))
        .map(|x| {
            let id = x.id.unwrap_or(0);
            let champ = match kind {
                "Skin" => id / 1000,
                "Champion" => id,
                _ => 0,
            };
            let icon = first(&[&x.tile_path, &x.square_portrait_path, &x.augment_small_icon_path, &x.icon_path]);
            let sub = if kind == "Augment" { crate::ov_extra::RARITIES.iter().find(|r| x.rarity.as_deref() == Some(r.0)).map(|r| r.1.to_string()).unwrap_or_default() } else if kind == tr!("Objet", "Item") { x.price_total.filter(|p| *p > 0).map(|p| tf!("{} or", "{} gold", fr(p))).unwrap_or_default() } else { String::new() };
            Fresh { kind, name: first(&[&x.name, &x.name_tra]), icon: crate::collection::cd(&icon), sub, route: if champ > 0 { format!("champion/{champ}") } else { String::new() } }
        })
        .filter(|f| !f.name.is_empty() && !f.name.contains('@') && seen.insert(f.name.clone()))
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn before(list: &Value, v: &str) -> Option<String> {
    let short = |x: &str| x.split('.').take(2).collect::<Vec<_>>().join(".");
    list.as_array()?.iter().filter_map(|x| x.as_str()).map(short).find(|x| *x != short(v) && x.starts_with(|c: char| c.is_ascii_digit()))
}

async fn load_fresh(d: &Arc<DD>) -> Vec<Fresh> {
    let Ok(all) = crate::net::json_url("https://ddragon.leagueoflegends.com/api/versions.json").await else { return vec![] };
    let Some(old) = before(&all, &d.v) else { return vec![] };
    let mut set = tokio::task::JoinSet::new();
    for (i, (kind, file)) in [("Champion", "champion-summary"), ("Augment", "cherry-augments"), (tr!("Objet", "Item"), "items"), ("Skin", "skins")].into_iter().enumerate() {
        let url = |p: &str| format!("https://raw.communitydragon.org/{p}/plugins/rcp-be-lol-game-data/global/{}/v1/{file}.json", crate::lang::cdragon());
        let (a, b) = (url("latest"), url(&old));
        set.spawn(async move {
            let (now, was) = tokio::join!(crate::collection::light::<Thing>(&a, false), crate::collection::light::<Thing>(&b, false));
            (i, now.and_then(|n| was.map(|w| news(kind, &n, &w))).unwrap_or_default())
        });
    }
    let mut parts = set.join_all().await;
    parts.sort_by_key(|x| x.0);
    parts.into_iter().flat_map(|x| x.1).collect()
}

pub struct Out {
    pub cols: Vec<Col>,
    pub rows: Vec<TRow>,
    pub loading: bool,
    pub note: String,
    pub champ_opts: Vec<Opt>,
    pub champ_label: String,
    pub region_opts: Vec<Opt>,
}

pub fn icons(list: Vec<String>) -> Cell {
    let mut c = txt("");
    c.kind = 2;
    c.icons = ms(list.into_iter().map(ss).collect());
    c
}

fn tier_cell(t: i64) -> Cell {
    let mut c = txt(tier_label(t));
    c.kind = 1;
    c.tone = t.clamp(1, 4) as i32;
    c
}

fn top_by_role(rows: &[MetaRow], role: &str, n: usize) -> Vec<MetaRow> {
    let mut v: Vec<MetaRow> = rows.iter().filter(|r| r.position == role && r.champ != 0).cloned().collect();
    v.sort_by(|a, b| b.pick_rate.total_cmp(&a.pick_rate));
    v.truncate(n);
    v
}

async fn load_builds(d: &Arc<DD>, rows: &[MetaRow]) -> Vec<(i64, Build)> {
    let mut set = tokio::task::JoinSet::new();
    let gate = Arc::new(tokio::sync::Semaphore::new(10));
    for r in ["top", "jungle", "mid", "adc", "support"].iter().flat_map(|p| top_by_role(rows, p, SAMPLE)) {
        let (d, gate) = (d.clone(), gate.clone());
        set.spawn(async move {
            let _p = gate.acquire().await.ok()?;
            Some((r.champ, opgg_build(&d, r.champ, Some(&r.position), "ranked", "all").await.ok()??))
        });
    }
    let mut out: Vec<(i64, Build)> = set.join_all().await.into_iter().flatten().collect();
    out.sort_by_key(|x| x.0);
    out
}

async fn load_duos(d: &Arc<DD>, rows: &[MetaRow]) -> Vec<Duo> {
    let mut set = tokio::task::JoinSet::new();
    for r in top_by_role(rows, "adc", 8) {
        let Some(c) = d.champs.get(&r.champ) else { continue };
        let args = json!({"champion": board_key(&c.id), "my_position": "adc", "synergy_position": "support"});
        set.spawn(async move {
            let v = call("lol_get_champion_synergies", args).await.unwrap_or(Value::Null);
            v["data"]["synergies"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| Duo { adc: r.champ, sup: s["synergy_champion_id"].as_i64().unwrap_or(0), play: s["play"].as_i64().unwrap_or(0), win: s["win_rate"].as_f64().unwrap_or(0.0), tier: s["synergy_tier_data"]["tier"].as_i64().unwrap_or(0) })
                .filter(|x| x.sup != 0 && x.play >= 300)
                .collect::<Vec<_>>()
        });
    }
    set.join_all().await.into_iter().flatten().collect()
}

pub async fn warm() {
    let Ok(d) = crate::lol::ddragon().await else { return };
    let Ok(rows) = crate::opgg::meta(&d).await else { return };
    let _ = tokio::join!(crate::page_matchups::warm(&d), crate::collection::catalog(), load_duos(&d, &rows), call("tft_list_meta_decks", json!({})), call("valorant_list_agent_statistics", json!({})));
    load_builds(&d, &rows).await;
    let fresh = load_fresh(&d).await;
    if !fresh.is_empty() {
        with(|c| c.fresh = Some(fresh));
    }
}

fn fetch(a: &App, what: &str, rows: &[MetaRow], champ: i64, region: &str) {
    let key = format!("{what}:{champ}:{region}");
    if with(|c| c.busy.contains(&key)) {
        return;
    }
    with(|c| c.busy.push(key.clone()));
    let Some(d) = a.d.clone() else { return };
    let rows = rows.to_vec();
    let region = region.to_string();
    spawn(async move {
        match what_key(&key) {
            "builds" => {
                let out = load_builds(&d, &rows).await;
                with(|c| c.builds = Some(out));
            }
            "neuf" => {
                let out = load_fresh(&d).await;
                with(|c| c.fresh = Some(out));
            }
            "duos" => {
                let out = load_duos(&d, &rows).await;
                with(|c| c.duos = Some(out));
            }
            _ => {
                let Some(c) = d.champs.get(&champ) else { return };
                let v = call("lol_list_champion_leaderboard", json!({"champion": board_key(&c.id), "region": region})).await.unwrap_or(Value::Null);
                let list = parse_tricks(&v);
                with(|c| {
                    c.tricks.insert(format!("{champ}:{region}"), list);
                });
            }
        }
        with(|c| c.busy.retain(|k| k != &key));
        on_ui(|a| crate::page_builds::rerender_tier(a));
    });
}

fn what_key(k: &str) -> &str {
    k.split(':').next().unwrap_or("")
}

pub fn board_key(id: &str) -> String {
    match id {
        "MonkeyKing" => return "WUKONG".into(),
        "Nunu" => return "NUNU_WILLUMP".into(),
        "Renata" => return "RENATA_GLASC".into(),
        "KogMaw" | "RekSai" => return id.to_uppercase(),
        _ => {}
    }
    let mut out = String::new();
    let mut low = false;
    for ch in id.chars() {
        if low && ch.is_ascii_uppercase() {
            out.push('_');
        }
        low = ch.is_ascii_lowercase();
        out.push(ch.to_ascii_uppercase());
    }
    out
}

pub fn parse_tricks(v: &Value) -> Vec<Trick> {
    let board = if v["leaderboard"].is_array() { &v["leaderboard"] } else { &v["data"]["leaderboard"] };
    board
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let s = &x["summoner"];
            let st = &x["most_champion_stat"];
            let solo = s["league_stats"].as_array().and_then(|l| l.iter().find(|q| q["game_type"].as_str().is_some_and(|g| g.contains("SOLO"))).or(l.first())).cloned().unwrap_or(Value::Null);
            let ti = &solo["tier_info"];
            let n = |k: &str| st[k].as_f64().unwrap_or(0.0);
            Trick {
                rank: x["rank"].as_i64().unwrap_or(0),
                name: s["game_name"].as_str().unwrap_or_default().into(),
                tag: s["tagline"].as_str().unwrap_or_default().into(),
                tier: ti["tier"].as_str().unwrap_or_default().into(),
                lp: ti["lp"].as_i64().unwrap_or(0),
                play: n("play") as i64,
                win: n("win") as i64,
                kda: (n("kill") + n("assist")) / n("death").max(1.0),
            }
        })
        .filter(|t| !t.name.is_empty())
        .collect()
}

pub fn trick_table(d: &DD, champ: i64, list: &[Trick]) -> (Vec<Col>, Vec<TRow>) {
    let cols = vec![col("#", 44.0), col(tr!("Joueur", "Player"), 0.0), col(tr!("Rang", "Rank"), 190.0), col(tr!("Parties", "Games"), 90.0), col(tr!("Winrate", "Win rate"), 90.0), col("KDA", 70.0)];
    let rows = list
        .iter()
        .map(|t| {
            let rate = t.win as f64 / t.play.max(1) as f64;
            row(vec![toned(t.rank.to_string(), 4), iconed(format!("{}#{}", t.name, t.tag), img_champ(d, champ)), iconed(format!("{} {} LP", title_tier(&t.tier), t.lp), img_emblem(&t.tier)), txt(t.play.to_string()), toned(pct1(rate), good(rate >= 0.5)), txt(crate::text::d2(t.kda))], "")
        })
        .collect();
    (cols, rows)
}

pub fn render(a: &App, tab: &str, rows: &[MetaRow], pos: &str, champ: i64, region: &str) -> Out {
    with(|c| c.forget_empty(a.gen));
    let d = a.d.clone().expect("dd");
    let name = |id: i64| d.champs.get(&id).map(|c| c.name.clone()).unwrap_or_default();
    let in_pos = |r: &&MetaRow| pos == "all" || r.position == pos;
    let mut out = Out { cols: vec![], rows: vec![], loading: false, note: String::new(), champ_opts: vec![], champ_label: String::new(), region_opts: vec![] };
    let link = |id: i64, p: &str| format!("champion/{id}/{p}");
    match tab {
        "items" | "runes" => {
            let Some(builds) = with(|c| c.builds.clone()) else {
                out.loading = true;
                fetch(a, "builds", rows, 0, "");
                return out;
            };
            let mut agg: HashMap<i64, (f64, f64, HashMap<i64, f64>)> = HashMap::new();
            let mut total = 0.0;
            for (champ, b) in builds.iter().filter(|(_, b)| pos == "all" || b.position == pos) {
                let Some(x) = &b.extra else { continue };
                let g = b.games as f64;
                total += g;
                let mut add = |id: i64, w: f64, win: f64| {
                    if id == 0 || w <= 0.0 {
                        return;
                    }
                    let e = agg.entry(id).or_default();
                    e.0 += w;
                    e.1 += w * win;
                    *e.2.entry(*champ).or_default() += w;
                };
                if tab == "runes" {
                    add(b.perks.first().copied().unwrap_or(0), g * x.rune_pick.max(0.01), x.rune_win);
                } else {
                    let mut seen = std::collections::HashSet::new();
                    for o in x.core_opt.iter().chain(x.boots_opt.iter()).chain(x.fourth.iter()).chain(x.fifth.iter()).chain(x.sixth.iter()) {
                        for id in &o.ids {
                            if d.items.get(id).is_some_and(|i| i.total >= 900 || i.tags.iter().any(|t| t == "Boots")) && seen.insert((*id, o.pick.to_bits())) {
                                add(*id, g * o.pick, o.win);
                            }
                        }
                    }
                }
            }
            let mut list: Vec<(i64, f64, f64, Vec<i64>)> = agg
                .into_iter()
                .map(|(id, (w, ww, ch))| {
                    let mut c: Vec<(i64, f64)> = ch.into_iter().collect();
                    c.sort_by(|a, b| b.1.total_cmp(&a.1));
                    (id, w / total.max(1.0), ww / w.max(1e-9), c.into_iter().take(6).map(|x| x.0).collect())
                })
                .collect();
            list.sort_by(|a, b| b.1.total_cmp(&a.1));
            list.truncate(40);
            out.cols = vec![col("#", 44.0), col(if tab == "runes" { tr!("Rune clé", "Keystone") } else { tr!("Objet", "Item") }, 0.0), col(tr!("Présence", "Pick rate"), 100.0), col(tr!("Winrate", "Win rate"), 90.0), col(tr!("Coût", "Cost"), 80.0), col(tr!("Champions qui le prennent", "Champions who take it"), 230.0)];
            if tab == "runes" {
                out.cols.remove(4);
            }
            out.rows = list
                .iter()
                .enumerate()
                .map(|(i, (id, share, win, champs))| {
                    let (label, pic) = if tab == "runes" { (d.runes.get(id).map(|r| r.name.clone()).unwrap_or_default(), img_rune(&d, *id)) } else { (d.items.get(id).map(|x| x.name.clone()).unwrap_or_default(), img_item(&d, *id)) };
                    let mut cells = vec![toned((i + 1).to_string(), 4), iconed(label, pic), txt(pct1(*share)), toned(pct1(*win), good(*win >= 0.5)), txt(d.items.get(id).map(|x| fr(x.total)).unwrap_or_default()), icons(champs.iter().map(|c| img_champ(&d, *c)).collect())];
                    if tab == "runes" {
                        cells.remove(4);
                    }
                    row(cells, champs.first().map(|c| format!("champion/{c}")).unwrap_or_default())
                })
                .collect();
            out.note = tf!("Calculé sur les {} champions les plus joués de chaque rôle, d'après OP.GG.", "Computed from the {} most played champions of each role, from OP.GG.", SAMPLE);
        }
        "duos" => {
            let Some(mut duos) = with(|c| c.duos.clone()) else {
                out.loading = true;
                fetch(a, "duos", rows, 0, "");
                return out;
            };
            duos.sort_by(|a, b| b.win.total_cmp(&a.win));
            out.cols = vec![col("#", 44.0), col("Duo", 90.0), col(tr!("Tireur", "Marksman"), 0.0), col("Support", 0.0), col("Tier", 80.0), col(tr!("Winrate", "Win rate"), 90.0), col(tr!("Parties", "Games"), 100.0)];
            out.rows = duos.iter().take(40).enumerate().map(|(i, x)| row(vec![toned((i + 1).to_string(), 4), icons(vec![img_champ(&d, x.adc), img_champ(&d, x.sup)]), txt(name(x.adc)), txt(name(x.sup)), tier_cell(x.tier), toned(pct1(x.win), good(x.win >= 0.5)), txt(fr(x.play))], link(x.adc, "adc"))).collect();
            out.note = tr!("Les supports les mieux associés aux tireurs les plus joués, avec au moins 300 parties ensemble.", "The supports that pair best with the most played marksmen, with at least 300 games together.").into();
        }
        "tricks" => {
            let mut champs: Vec<&MetaRow> = rows.iter().filter(|r| r.champ != 0).collect();
            champs.sort_by(|a, b| b.pick_rate.total_cmp(&a.pick_rate));
            let mut seen = std::collections::HashSet::new();
            champs.retain(|r| seen.insert(r.champ));
            let champ = if champ != 0 { champ } else { champs.first().map(|r| r.champ).unwrap_or(0) };
            let mut sorted: Vec<i64> = d.champs.keys().copied().collect();
            sorted.sort_by_key(|id| name(*id));
            out.champ_opts = sorted.iter().map(|id| {
                let mut o = opt(format!("ttrick:{id}"), name(*id), *id == champ);
                o.icon = ss(img_champ(&d, *id));
                o
            }).collect();
            out.champ_label = name(champ);
            out.region_opts = REGIONS.iter().map(|(k, l)| opt(format!("tregion:{k}"), l, *k == region)).collect();
            let Some(list) = with(|c| c.tricks.get(&format!("{champ}:{region}")).cloned()) else {
                out.loading = true;
                fetch(a, "tricks", rows, champ, region);
                return out;
            };
            (out.cols, out.rows) = trick_table(&d, champ, &list);
            out.note = tf!("Les meilleurs joueurs {} de {} sur ce champion, d'après OP.GG.", "The best {} players of {} on this champion, from OP.GG.", REGIONS.iter().find(|r| r.0 == region).map(|r| r.1).unwrap_or(""), name(champ));
        }
        "neuf" => {
            let Some(list) = with(|c| c.fresh.clone()) else {
                out.loading = true;
                fetch(a, "neuf", rows, 0, "");
                return out;
            };
            let added: Vec<String> = [("Champion", "champion"), ("Augment", "augment"), (tr!("Objet", "Item"), tr!("objet", "item")), ("Skin", "skin")].iter().map(|(k, word)| (list.iter().filter(|f| f.kind == *k).count(), word)).filter(|x| x.0 > 0).map(|(n, word)| format!("{n} {word}{}", crate::lang::s(n as usize))).collect();
            out.cols = vec![col("Type", 120.0), col(tr!("Nom", "Name"), 0.0), col(tr!("Détail", "Detail"), 180.0)];
            out.rows = list.iter().take(150).map(|f| row(vec![toned(f.kind, 4), iconed(&f.name, &f.icon), txt(if f.sub.is_empty() { f.route.strip_prefix("champion/").and_then(|c| c.parse().ok()).map(&name).unwrap_or_default() } else { f.sub.clone() })], &f.route)).collect();
            out.note = if list.is_empty() { tr!("Rien de nouveau trouvé par rapport au patch précédent.", "Nothing new found compared to the previous patch.").into() } else { tf!("Ajoutés depuis le patch précédent : {}. La liste se met à jour toute seule.", "Added since the previous patch: {}. The list updates on its own.", added.join(", ")) };
        }
        "stats" => {
            let list: Vec<&MetaRow> = rows.iter().filter(in_pos).filter(|r| r.champ != 0 && r.pick_rate >= 0.005).collect();
            let best = |f: &dyn Fn(&MetaRow) -> f64, low: bool| -> Option<&MetaRow> { list.iter().copied().max_by(|a, b| if low { f(b).total_cmp(&f(a)) } else { f(a).total_cmp(&f(b)) }) };
            let worst = tr!("Pire taux de victoire", "Lowest win rate");
            let lines: Vec<(&str, Option<&MetaRow>, Box<dyn Fn(&MetaRow) -> String>)> = vec![
                (tr!("Meilleur taux de victoire", "Highest win rate"), best(&|r| r.win_rate, false), Box::new(|r| pct1(r.win_rate))),
                (worst, best(&|r| r.win_rate, true), Box::new(|r| pct1(r.win_rate))),
                (tr!("Le plus joué", "Most played"), best(&|r| r.pick_rate, false), Box::new(|r| tf!("{} des parties", "{} of games", pct1(r.pick_rate)))),
                (tr!("Le plus banni", "Most banned"), best(&|r| r.ban_rate, false), Box::new(|r| tf!("{} des parties", "{} of games", pct1(r.ban_rate)))),
                (tr!("Meilleur KDA", "Best KDA"), best(&|r| r.kda, false), Box::new(|r| crate::text::d2(r.kda))),
                (tr!("Le plus de parties", "Most games"), best(&|r| r.play as f64, false), Box::new(|r| fr(r.play))),
            ];
            out.cols = vec![col("Record", 240.0), col("Champion", 0.0), col(tr!("Rôle", "Role"), 120.0), col(tr!("Valeur", "Value"), 220.0)];
            out.rows = lines
                .into_iter()
                .filter_map(|(l, r, v)| r.map(|r| row(vec![txt(l), iconed(name(r.champ), img_champ(&d, r.champ)), txt(pos_label(&r.position)), toned(v(r), if l == worst { 2 } else { 1 })], link(r.champ, &r.position))))
                .collect();
            for p in ["top", "jungle", "mid", "adc", "support"] {
                let l: Vec<&&MetaRow> = list.iter().filter(|r| r.position == p).collect();
                if l.is_empty() {
                    continue;
                }
                let avg = l.iter().map(|r| r.win_rate).sum::<f64>() / l.len() as f64;
                let top = l.iter().min_by(|a, b| a.tier.cmp(&b.tier).then(a.rank.cmp(&b.rank))).unwrap();
                out.rows.push(row(vec![txt(tf!("Meilleur {}", "Best {}", pos_label(p).to_lowercase())), iconed(name(top.champ), img_champ(&d, top.champ)), txt(pos_label(p)), toned(tf!("rôle à {} en moyenne", "role at {} on average", pct1(avg)), 4)], link(top.champ, p)));
            }
            out.note = tr!("Records du patch en cours, parmi les champions joués dans au moins 0,5 % des parties.", "Current patch records, among champions played in at least 0.5% of games.").into();
        }
        _ => {
            let mut list: Vec<&MetaRow> = rows.iter().filter(in_pos).filter(|r| r.champ != 0 && r.rank_prev != 0 && r.rank_prev != r.rank).collect();
            list.sort_by_key(|r| -(r.rank_prev - r.rank).abs());
            out.cols = vec![col(tr!("Sens", "Trend"), 90.0), col("Champion", 0.0), col(tr!("Rôle", "Role"), 120.0), col(tr!("Place", "Position"), 110.0), col("Tier", 80.0), col(tr!("Winrate", "Win rate"), 90.0)];
            out.rows = list
                .iter()
                .take(40)
                .map(|r| {
                    let delta = r.rank_prev - r.rank;
                    let mut m = toned(delta.abs().to_string(), if delta > 0 { 1 } else { 2 });
                    m.kind = 6;
                    row(vec![m, iconed(name(r.champ), img_champ(&d, r.champ)), txt(pos_label(&r.position)), txt(format!("{} → {}", r.rank_prev, r.rank)), tier_cell(r.tier), toned(pct1(r.win_rate), good(r.win_rate >= 0.5))], link(r.champ, &r.position))
                })
                .collect();
            out.note = tr!("Les plus gros changements de place dans la tier list depuis le patch précédent.", "The biggest tier list moves since the previous patch.").into();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn empty_answers_are_retried_on_the_next_page() {
        let mut c = super::Cache { duos: Some(vec![]), builds: Some(vec![(1, Default::default())]), gen: 4, ..Default::default() };
        c.forget_empty(4);
        assert!(c.duos.is_some());
        c.forget_empty(5);
        assert!(c.duos.is_none() && c.builds.is_some());
    }

    #[test]
    fn new_things() {
        use serde_json::{json, Value};
        assert_eq!(super::before(&json!(["16.24.1", "16.23.1"]), "16.24.1").as_deref(), Some("16.23"));
        assert_eq!(super::before(&json!(["17.1.1", "16.24.1"]), "17.1.1").as_deref(), Some("16.24"));
        let list = |v: Value| crate::collection::rows::<super::Thing>(v.to_string().as_bytes()).unwrap();
        let now = list(json!({"1000": {"id": 1000, "isBase": true, "name": "Annie"}, "1001": {"id": 1001, "name": "Vieux"}, "1002": {"id": 1002, "name": "Neuf", "tilePath": "/lol-game-data/assets/A.jpg"}}));
        let n = super::news("Skin", &now, &list(json!({"1001": {"id": 1001}})));
        assert_eq!((n.len(), n[0].name.as_str(), n[0].route.as_str()), (1, "Neuf", "champion/1"));
        assert!(n[0].icon.ends_with("default/a.jpg"));
        assert!(super::news("Skin", &now, &[]).is_empty());
    }

    #[test]
    fn leaderboard_names() {
        for (id, key) in [("Ahri", "AHRI"), ("MissFortune", "MISS_FORTUNE"), ("JarvanIV", "JARVAN_IV"), ("KSante", "KSANTE"), ("KogMaw", "KOGMAW"), ("MonkeyKing", "WUKONG"), ("Nunu", "NUNU_WILLUMP")] {
            assert_eq!(super::board_key(id), key);
        }
    }

    #[test]
    fn tricks_from_leaderboard() {
        let v = serde_json::json!({"leaderboard": [{"rank": 1, "summoner": {"game_name": "Pro", "tagline": "EUW", "league_stats": [{"game_type": "SOLORANKED", "tier_info": {"tier": "CHALLENGER", "lp": 1200}}]}, "most_champion_stat": {"play": 100, "win": 60, "kill": 500, "death": 250, "assist": 500}}]});
        let t = super::parse_tricks(&v);
        assert_eq!((t[0].name.as_str(), t[0].lp, t[0].play, t[0].kda), ("Pro", 1200, 100, 4.0));
    }
}
