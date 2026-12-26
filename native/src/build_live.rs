use crate::lol::{Item, DD};
use crate::opgg::champ_id;
use serde_json::Value;
use std::collections::HashMap;

const HEALERS: [&str; 21] = ["Aatrox", "Briar", "DrMundo", "Fiora", "Fiddlesticks", "Illaoi", "Kayn", "Milio", "Nami", "Olaf", "Samira", "Senna", "Sona", "Soraka", "Swain", "Sylas", "Trundle", "Vladimir", "Warwick", "Yuumi", "Zac"];
const TRUE_DAMAGE: [&str; 5] = ["Chogath", "Darius", "Garen", "MasterYi", "Olaf"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Threat {
    pub physical: f64,
    pub tank: f64,
    pub heal: f64,
    pub fed: String,
    pub dying: bool,
}

#[derive(Clone)]
struct Foe {
    name: String,
    position: String,
    part: f64,
    weight: f64,
    bulk: f64,
    heals: bool,
    pure: bool,
    support: bool,
    fed: bool,
}

fn score(p: &Value, k: &str) -> f64 {
    p["scores"][k].as_f64().unwrap_or(0.0)
}

fn foe(p: &Value, d: &DD) -> Option<Foe> {
    let c = d.champs.get(&champ_id(d, p["championName"].as_str().unwrap_or_default()))?;
    let tags = |k: &str| p["items"].as_array().into_iter().flatten().filter_map(|i| d.items.get(&i["itemID"].as_i64()?)).filter(|x| x.total >= 900 && tagged(x, k)).count() as f64;
    let (dmg, magic) = (tags("Damage") + tags("CriticalStrike"), tags("SpellDamage"));
    let base = c.attack / (c.attack + c.magic).max(1.0);
    let bulky = (tags("Health") + tags("Armor") + tags("SpellBlock")).min(4.0) * 0.25;
    let first = c.tags.first().map(String::as_str);
    Some(Foe {
        name: c.name.clone(),
        position: p["position"].as_str().unwrap_or_default().to_string(),
        part: if dmg + magic >= 1.0 { (base + 2.0 * dmg / (dmg + magic)) / 3.0 } else { base },
        weight: 1.0 + (score(p, "kills") + 0.3 * score(p, "assists") - 0.5 * score(p, "deaths")).max(0.0) * 0.35,
        bulk: if first == Some("Tank") { bulky.max(0.6) } else { bulky * 0.5 },
        heals: HEALERS.contains(&c.id.as_str()) || tags("LifeSteal") + tags("SpellVamp") >= 2.0,
        pure: TRUE_DAMAGE.contains(&c.id.as_str()),
        support: first == Some("Support"),
        fed: score(p, "kills") >= 5.0 && score(p, "kills") >= score(p, "deaths") + 3.0,
    })
}

pub fn threat(g: &Value, d: &DD) -> Threat {
    let empty = vec![];
    let players = g["allPlayers"].as_array().unwrap_or(&empty);
    let Some(me) = players.iter().find(|p| !g["activePlayer"]["riotId"].is_null() && p["riotId"] == g["activePlayer"]["riotId"]) else { return Threat::default() };
    let foes: Vec<Foe> = players.iter().filter(|p| p["team"] != me["team"]).filter_map(|p| foe(p, d)).collect();
    let all: f64 = foes.iter().map(|f| f.weight).sum();
    let mut top: Option<&Foe> = None;
    for f in foes.iter().filter(|f| f.fed) {
        if top.is_none_or(|t| f.weight > t.weight) {
            top = Some(f);
        }
    }
    Threat {
        physical: if all > 0.0 { foes.iter().map(|f| f.part * f.weight).sum::<f64>() / all } else { 0.5 },
        tank: foes.iter().map(|f| f.bulk).sum(),
        heal: foes.iter().filter(|f| f.heals).map(|f| f.weight).sum(),
        fed: top.map(|f| f.name.clone()).unwrap_or_default(),
        dying: score(me, "deaths") >= 5.0 && score(me, "deaths") > score(me, "kills") + score(me, "assists") * 0.5,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tip {
    pub item: i64,
    pub text: String,
}

pub fn words(t: &Threat) -> String {
    let p = (t.physical * 100.0).round() as i64;
    let mut out = vec![match p {
        58.. => tf!("Leurs dégâts sont surtout physiques ({p} %)", "Their damage is mostly physical ({p}%)"),
        ..=42 => tf!("Leurs dégâts sont surtout magiques ({} %)", "Their damage is mostly magic ({}%)", 100 - p),
        _ => tr!("Leurs dégâts sont mélangés", "Their damage is mixed").into(),
    }];
    if !t.fed.is_empty() {
        out.push(tf!("{} est très en avance", "{} is far ahead", t.fed));
    }
    if t.tank >= 1.2 {
        out.push(tr!("ils ont beaucoup de résistances", "they have a lot of resistances").into());
    }
    if t.heal >= 1.0 {
        out.push(tr!("ils se soignent beaucoup", "they heal a lot").into());
    }
    if t.dying {
        out.push(tr!("tu meurs souvent, un objet défensif aide", "you die often, a defensive item helps").into());
    }
    out.join(", ")
}

type Need = fn(&Item) -> bool;

fn tagged(x: &Item, tag: &str) -> bool {
    x.tags.iter().any(|k| k == tag)
}

fn full(x: &Item) -> bool {
    x.total >= 2000 && !x.into && !tagged(x, "Boots")
}

fn suited(d: &DD, base: &[i64], ok: Need, used: &[i64]) -> Option<i64> {
    let mut style: HashMap<&str, i32> = HashMap::new();
    for x in base.iter().filter_map(|id| d.items.get(id)).filter(|x| full(x)) {
        x.tags.iter().for_each(|k| *style.entry(k).or_default() += 1);
    }
    let main = ["Health", "SpellDamage", "Damage"].into_iter().filter(|k| style.contains_key(k)).max_by_key(|k| style[k])?;
    let fit = |x: &Item| x.tags.iter().map(|k| style.get(k.as_str()).copied().unwrap_or(-1)).sum::<i32>();
    d.items.iter().filter(|(id, x)| x.shop && full(x) && ok(x) && tagged(x, main) && !used.contains(id)).max_by_key(|(id, x)| (fit(x), -**id)).map(|x| *x.0)
}

pub fn tips(g: &Value, d: &DD, base: &[i64], pool: &[i64], owned: &[i64]) -> Vec<Tip> {
    let empty = vec![];
    let players = g["allPlayers"].as_array().unwrap_or(&empty);
    let Some(me) = players.iter().find(|p| !g["activePlayer"]["riotId"].is_null() && p["riotId"] == g["activePlayer"]["riotId"]) else { return vec![] };
    let foes: Vec<Foe> = players.iter().filter(|p| p["team"] != me["team"]).filter_map(|p| foe(p, d)).collect();
    let top = |l: Vec<&Foe>| l.into_iter().max_by(|a, b| a.weight.total_cmp(&b.weight)).cloned();
    let lane = me["position"].as_str().filter(|x| !x.is_empty());
    let main = top(foes.iter().filter(|f| f.fed).collect()).or_else(|| foes.iter().find(|f| lane == Some(f.position.as_str()) && !f.support).cloned());
    let mut wants: Vec<(Need, String)> = vec![];
    if let Some(f) = main {
        let n = &f.name;
        wants.push(if f.pure || (f.part > 0.42 && f.part < 0.58) {
            (|x| tagged(x, "Health"), tf!("Vie contre {n}", "Health against {n}"))
        } else if f.part >= 0.58 {
            (|x| tagged(x, "Armor"), tf!("Armure contre {n}", "Armor against {n}"))
        } else {
            (|x| tagged(x, "SpellBlock"), tf!("Résistance magique contre {n}", "Magic resist against {n}"))
        });
    }
    if let Some(f) = top(foes.iter().filter(|f| f.heals).collect()) {
        wants.push((|x| x.wounds, tf!("Anti-soin contre {}", "Anti-heal against {}", f.name)));
    }
    if let Some(f) = foes.iter().filter(|f| f.bulk >= 0.6).max_by(|a, b| a.bulk.total_cmp(&b.bulk)) {
        wants.push((|x| tagged(x, "ArmorPenetration") || tagged(x, "MagicPenetration"), tf!("Pénétration contre {}", "Penetration against {}", f.name)));
    }
    let mut out: Vec<Tip> = vec![];
    for (ok, text) in wants {
        if owned.iter().filter_map(|id| d.items.get(id)).any(|x| ok(x) && (full(x) || x.wounds)) {
            continue;
        }
        let used: Vec<i64> = owned.iter().copied().chain(out.iter().map(|x| x.item)).collect();
        let ready = base.iter().chain(pool).find(|id| !used.contains(id) && d.items.get(id).is_some_and(|x| full(x) && ok(x))).copied();
        if let Some(item) = ready.or_else(|| suited(d, base, ok, &used)) {
            out.push(Tip { item, text });
        }
        if out.len() == 2 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lol::Champ;
    use serde_json::json;

    fn data() -> DD {
        let mut d = DD::default();
        let mut item = |id: i64, total: i64, tags: &[&str]| {
            d.items.insert(id, Item { total, tags: tags.iter().map(|t| t.to_string()).collect(), ..Default::default() });
        };
        item(1, 3000, &["Damage"]);
        item(2, 3100, &["CriticalStrike", "Damage"]);
        item(3, 1100, &["Boots"]);
        item(4, 1200, &["Boots", "Armor"]);
        item(5, 3000, &["Damage", "Armor"]);
        item(3033, 3000, &["Damage", "ArmorPenetration"]);
        item(50, 3000, &["Damage", "Armor"]);
        item(51, 3000, &["SpellDamage", "Armor"]);
        (60..64).for_each(|id| item(id, 3000, &["Damage"]));
        (70..72).for_each(|id| item(id, 3000, &["SpellDamage", "Health"]));
        item(72, 3000, &["Health", "Armor"]);
        d.items.get_mut(&3033).unwrap().wounds = true;
        d.items.values_mut().for_each(|x| x.shop = true);
        for (id, key, attack, magic, tag) in [(10, "Zed", 9.0, 1.0, "Assassin"), (11, "Soraka", 2.0, 7.0, "Support"), (12, "Ornn", 5.0, 3.0, "Tank"), (13, "Jinx", 9.0, 2.0, "Marksman"), (14, "Darius", 9.0, 1.0, "Fighter")] {
            d.champs.insert(id, Champ { id: key.into(), name: key.into(), tags: vec![tag.into()], attack, magic });
        }
        d
    }

    fn game(foes: Value, deaths: i64) -> Value {
        let mut l = vec![json!({"riotId": "Moi#1", "team": "ORDER", "championName": "Jinx", "scores": {"kills": 0, "deaths": deaths, "assists": 0}, "items": []})];
        l.extend(foes.as_array().unwrap().iter().cloned());
        json!({"activePlayer": {"riotId": "Moi#1"}, "allPlayers": l})
    }

    fn foe(name: &str, kills: i64) -> Value {
        json!({"riotId": name, "team": "CHAOS", "championName": name, "scores": {"kills": kills, "deaths": 0, "assists": 0}, "items": []})
    }

    #[test]
    fn reads_the_enemies() {
        let d = data();
        let zed = threat(&game(json!([foe("Zed", 8), foe("Jinx", 1)]), 6), &d);
        assert!(zed.physical > 0.8 && zed.dying && zed.fed == "Zed");
        assert!(words(&zed).starts_with("Leurs dégâts sont surtout physiques"));
        assert!(threat(&game(json!([foe("Soraka", 3), foe("Ornn", 0)]), 0), &d).heal > 1.0);
        assert_eq!(threat(&json!({}), &d), Threat::default());
    }

    #[test]
    fn tips_name_the_enemy() {
        let d = data();
        let said = |foes: Value, base: &[i64], pool: &[i64], owned: &[i64]| tips(&game(foes, 0), &d, base, pool, owned).into_iter().map(|t| (t.item, t.text)).collect::<Vec<_>>();
        let (base, pool) = ([1, 3, 2], [5, 3033]);
        let armor = |id: i64| vec![(id, "Armure contre Zed".to_string())];
        assert_eq!(said(json!([foe("Zed", 8)]), &base, &pool, &[]), armor(5));
        assert_eq!(said(json!([foe("Zed", 8)]), &base, &[], &[]), armor(5));
        assert_eq!(said(json!([foe("Zed", 8)]), &[70, 71], &[], &[]), armor(51));
        assert!(said(json!([foe("Zed", 8)]), &base, &pool, &[5]).is_empty());
        assert!(said(json!([foe("Zed", 1)]), &base, &pool, &[]).is_empty());
        assert_eq!(said(json!([foe("Darius", 8)]), &[72, 1], &[], &[]), vec![(72, "Vie contre Darius".to_string())]);
        let lane = json!({"riotId": "z", "team": "CHAOS", "championName": "Darius", "position": "TOP", "scores": {}, "items": []});
        let mut g = game(json!([lane]), 0);
        g["allPlayers"][0]["position"] = json!("TOP");
        assert_eq!(tips(&g, &d, &[72, 1], &[], &[])[0].text, "Vie contre Darius");
        let two = said(json!([foe("Zed", 8), foe("Soraka", 1), foe("Ornn", 0)]), &base, &pool, &[]);
        assert_eq!(two, vec![(5, "Armure contre Zed".to_string()), (3033, "Anti-soin contre Soraka".to_string())]);
        assert_eq!(said(json!([foe("Ornn", 0)]), &base, &pool, &[]), vec![(3033, "Pénétration contre Ornn".to_string())]);
        assert!(tips(&json!({}), &d, &base, &pool, &[]).is_empty());
    }
}
