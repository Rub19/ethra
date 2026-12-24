use crate::lang::Tr;
use crate::history::{is_remake, n, win, Game};
use crate::lol::*;
use crate::meta_tabs::{board_key, icons, parse_tricks, trick_table, Trick, REGIONS};
use crate::opgg::call;
use crate::page_profile::{col, row, toned, txt};
use crate::text::pct1;
use crate::{good, ms, on_ui, opt, spawn, ss, stat, Ability, App, BuildsData};
use serde_json::{json, Value};
use slint::Model;
use std::collections::HashMap;
use std::sync::Mutex;

const TABS: [(&str, Tr); 6] = [("build", Tr("Build", "Build")), ("mine", Tr("Mes builds", "My builds")), ("tricks", Tr("One-tricks", "One-tricks")), ("skills", Tr("Compétences", "Abilities")), ("aram", Tr("ARAM", "ARAM")), ("skins", Tr("Skins", "Skins"))];

#[derive(Clone, Debug, PartialEq)]
pub struct MyBuild {
    pub keystone: i64,
    pub sub: i64,
    pub spells: [i64; 2],
    pub items: Vec<i64>,
    pub games: usize,
    pub wins: usize,
    pub kda: f64,
}

pub fn my_builds(d: &DD, games: &[Game], champ: i64) -> Vec<MyBuild> {
    let mut groups: Vec<(MyBuild, [f64; 3])> = vec![];
    for g in games.iter().filter(|g| g.me().champion_id == champ && !is_remake(g)) {
        let p = g.me();
        let s = &p.stats;
        let mut items: Vec<i64> = (0..6).map(|k| n(s, &format!("item{k}")) as i64).filter(|id| is_completed(d, *id)).collect();
        items.sort_by_key(|id| (-d.items.get(id).map(|x| x.total).unwrap_or(0), *id));
        items.dedup();
        items.truncate(3);
        let key = MyBuild { keystone: n(s, "perk0") as i64, sub: n(s, "perkSubStyle") as i64, spells: [p.spell1_id.min(p.spell2_id), p.spell1_id.max(p.spell2_id)], items, games: 0, wins: 0, kda: 0.0 };
        let i = match groups.iter().position(|(b, _)| b.keystone == key.keystone && b.sub == key.sub && b.spells == key.spells && b.items == key.items) {
            Some(i) => i,
            None => {
                groups.push((key, [0.0; 3]));
                groups.len() - 1
            }
        };
        let (b, kda) = &mut groups[i];
        b.games += 1;
        b.wins += win(p) as usize;
        kda[0] += n(s, "kills");
        kda[1] += n(s, "deaths");
        kda[2] += n(s, "assists");
    }
    let mut out: Vec<MyBuild> = groups.into_iter().map(|(mut b, k)| {
        b.kda = (k[0] + k[2]) / k[1].max(1.0);
        b
    }).collect();
    out.sort_by(|a, b| b.games.cmp(&a.games).then((b.wins * a.games).cmp(&(a.wins * b.games))));
    out
}

#[derive(Default)]
struct Cache {
    mine: HashMap<i64, Vec<MyBuild>>,
    tricks: HashMap<String, Vec<Trick>>,
    skills: HashMap<i64, Value>,
    augs: HashMap<i64, Value>,
    skins: HashMap<i64, (Vec<crate::collection::Item>, HashMap<i64, i64>, bool)>,
    skin_filter: String,
    busy: Vec<String>,
    gen: u64,
}

impl Cache {
    fn forget_empty(&mut self) {
        self.tricks.retain(|_, v| !v.is_empty());
        self.skills.retain(|_, v| !v.is_null());
        self.augs.retain(|_, v| v.as_array().is_some_and(|l| !l.is_empty()));
    }
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

pub fn forget() {
    *CACHE.lock().unwrap() = None;
}

fn with<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    f(CACHE.lock().unwrap().get_or_insert_with(Default::default))
}

async fn my_games() -> Vec<Game> {
    if let Ok(s) = me().await {
        if let Some(g) = crate::store::load::<Vec<Game>>(&format!("rw-games-{}", s.puuid)) {
            return g;
        }
    }
    crate::store::keys_with("rw-games-").iter().filter_map(|k| crate::store::load::<Vec<Game>>(k)).max_by_key(|l| l.len()).unwrap_or_default()
}

