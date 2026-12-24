use crate::bilan::{fact, Fact};
use crate::history::{is_remake, Game};
use crate::lol::*;
use crate::opgg::{call, main_position, pos_label, POS_LABEL};
use crate::page_profile::{col, iconed, row, toned, txt};
use crate::text::pct0;
use crate::{good, ms, on_ui, opt, refill, spawn, ss, App, MatchupsData, MuChamp, TRow};
use serde_json::{json, Value};
use slint::{Model, ModelRc};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

const DEFAULT_CHAMP: i64 = 103;
const LANES: usize = 6;
const GAP: f64 = 0.045;
const DUEL_GAMES: usize = 100;

#[derive(Default)]
struct Notebook {
    champ: i64,
    foe: i64,
    facts: Option<Vec<Fact>>,
}

thread_local! {
    static BOOK: RefCell<Notebook> = RefCell::default();
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foe {
    pub champ: i64,
    pub play: i64,
    pub win: i64,
}

impl Foe {
    fn rate(&self) -> f64 {
        self.win as f64 / self.play.max(1) as f64
    }
}

pub fn parse_foes(v: &Value) -> Vec<Foe> {
    let i = |x: &Value| x.as_i64().unwrap_or(0);
    v.as_array().into_iter().flatten().map(|x| Foe { champ: i(&x["champion_id"]), play: i(&x["play"]), win: i(&x["win"]) }).filter(|f| f.play > 0).collect()
}

fn ints(v: &Value) -> Vec<i64> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_i64()).collect()
}

fn verdict(rate: f64) -> i32 {
    if rate >= 0.52 {
        1
    } else if rate <= 0.48 {
        2
    } else {
        0
    }
}

pub fn cloud(foes: &[Foe]) -> Vec<(i64, f64, usize)> {
    let span = foes.iter().map(|f| (f.rate() - 0.5).abs()).fold(0.03, f64::max);
    let mut sorted: Vec<&Foe> = foes.iter().collect();
    sorted.sort_by(|a, b| a.rate().total_cmp(&b.rate()));
    let mut last = [f64::MIN; LANES];
    sorted
        .into_iter()
        .map(|f| {
            let x = (0.5 + (f.rate() - 0.5) / (2.0 * span)).clamp(0.0, 1.0);
            let lane = (0..LANES).find(|&l| x - last[l] >= GAP).unwrap_or_else(|| (0..LANES).min_by(|&a, &b| last[a].total_cmp(&last[b])).unwrap_or(0));
            last[lane] = x;
            (f.champ, x, lane)
        })
        .collect()
}

fn my_main() -> Option<i64> {
    let games: Vec<Game> = crate::store::keys_with("rw-games-").iter().filter_map(|k| crate::store::load::<Vec<Game>>(k)).max_by_key(|l| l.len())?;
    let mut count: HashMap<i64, usize> = HashMap::new();
    for g in &games {
        *count.entry(g.me().champion_id).or_default() += 1;
    }
    count.into_iter().max_by_key(|x| x.1).map(|x| x.0)
}

pub async fn own_facts(puuid: &str, champ: i64) -> Vec<Fact> {
    let kept: Vec<Game> = crate::store::load(&format!("rw-games-{puuid}")).unwrap_or_default();
    let gate = Arc::new(tokio::sync::Semaphore::new(6));
    let mut set = tokio::task::JoinSet::new();
    for g in kept.into_iter().filter(|g| g.map_id == 11 && !is_remake(g) && g.me().champion_id == champ).take(DUEL_GAMES) {
        let (gate, puuid) = (gate.clone(), puuid.to_string());
        set.spawn(async move {
            let _p = gate.acquire().await.ok()?;
            let full = game_details(g.game_id).await.ok()?;
            Some(fact(&g, &puuid, Some(full), &[]))
        });
    }
    let mut out = vec![];
    while let Some(r) = set.join_next().await {
        out.extend(r.ok().flatten());
    }
    out
}

