use crate::lol::DD;
use crate::opgg::champ_id;
use serde_json::Value;
use std::collections::HashSet;

const HEALERS: [&str; 22] = ["Aatrox", "Briar", "DrMundo", "Fiora", "Fiddlesticks", "Illaoi", "Kayn", "Milio", "Nami", "Olaf", "Red Kayn", "Samira", "Senna", "Sona", "Soraka", "Swain", "Sylas", "Trundle", "Vladimir", "Warwick", "Yuumi", "Zac"];
const WOUNDS: [i64; 6] = [3033, 3165, 3075, 6609, 3011, 2526];
const CLEANSE: [i64; 2] = [3139, 3140];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Threat {
    pub physical: f64,
    pub tank: f64,
    pub heal: f64,
    pub fed: String,
    pub fed_physical: bool,
    pub dying: bool,
}

pub fn threat(g: &Value, d: &DD) -> Threat {
    let empty = vec![];
    let players = g["allPlayers"].as_array().unwrap_or(&empty);
    let Some(me) = players.iter().find(|p| !g["activePlayer"]["riotId"].is_null() && p["riotId"] == g["activePlayer"]["riotId"]) else { return Threat::default() };
    let score = |p: &Value, k: &str| p["scores"][k].as_f64().unwrap_or(0.0);
    let mut out = Threat { physical: 0.5, ..Default::default() };
    let (mut ad, mut all, mut top) = (0.0, 0.0, 0.0);
    for p in players.iter().filter(|p| p["team"] != me["team"]) {
        let Some(c) = d.champs.get(&champ_id(d, p["championName"].as_str().unwrap_or_default())) else { continue };
        let tags = |k: &str| p["items"].as_array().into_iter().flatten().filter_map(|i| d.items.get(&i["itemID"].as_i64()?)).filter(|x| x.total >= 900 && x.tags.iter().any(|t| t == k)).count() as f64;
        let (dmg, magic) = (tags("Damage") + tags("CriticalStrike"), tags("SpellDamage"));
        let base = c.attack / (c.attack + c.magic).max(1.0);
        let part = if dmg + magic >= 1.0 { (base + 2.0 * dmg / (dmg + magic)) / 3.0 } else { base };
        let weight = 1.0 + (score(p, "kills") + 0.3 * score(p, "assists") - 0.5 * score(p, "deaths")).max(0.0) * 0.35;
        ad += part * weight;
        all += weight;
        let bulky = (tags("Health") + tags("Armor") + tags("SpellBlock")).min(4.0) * 0.25;
        out.tank += if c.tags.first().is_some_and(|t| t == "Tank") { bulky.max(0.6) } else { bulky * 0.5 };
        if HEALERS.contains(&c.id.as_str()) || tags("LifeSteal") + tags("SpellVamp") >= 2.0 {
            out.heal += weight;
        }
        if score(p, "kills") >= 5.0 && score(p, "kills") >= score(p, "deaths") + 3.0 && weight > top {
            top = weight;
            out.fed = c.name.clone();
            out.fed_physical = part >= 0.5;
        }
    }
    if all > 0.0 {
        out.physical = ad / all;
    }
    out.dying = score(me, "deaths") >= 5.0 && score(me, "deaths") > score(me, "kills") + score(me, "assists") * 0.5;
    out
}