fn fetch(d: &std::sync::Arc<DD>, key: String) {
    if with(|c| c.busy.contains(&key)) {
        return;
    }
    with(|c| c.busy.push(key.clone()));
    let d = d.clone();
    spawn(async move {
        let mut parts = key.split(':');
        let (what, champ, region) = (parts.next().unwrap_or(""), parts.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0), parts.next().unwrap_or("").to_string());
        let id = d.champs.get(&champ).map(|c| c.id.clone()).unwrap_or_default();
        match what {
            "mine" => {
                let list = my_builds(&d, &my_games().await, champ);
                with(|c| c.mine.insert(champ, list));
            }
            "tricks" => {
                let v = call("lol_list_champion_leaderboard", json!({"champion": board_key(&id), "region": region})).await.unwrap_or(Value::Null);
                with(|c| c.tricks.insert(format!("{champ}:{region}"), parse_tricks(&v)));
            }
            "skins" => {
                let v = crate::collection::champ_skins(champ).await.unwrap_or_default();
                with(|c| c.skins.insert(champ, v));
            }
            "skills" => {
                let v = crate::net::json_url(&format!("https://ddragon.leagueoflegends.com/cdn/{}/data/{}/champion/{id}.json", d.v, crate::lang::riot())).await.unwrap_or(Value::Null);
                with(|c| c.skills.insert(champ, v["data"][&id].clone()));
            }
            _ => {
                let v = call("lol_list_aram_augments", json!({"champion_id": champ, "lang": crate::lang::riot(), "desired_output_fields": ["data.augments[].{desc,id,name,performance,popular,tier}"]})).await.unwrap_or(Value::Null);
                crate::ov_extra::aug_art().await;
                with(|c| c.augs.insert(champ, v["data"]["augments"].clone()));
            }
        }
        with(|c| c.busy.retain(|k| k != &key));
        on_ui(|a| {
            if a.page() == "champion" {
                crate::page_builds::render_builds(a);
            }
        });
    });
}

pub fn clean(t: &str) -> String {
    let t = t.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
    let mut out = String::new();
    let mut tag = false;
    for ch in t.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(ch),
            _ => {}
        }
    }
    out.replace('\u{a0}', " ").lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn ability(icon: String, key: &str, name: &str, meta: String, text: &str) -> Ability {
    Ability { tier: 0, icon: ss(icon), key: ss(key), name: ss(name), meta: ss(meta), text: ss(clean(text)) }
}

fn spell_meta(s: &Value, partype: &str) -> String {
    let g = |k: &str| s[k].as_str().unwrap_or_default().to_string();
    let mut parts = vec![];
    let cd = g("cooldownBurn");
    if !cd.is_empty() && cd != "0" {
        parts.push(tf!("Délai {} s", "Cooldown {} s", crate::lang::dec(cd.to_string())));
    }
    let cost = g("costBurn");
    let res = g("resource").replace("{{ cost }}", &cost).replace("{{ abilityresourcename }}", partype);
    if cost == "0" || res.trim().is_empty() {
        parts.push(tr!("Sans coût", "No cost").into());
    } else if !res.contains("{{") {
        parts.push(tf!("Coût {}", "Cost {}", res.trim()));
    }
    let range = g("rangeBurn");
    if !range.is_empty() && range != "25000" && range != "0" {
        parts.push(tf!("Portée {range}", "Range {range}"));
    }
    parts.join(" · ")
}

fn base_stats(s: &Value, partype: &str) -> Vec<crate::Stat> {
    let f = |k: &str| s[k].as_f64().unwrap_or(0.0);
    let num = |x: f64| if x.fract() == 0.0 { format!("{x}") } else { crate::lang::dec(format!("{x:.3}").trim_end_matches('0').to_string()) };
    let per = |k: &str, l: &str| stat(format!("{} (+{})", num(f(k)), num(f(&format!("{k}perlevel")))), l, 0);
    let mut v = vec![per("hp", tr!("PV", "HP"))];
    if f("mp") > 0.0 {
        v.push(per("mp", partype));
    }
    v.extend([per("armor", tr!("Armure", "Armor")), per("spellblock", tr!("Résistance magique", "Magic resist")), per("attackdamage", tr!("Dégâts d'attaque", "Attack damage"))]);
    v.push(stat(tf!("{} (+{} %)", "{} (+{}%)", num(f("attackspeed")), num(f("attackspeedperlevel"))), tr!("Vitesse d'attaque", "Attack speed"), 0));
    v.push(stat(num(f("attackrange")), tr!("Portée", "Range"), 0));
    v.push(stat(num(f("movespeed")), tr!("Vitesse", "Speed"), 0));
    v
}