fn fill_duel(a: &App, m: &mut MatchupsData) {
    let (duel, read) = BOOK.with(|b| {
        let b = b.borrow();
        (crate::suivi::duel(b.facts.as_deref().unwrap_or(&[]), b.champ, b.foe), b.facts.is_some())
    });
    let key = format!("duel-note:{}:{}:", duel.champ, duel.foe);
    if a.data().get_matchups().duel_key != key.as_str() {
        a.data().set_duel_note(ss(&duel.note));
    }
    m.duel_key = ss(key);
    m.duel = duel.card(&m.champ_name, &m.opp.name);
    if !read {
        m.duel.text = ss(tr!("Lecture de tes parties…", "Reading your games…"));
    }
    if m.duel.todo == duel.note.as_str() {
        m.duel.todo = ss("");
    }
    m.feels = ms(duel.feels());
}

fn keep_rows(old: ModelRc<TRow>, new: ModelRc<TRow>) -> ModelRc<TRow> {
    if old.row_count() != new.row_count() {
        return new;
    }
    for (i, (x, y)) in old.iter().zip(new.iter()).enumerate() {
        if x.route != y.route || x.me != y.me || !x.cells.iter().eq(y.cells.iter()) {
            old.set_row_data(i, y);
        }
    }
    old
}

fn show(a: &App, champ: i64, opp: Option<i64>, mut m: MatchupsData) {
    let old = a.data().get_matchups();
    m.rows = keep_rows(old.rows, m.rows);
    m.cloud = refill(old.cloud, m.cloud.iter().collect());
    m.positions = refill(old.positions, m.positions.iter().collect());
    if let Some(foe) = opp {
        BOOK.with(|b| {
            let mut b = b.borrow_mut();
            if b.champ != champ {
                b.facts = None;
            }
            (b.champ, b.foe) = (champ, foe);
        });
        fill_duel(a, &mut m);
    }
    a.data().set_matchups(m);
}

pub fn refresh(a: &mut App) {
    let mut m = a.data().get_matchups();
    if a.page() != "matchups" || m.duel_key.is_empty() {
        return;
    }
    fill_duel(a, &mut m);
    a.data().set_matchups(m);
}

fn read_duels(a: &App, champ: i64) {
    let puuid = a.self_.as_ref().map(|s| s.puuid.clone());
    spawn(async move {
        let puuid = match puuid {
            Some(p) => p,
            None => me().await.map(|s| s.puuid).unwrap_or_default(),
        };
        let facts = own_facts(&puuid, champ).await;
        on_ui(move |a| {
            let same = BOOK.with(|b| {
                let mut b = b.borrow_mut();
                let same = b.champ == champ;
                if same {
                    b.facts = Some(facts);
                }
                same
            });
            if same {
                refresh(a);
            }
        });
    });
}

pub async fn warm(d: &DD) {
    let champ = my_main().unwrap_or(DEFAULT_CHAMP);
    let Ok(pos) = main_position(d, champ).await else { return };
    let key = |id: i64| d.champs.get(&id).map(|c| crate::meta_tabs::board_key(&c.id)).unwrap_or_default();
    let ask = |o: i64| call("lol_get_lane_matchup_guide", json!({"my_champion": key(champ), "opponent_champion": key(o), "position": pos, "lang": crate::lang::riot()}));
    let Ok(first) = ask(champ).await else { return };
    if let Some(f) = parse_foes(&first["data"]["counters"]).iter().max_by_key(|f| f.play) {
        let _ = ask(f.champ).await;
    }
}