fn value(d: &DD, id: i64, t: &Threat) -> (f64, String) {
    let Some(it) = d.items.get(&id) else { return (0.0, String::new()) };
    let has = |k: &str| it.tags.iter().any(|x| x == k);
    let mut best = (0.0, String::new());
    let mut add = |v: f64, why: String| {
        if v > best.0 {
            best = (v, why);
        }
    };
    let hurt = if t.dying { 1.5 } else { 1.0 };
    if has("Armor") && t.physical >= 0.58 {
        add((t.physical - 0.5) * 8.0 * hurt, "contre leurs dégâts physiques".into());
    }
    if has("SpellBlock") && t.physical <= 0.42 {
        add((0.5 - t.physical) * 8.0 * hurt, "contre leurs dégâts magiques".into());
    }
    if !t.fed.is_empty() && has(if t.fed_physical { "Armor" } else { "SpellBlock" }) {
        add(1.4 * hurt, format!("contre {}, très en avance", t.fed));
    }
    if t.tank >= 1.2 && (has("ArmorPenetration") || has("MagicPenetration")) {
        add(t.tank * 0.9, "contre leurs résistances".into());
    }
    if t.heal >= 1.0 && WOUNDS.contains(&id) {
        add(1.0 + t.heal * 0.6, "pour réduire leurs soins".into());
    }
    if t.dying && CLEANSE.contains(&id) {
        add(0.6, "pour te libérer des contrôles".into());
    }
    best
}

pub fn adapt(d: &DD, base: &[i64], pool: &[i64], owned: &[i64], t: &Threat) -> (Vec<i64>, String) {
    let boots = |id: &i64| d.items.get(id).is_some_and(|x| x.tags.iter().any(|t| t == "Boots"));
    let anchor = base.iter().position(|id| !boots(id)).map(|i| base[i]);
    let mut seen = HashSet::new();
    let mut done: Vec<i64> = base.iter().chain(pool).filter(|id| owned.contains(id)).copied().filter(|id| seen.insert(*id)).collect();
    let mut rest: Vec<(f64, usize, i64, String)> = base
        .iter()
        .chain(pool)
        .filter(|id| !owned.contains(id) && seen.insert(**id))
        .enumerate()
        .map(|(i, id)| {
            let (v, why) = value(d, *id, t);
            let lead = if Some(*id) == anchor { 100.0 } else if boots(id) { 1.2 } else { 0.0 };
            (v + lead - i as f64 * 0.35, i, *id, why)
        })
        .collect();
    rest.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let shod = done.iter().any(boots);
    let mut pair = shod;
    rest.retain(|x| !boots(&x.2) || !std::mem::replace(&mut pair, true));
    let why = rest.first().filter(|x| Some(x.2) != anchor && x.1 > 0).map(|x| x.3.clone()).unwrap_or_default();
    done.extend(rest.iter().map(|x| x.2));
    done.truncate(7);
    (done, why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lol::{Champ, Item};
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
        for (id, key, attack, magic, tag) in [(10, "Zed", 9.0, 1.0, "Assassin"), (11, "Soraka", 2.0, 7.0, "Support"), (12, "Ornn", 5.0, 3.0, "Tank"), (13, "Jinx", 9.0, 2.0, "Marksman")] {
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
    fn follows_the_game() {
        let d = data();
        let (base, pool) = ([1, 3, 2], [5, 3033, 4]);
        let calm = Threat { physical: 0.5, ..Default::default() };
        assert_eq!(adapt(&d, &base, &pool, &[], &calm), (vec![1, 3, 2, 5, 3033], String::new()));
        let zed = threat(&game(json!([foe("Zed", 8), foe("Jinx", 1)]), 6), &d);
        assert!(zed.physical > 0.8 && zed.dying && zed.fed == "Zed" && zed.fed_physical);
        let (list, why) = adapt(&d, &base, &pool, &[1, 3], &zed);
        assert_eq!(list[..3], [1, 3, 5]);
        assert_eq!(why, "contre leurs dégâts physiques");
        assert_eq!(adapt(&d, &base, &pool, &[], &zed).0[0], 1);
        let heal = threat(&game(json!([foe("Soraka", 3), foe("Ornn", 0)]), 0), &d);
        assert!(heal.heal > 1.0);
        let (list, why) = adapt(&d, &base, &pool, &[1, 3], &heal);
        assert_eq!((list[2], why.as_str()), (3033, "pour réduire leurs soins"));
        assert_eq!(adapt(&d, &[], &[], &[], &calm), (vec![], String::new()));
    }
}