fn best_augments(v: &Value) -> Vec<&Value> {
    let f = |x: &Value, k: &str| x[k].as_f64().unwrap_or(0.0);
    let mut list: Vec<&Value> = v.as_array().into_iter().flatten().filter(|x| f(x, "popular") >= 0.05).collect();
    list.sort_by(|a, b| f(a, "tier").total_cmp(&f(b, "tier")).then(f(b, "performance").total_cmp(&f(a, "performance"))));
    list
}

pub fn fill(a: &App, d: &std::sync::Arc<DD>, data: &mut BuildsData) {
    with(|c| {
        if c.gen != a.gen {
            c.gen = a.gen;
            c.forget_empty();
            c.mine.retain(|_, v| !v.is_empty());
            c.skins.retain(|_, v| !v.0.is_empty());
        }
    });
    let st = &a.builds;
    let tab = if st.tab.is_empty() { "build" } else { st.tab.as_str() };
    let champ = st.champ;
    data.ctab = ss(tab);
    data.ctabs = ms(TABS.iter().map(|(k, l)| opt(format!("ctab:{k}"), l, *k == tab)).collect());
    let name = d.champs.get(&champ).map(|c| c.name.clone()).unwrap_or_default();
    match tab {
        "mine" => {
            data.saved = ms(crate::mes_builds::cards(d, champ, st.armed));
            let Some(list) = with(|c| c.mine.get(&champ).cloned()) else {
                data.cloading = true;
                return fetch(d, format!("mine:{champ}"));
            };
            if list.is_empty() {
                data.cempty = ss(tf!("Aucune partie gardée avec {name}. Ouvre ton profil pour charger ton historique.", "No saved games with {name}. Open your profile to load your history."));
                return;
            }
            let total: usize = list.iter().map(|b| b.games).sum();
            data.cols = ms(vec![col("#", 44.0), col("Runes", 110.0), col(tr!("Sorts", "Spells"), 100.0), col(tr!("Objets principaux", "Main items"), 0.0), col(tr!("Parties", "Games"), 90.0), col(tr!("Victoire", "Victory"), 90.0), col("KDA", 80.0)]);
            data.rows = ms(list
                .iter()
                .take(30)
                .enumerate()
                .map(|(i, b)| {
                    let rate = b.wins as f64 / b.games.max(1) as f64;
                    let mut items = icons(b.items.iter().map(|id| img_item(d, *id)).collect());
                    if b.items.is_empty() {
                        items = txt(tr!("Aucun objet fini", "No finished item"));
                    }
                    row(vec![toned((i + 1).to_string(), 4), icons([b.keystone, b.sub].iter().filter(|x| **x != 0).map(|x| img_rune(d, *x)).collect()), icons(b.spells.iter().map(|x| img_spell(d, *x)).collect()), items, txt(b.games.to_string()), toned(pct1(rate), good(rate >= 0.5)), txt(format!("{:.2}", b.kda).replace('.', ","))], "")
                })
                .collect());
            data.cnote = ss(tf!("{} sur {} parties gardées avec {name}, regroupés par rune clé, arbre secondaire, sorts et 3 objets les plus chers.", "{} of {} saved games with {name}, grouped by keystone, secondary tree, spells and the 3 most expensive items.", if list.len() == 1 { "1 build".into() } else { tf!("{} builds différents", "{} different builds", list.len()) }, total));
        }
        "tricks" => {
            let region = if st.region.is_empty() { "euw" } else { st.region.as_str() };
            data.region_opts = ms(REGIONS.iter().map(|(k, l)| opt(format!("cregion:{k}"), l, *k == region)).collect());
            let Some(list) = with(|c| c.tricks.get(&format!("{champ}:{region}")).cloned()) else {
                data.cloading = true;
                return fetch(d, format!("tricks:{champ}:{region}"));
            };
            if list.is_empty() {
                data.cempty = ss(tr!("OP.GG n'a renvoyé aucun joueur pour cette région. Clique de nouveau sur One-tricks pour réessayer.", "OP.GG returned no players for this region. Click One-tricks again to retry."));
                return;
            }
            let (cols, rows) = trick_table(d, champ, &list);
            data.cols = ms(cols);
            data.rows = ms(rows);
            data.cnote = ss(tf!("Les meilleurs joueurs {} de {name}, d'après OP.GG.", "The best {} players of {name}, according to OP.GG.", REGIONS.iter().find(|r| r.0 == region).map(|r| r.1).unwrap_or("")));
        }
        "skins" => {
            let Some((list, have, known)) = with(|c| c.skins.get(&champ).cloned()) else {
                data.cloading = true;
                return fetch(d, format!("skins:{champ}"));
            };
            if list.is_empty() {
                data.cempty = ss(tr!("La liste des skins ne répond pas. Clique de nouveau sur Skins pour réessayer.", "The skin list isn't responding. Click Skins again to retry."));
                return;
            }
            let filter = with(|c| if c.skin_filter.is_empty() { "all".to_string() } else { c.skin_filter.clone() });
            let mine = list.iter().filter(|s| have.contains_key(&s.id)).count();
            if known {
                data.skin_opts = ms([("all", tf!("Tous ({})", "All ({})", list.len())), ("yes", tf!("Possédés ({mine})", "Owned ({mine})")), ("no", tf!("Non possédés ({})", "Not owned ({})", list.len() - mine))].iter().map(|(k, l)| opt(format!("cskin:{k}"), l, *k == filter)).collect());
            }
            let cards = crate::collection::skin_cards(&list, &have, if known { &filter } else { "all" });
            if cards.is_empty() {
                data.cempty = ss(tr!("Aucun skin dans ce tri.", "No skins in this filter."));
            }
            data.skins = ms(cards);
            data.cnote = ss(if known { tf!("{mine} skins possédés sur {} pour {name}. Les nouveaux arrivent tout seuls à chaque patch.", "{mine} skins owned out of {} for {name}. New ones show up on their own every patch.", list.len()) } else { tf!("{} skins pour {name}. Ouvre League une fois pour voir ceux que tu possèdes.", "{} skins for {name}. Open League once to see the ones you own.", list.len()) });
        }
        "skills" => {
            let Some(v) = with(|c| c.skills.get(&champ).cloned()) else {
                data.cloading = true;
                return fetch(d, format!("skills:{champ}"));
            };
            if v.is_null() {
                data.cempty = ss(tr!("Data Dragon ne répond pas. Clique de nouveau sur Compétences pour réessayer.", "Data Dragon isn't responding. Click Abilities again to retry."));
                return;
            }
            let id = v["id"].as_str().unwrap_or_default();
            let partype = v["partype"].as_str().unwrap_or("Mana");
            let mut list = vec![ability(img_ability(id, "P"), tr!("Passif", "Passive"), v["passive"]["name"].as_str().unwrap_or_default(), String::new(), v["passive"]["description"].as_str().unwrap_or_default())];
            for (s, k) in v["spells"].as_array().into_iter().flatten().zip(["Q", "W", "E", "R"]) {
                list.push(ability(img_ability(id, k), k, s["name"].as_str().unwrap_or_default(), spell_meta(s, partype), s["description"].as_str().unwrap_or_default()));
            }
            data.abilities = ms(list);
            data.base_stats = ms(base_stats(&v["stats"], partype));
            data.tips = ms(v["allytips"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).map(|t| ss(clean(t))).collect());
            data.cnote = ss(tr!("Valeurs de Data Dragon pour le patch en cours, du rang 1 au rang max. Entre parenthèses : le gain par niveau.", "Data Dragon values for the current patch, from rank 1 to max rank. In brackets: gain per level."));
        }
        "aram" => {
            let Some(v) = with(|c| c.augs.get(&champ).cloned()) else {
                data.cloading = true;
                return fetch(d, format!("augs:{champ}"));
            };
            let art = crate::ov_extra::aug_art_now();
            data.augs = ms(crate::ov_extra::aug_groups(&crate::ov_extra::best_augments(&json!({"data": {"augments": v.clone()}})), &art, 8));
            data.abilities = ms(best_augments(&v)
                .into_iter()
                .take(30)
                .map(|x| {
                    let (letter, tone) = crate::ov_extra::aug_letter(x["tier"].as_i64().unwrap_or(9));
                    let rarity = art.get(&x["id"].as_i64().unwrap_or(0)).and_then(|r| crate::ov_extra::RARITIES.iter().find(|y| y.0 == r.1)).map(|r| r.1).unwrap_or_default();
                    Ability { tier: tone, ..ability(art.get(&x["id"].as_i64().unwrap_or(0)).map(|r| r.0.clone()).unwrap_or_default(), letter, x["name"].as_str().unwrap_or_default(), rarity.to_string(), x["desc"].as_str().unwrap_or_default()) }
                })
                .collect());
            data.cnote = ss(if data.abilities.row_count() == 0 { tr!("OP.GG n'a renvoyé aucun augment pour ce champion. Clique de nouveau sur ARAM pour réessayer.", "OP.GG returned no augments for this champion. Click ARAM again to retry.").to_string() } else { tf!("Les meilleurs augments sur {name}, classés S, A ou B d'après OP.GG pour ce champion, sans ceux trop peu joués.", "The best augments on {name}, ranked S, A or B from OP.GG data for this champion, leaving out the rarely played ones.") });
        }
        _ => {}
    }
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("ctab:") {
        let was_aram = a.builds.mode == "aram";
        a.builds.tab = k.into();
        a.builds.armed = 0;
        with(|c| {
            c.mine.clear();
            c.skins.clear();
            c.forget_empty();
        });
        if (k == "aram") != was_aram {
            a.builds.mode = if k == "aram" { "aram" } else { "ranked" }.into();
            crate::page_builds::load_builds(a);
        } else {
            crate::page_builds::render_builds(a);
        }
    } else if let Some(k) = key.strip_prefix("cskin:") {
        with(|c| c.skin_filter = k.into());
        crate::page_builds::render_builds(a);
    } else if let Some(k) = key.strip_prefix("cregion:") {
        a.builds.region = k.into();
        crate::page_builds::render_builds(a);
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(champ: i64, win: bool, keystone: i64, spells: (i64, i64), items: [i64; 3], k: i64) -> Game {
        serde_json::from_value(json!({"gameDuration": 1800, "participants": [{"championId": champ, "spell1Id": spells.0, "spell2Id": spells.1, "stats": {"win": win, "perk0": keystone, "perkSubStyle": 8300, "item0": items[0], "item1": items[1], "item2": items[2], "item3": 2003, "kills": k, "deaths": 2, "assists": 4}}]})).unwrap()
    }

    #[test]
    fn sorts_augments() {
        let v = json!([{"id": 1, "tier": 4, "performance": 95.0, "popular": 0.13}, {"id": 2, "tier": 3, "performance": 80.0, "popular": 0.21}, {"id": 3, "tier": 3, "performance": 93.0, "popular": 0.16}, {"id": 4, "tier": 3, "performance": 170.0, "popular": 0.01}]);
        assert_eq!(best_augments(&v).iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>(), vec![3, 2, 1]);
    }

    #[test]
    fn groups_my_builds() {
        let mut d = DD::default();
        for (id, total) in [(1, 3000), (2, 3200), (3, 2800), (4, 1100), (2003, 50)] {
            d.items.insert(id, Item { total, ..Default::default() });
        }
        let games = vec![
            game(103, true, 8112, (4, 14), [1, 2, 3], 6),
            game(103, false, 8112, (14, 4), [3, 1, 2], 2),
            game(103, true, 8112, (4, 14), [2, 1, 3], 4),
            game(103, true, 8229, (4, 12), [1, 4, 0], 0),
            game(7, true, 8112, (4, 14), [1, 2, 3], 9),
        ];
        let b = my_builds(&d, &games, 103);
        assert_eq!(b.len(), 2);
        assert_eq!((b[0].keystone, b[0].spells, b[0].items.clone(), b[0].games, b[0].wins), (8112, [4, 14], vec![2, 1, 3], 3, 2));
        assert!((b[0].kda - 24.0 / 6.0).abs() < 1e-9);
        assert_eq!((b[1].keystone, b[1].items.clone()), (8229, vec![1, 4]));
        assert!(my_builds(&d, &games, 99).is_empty());
        assert_eq!(clean("Coup<br><magicDamage>magique</magicDamage>\u{a0}!"), "Coup\nmagique !");
    }
}