pub fn open(a: &mut App, champ: Option<i64>, pos: Option<String>, opp: Option<i64>) {
    let same = champ.and_then(|c| a.d.as_ref()?.champs.get(&c).map(|c| c.name.clone())).is_some_and(|n| a.data().get_matchups().champ_name == n.as_str());
    if !same {
        a.data().set_matchups(MatchupsData { loading: true, ..Default::default() });
    }
    let gen = a.gen;
    spawn(async move {
        let r: Result<_, String> = async {
            let d = ddragon().await?;
            let champ = champ.filter(|c| d.champs.contains_key(c)).or_else(my_main).unwrap_or(DEFAULT_CHAMP);
            let pos = match pos.filter(|p| !pos_label(p).is_empty()) {
                Some(p) => p,
                None => main_position(&d, champ).await?,
            };
            let key = |id: i64| d.champs.get(&id).map(|c| crate::meta_tabs::board_key(&c.id)).unwrap_or_default();
            let ask = |o: i64| call("lol_get_lane_matchup_guide", json!({"my_champion": key(champ), "opponent_champion": key(o), "position": pos, "lang": crate::lang::riot()}));
            let first = ask(opp.unwrap_or(champ)).await?;
            let foes = parse_foes(&first["data"]["counters"]);
            let (opp, guide) = match opp {
                Some(o) => (Some(o), first),
                None => match foes.iter().max_by_key(|f| f.play) {
                    Some(f) => {
                        let (d, pos, foes, o) = (d.clone(), pos.clone(), foes.clone(), f.champ);
                        on_ui(move |a| {
                            if a.gen == gen && a.data().get_matchups().loading {
                                show(a, champ, Some(o), render(&d, champ, &pos, &foes, Some(o), &Value::Null));
                                a.d = Some(d);
                            }
                        });
                        (Some(o), ask(o).await.unwrap_or(Value::Null))
                    }
                    None => (None, first),
                },
            };
            Ok((d, champ, pos, foes, opp, guide))
        }
        .await;
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match r {
                Ok((d, champ, pos, foes, opp, guide)) => {
                    let data = render(&d, champ, &pos, &foes, opp, &guide["data"]);
                    let fav = opp.map(|o| crate::favs::Fav {
                        kind: "matchup".into(),
                        route: format!("matchups/{champ}/{pos}/{o}"),
                        title: tf!("{} contre {}", "{} vs {}", data.champ_name, data.opp.name),
                        sub: tf!("Matchup {}", "{} matchup", data.pos_name),
                        icon: data.champ_icon.to_string(),
                    });
                    show(a, champ, opp, data);
                    read_duels(a, champ);
                    a.d = Some(d);
                    crate::favs::offer(a, fav);
                }
                Err(e) => a.data().set_matchups(MatchupsData { error: ss(crate::text::friendly_error(&e)), ..Default::default() }),
            }
        });
    });
}

fn even(s: String) -> String {
    if s.eq_ignore_ascii_case("even") {
        tr!("Équilibré", "Even").into()
    } else {
        s
    }
}

fn render(d: &DD, champ: i64, pos: &str, foes: &[Foe], opp: Option<i64>, g: &Value) -> MatchupsData {
    let name = |id: i64| d.champs.get(&id).map(|c| c.name.clone()).unwrap_or_default();
    let route = |o: i64| format!("matchups/{champ}/{pos}/{o}");
    let total: i64 = foes.iter().map(|f| f.play).sum::<i64>().max(1);
    let chip = |f: &Foe| MuChamp {
        icon: ss(img_champ(d, f.champ)),
        name: ss(name(f.champ)),
        win: ss(pct0(f.rate())),
        sub: ss(tf!("{} partie{}", "{} game{}", crate::text::fr(f.play), crate::lang::s(f.play as usize))),
        tone: verdict(f.rate()),
        route: ss(route(f.champ)),
        on: Some(f.champ) == opp,
        ..Default::default()
    };
    let by_id: HashMap<i64, &Foe> = foes.iter().map(|f| (f.champ, f)).collect();
    let cloud = cloud(foes)
        .into_iter()
        .filter_map(|(c, x, lane)| by_id.get(&c).map(|f| MuChamp { x: x as f32, lane: lane as i32, ..chip(f) }))
        .collect::<Vec<_>>();
    let lanes = cloud.iter().map(|c| c.lane + 1).max().unwrap_or(1);
    let count = |t: i32| foes.iter().filter(|f| verdict(f.rate()) == t).count().to_string();
    let hardest = foes.iter().min_by(|a, b| a.rate().total_cmp(&b.rate()));
    let easiest = foes.iter().max_by(|a, b| a.rate().total_cmp(&b.rate()));
    let mut ranked: Vec<&Foe> = foes.iter().collect();
    ranked.sort_by(|a, b| b.rate().total_cmp(&a.rate()));
    let rows = ranked
        .iter()
        .map(|f| {
            let mut r = row(vec![iconed(name(f.champ), img_champ(d, f.champ)), toned(pct0(f.rate()), good(f.rate() >= 0.5)), txt(crate::text::fr(f.play)), txt(pct0(f.play as f64 / total as f64))], route(f.champ));
            r.me = Some(f.champ) == opp;
            r
        })
        .collect();
    let mut champs: Vec<(i64, String)> = d.champs.iter().map(|(id, c)| (*id, c.name.clone())).collect();
    champs.sort_by_key(|c| crate::text::fold(&c.1));
    let s = |k: &str| g[k].as_str().unwrap_or_default().to_string();
    let first = |k: &str| ints(&g[k][0]["ids"]);
    let runes = &g["runes"][0];
    let rune = |id: i64| if d.runes.contains_key(&id) { img_rune(d, id) } else { String::new() };
    let mut perks: Vec<i64> = ints(&runes["primary_rune_ids"]);
    perks.extend(ints(&runes["secondary_rune_ids"]));
    let games: i64 = g["starter_items"].as_array().into_iter().flatten().map(|x| x["play"].as_i64().unwrap_or(0)).sum();
    let opp_foe = opp.and_then(|o| by_id.get(&o).copied().cloned()).or_else(|| opp.map(|o| Foe { champ: o, ..Default::default() }));
    MatchupsData {
        loading: false,
        error: ss(""),
        champ_icon: ss(img_champ(d, champ)),
        champ_name: ss(name(champ)),
        pos_name: ss(pos_label(pos)),
        champ_opts: ms(champs.iter().map(|(id, n)| opt(format!("go:matchups/{id}"), n, *id == champ)).collect()),
        positions: ms(POS_LABEL.iter().map(|(k, l)| opt(format!("go:matchups/{champ}/{k}"), l, *k == pos)).collect()),
        lanes,
        cloud: ms(cloud),
        good: ss(count(1)),
        even: ss(count(0)),
        hard: ss(count(2)),
        hardest: hardest.map(chip).unwrap_or_default(),
        easiest: easiest.map(chip).unwrap_or_default(),
        cols: ms(vec![col(tr!("Adversaire", "Opponent"), 0.0), col(tr!("Victoire", "Victory"), 100.0), col(tr!("Parties", "Games"), 100.0), col(tr!("Sélection", "Pick rate"), 100.0)]),
        rows: ms(rows),
        has_opp: opp_foe.is_some(),
        opp: opp_foe.as_ref().map(|f| MuChamp { sub: ss({ let n = games.max(f.play); let s = crate::lang::s(n as usize); tf!("{} partie{s}", "{} game{s}", crate::text::fr(n)) }), ..chip(f) }).unwrap_or_default(),
        advantage: ss(even(s("lane_advantage_champion"))),
        solo: ss(even(s("lane_solo_kill_advantage_champion"))),
        style: ss(match s("recommended_play_style").as_str() {
            "even" => tr!("Jeu équilibré", "Even").to_string(),
            "aggressive" => tr!("Jeu agressif", "Play aggressive").to_string(),
            "passive" | "defensive" => tr!("Jeu prudent", "Play safe").to_string(),
            x => x.to_string(),
        }),
        tip: ss(s("opponent_champion_tip")),
        keystone: ss(perks.first().map(|p| rune(*p)).unwrap_or_default()),
        runes: ms(perks.iter().skip(1).map(|p| ss(rune(*p))).collect()),
        spells: ms(first("summoner_spells").iter().map(|x| ss(img_spell(d, *x))).collect()),
        start: ms(first("starter_items").iter().map(|x| ss(img_item(d, *x))).collect()),
        core: ms(first("core_items").iter().chain(first("boots").iter()).map(|x| ss(img_item(d, *x))).collect()),
        skills: ss(g["skill_masteries"][0]["ids"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" > ")),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_kept_when_equal() {
        let list = |names: &[&str]| ms(names.iter().map(|n| row(vec![txt(*n)], n.to_string())).collect());
        let old: ModelRc<TRow> = list(&["a", "b"]);
        let same = keep_rows(old.clone(), list(&["a", "c"]));
        assert!(same == old);
        assert_eq!(old.row_data(1).unwrap().route.as_str(), "c");
        assert_eq!(keep_rows(old, list(&["a"])).row_count(), 1);
    }

    #[test]
    fn foes_and_cloud() {
        let v = json!([{"champion_id": 1, "play": 100, "win": 40}, {"champion_id": 2, "play": 100, "win": 60}, {"champion_id": 3, "play": 0, "win": 0}, {"champion_id": 4, "play": 100, "win": 40}]);
        let foes = parse_foes(&v);
        assert_eq!(foes.len(), 3);
        assert_eq!(verdict(foes[0].rate()), 2);
        assert_eq!(verdict(foes[1].rate()), 1);
        let c = cloud(&foes);
        assert_eq!(c[0], (1, 0.0, 0));
        assert_eq!(c[1].0, 4);
        assert_eq!(c[1].2, 1);
        assert_eq!(c[2], (2, 1.0, 0));
    }
}
