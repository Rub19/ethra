use crate::lol::{Item, DD};
use crate::opgg::champ_id;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const HEALERS: [&str; 21] = ["Aatrox", "Briar", "DrMundo", "Fiora", "Fiddlesticks", "Illaoi", "Kayn", "Milio", "Nami", "Olaf", "Samira", "Senna", "Sona", "Soraka", "Swain", "Sylas", "Trundle", "Vladimir", "Warwick", "Yuumi", "Zac"];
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
        add((t.physical - 0.5) * 8.0 * hurt, tr!("contre leurs dégâts physiques", "against their physical damage").into());
    }
    if has("SpellBlock") && t.physical <= 0.42 {
        add((0.5 - t.physical) * 8.0 * hurt, tr!("contre leurs dégâts magiques", "against their magic damage").into());
    }
    if !t.fed.is_empty() && has(if t.fed_physical { "Armor" } else { "SpellBlock" }) {
        add(1.4 * hurt, tf!("contre {}, très en avance", "against {}, far ahead", t.fed));
    }
    if t.tank >= 1.2 && (has("ArmorPenetration") || has("MagicPenetration")) {
        add(t.tank * 0.9, tr!("contre leurs résistances", "against their resistances").into());
    }
    if t.heal >= 1.0 && it.wounds {
        add(1.0 + t.heal * 0.6, tr!("pour réduire leurs soins", "to cut their healing").into());
    }
    if t.dying && CLEANSE.contains(&id) {
        add(0.6, tr!("pour te libérer des contrôles", "to break free from crowd control").into());
    }
    best
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub path: Vec<i64>,
    pub why: String,
    pub notes: Vec<String>,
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

fn needs(t: &Threat) -> Vec<Need> {
    let armor = t.physical >= 0.58 || (!t.fed.is_empty() && t.fed_physical);
    let magic = t.physical <= 0.42 || (!t.fed.is_empty() && !t.fed_physical);
    let all: [(bool, Need); 3] = [(t.heal >= 1.0, |x| x.wounds), (armor, |x| x.tags.iter().any(|k| k == "Armor")), (magic, |x| x.tags.iter().any(|k| k == "SpellBlock"))];
    all.into_iter().filter(|x| x.0).map(|x| x.1).collect()
}

fn missing(d: &DD, base: &[i64], known: &[i64], t: &Threat) -> Vec<i64> {
    let full = |id: &i64| d.items.get(id).filter(|x| x.total >= 2000 && !x.into);
    let mut style: HashMap<&str, i32> = HashMap::new();
    for x in base.iter().filter_map(full) {
        x.tags.iter().for_each(|k| *style.entry(k).or_default() += 1);
    }
    let Some(main) = ["Health", "SpellDamage", "Damage"].into_iter().filter(|k| style.contains_key(k)).max_by_key(|k| style[k]) else { return vec![] };
    let fit = |x: &Item| x.tags.iter().map(|k| style.get(k.as_str()).copied().unwrap_or(-1)).sum::<i32>();
    needs(t)
        .iter()
        .filter(|ok| !known.iter().filter_map(full).any(ok))
        .filter_map(|ok| d.items.iter().filter(|(_, x)| x.shop && !x.into && x.total >= 2000 && ok(x) && x.tags.iter().any(|k| k == main)).max_by_key(|(id, x)| (fit(x), -**id)).map(|x| *x.0))
        .collect()
}

pub fn adapt(d: &DD, base: &[i64], pool: &[i64], owned: &[i64], t: &Threat) -> Plan {
    let known: Vec<i64> = base.iter().chain(pool).chain(owned).copied().collect();
    let extra = missing(d, base, &known, t);
    let first = base.len();
    let boots = |id: &i64| d.items.get(id).is_some_and(|x| x.tags.iter().any(|t| t == "Boots"));
    let full = |id: &i64| !boots(id) && d.items.get(id).is_some_and(|x| x.total >= 2000 && !x.into);
    let anchor = base.iter().find(|id| !boots(id)).copied().filter(|_| !owned.iter().any(full));
    let mut seen = HashSet::new();
    let mut done: Vec<i64> = base.iter().chain(pool).chain(owned.iter().filter(|id| full(id) || (boots(id) && d.items[*id].total >= 900))).filter(|id| owned.contains(id)).copied().filter(|id| seen.insert(*id)).collect();
    let mut rest: Vec<(f64, usize, i64, String)> = base
        .iter()
        .chain(pool)
        .filter(|id| !owned.contains(id) && seen.insert(**id))
        .enumerate()
        .map(|(i, id)| (i, *id))
        .chain(extra.iter().map(|id| (first, *id)))
        .map(|(i, id)| {
            let (v, why) = value(d, id, t);
            let lead = if Some(id) == anchor { 100.0 } else if boots(&id) { 1.2 } else { 0.0 };
            (v + lead - i as f64 * 0.35, i, id, why)
        })
        .collect();
    rest.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let shod = done.iter().any(boots);
    let mut pair = shod;
    rest.retain(|x| !boots(&x.2) || !std::mem::replace(&mut pair, true));
    let needs = needs(t);
    let room = 6usize.saturating_sub(done.len()).min(rest.len());
    let meets = |id: &i64, ok: &Need| full(id) && ok(&d.items[id]);
    for ok in &needs {
        if done.iter().chain(rest[..room].iter().map(|x| &x.2)).any(|id| meets(id, ok)) {
            continue;
        }
        let from = rest.iter().position(|x| meets(&x.2, ok));
        let to = (0..room).rev().find(|k| Some(rest[*k].2) != anchor && !boots(&rest[*k].2) && !needs.iter().any(|n| meets(&rest[*k].2, n)));
        if let (Some(from), Some(to)) = (from, to) {
            rest.swap(from, to);
        }
    }
    let why = rest.first().filter(|x| Some(x.2) != anchor && x.1 > 0).map(|x| x.3.clone()).unwrap_or_default();
    let mut notes = vec![tr!("Déjà acheté", "Already bought").to_string(); done.len()];
    for (_, _, id, reason) in rest {
        notes.push(if Some(id) == anchor {
            tr!("Le cœur de ton build", "The core of your build").into()
        } else if !reason.is_empty() {
            reason[..1].to_uppercase() + &reason[1..]
        } else if base.contains(&id) {
            tr!("Dans le build le plus joué", "In the most played build").into()
        } else {
            tr!("Souvent acheté ensuite", "Often bought next").into()
        });
        done.push(id);
    }
    done.truncate(6);
    notes.truncate(6);
    Plan { path: done, why, notes }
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
        let plan = adapt(&d, &base, &pool, &[], &calm);
        assert_eq!((plan.path, plan.why), (vec![1, 3, 2, 5, 3033], String::new()));
        let zed = threat(&game(json!([foe("Zed", 8), foe("Jinx", 1)]), 6), &d);
        assert!(zed.physical > 0.8 && zed.dying && zed.fed == "Zed" && zed.fed_physical);
        let Plan { path: list, why, notes } = adapt(&d, &base, &pool, &[1, 3], &zed);
        assert_eq!((list.len(), notes[0].as_str(), notes[2].as_str()), (notes.len(), "Déjà acheté", "Contre leurs dégâts physiques"));
        assert_eq!(list[..3], [1, 3, 5]);
        assert_eq!(why, "contre leurs dégâts physiques");
        assert_eq!(adapt(&d, &base, &pool, &[], &zed).path[0], 1);
        assert!(adapt(&d, &base, &[], &[1, 3], &zed).path.contains(&5));
        assert!(!adapt(&d, &base, &[], &[1, 3], &zed).path.contains(&51));
        assert!(!adapt(&d, &base, &[], &[1, 3], &calm).path.contains(&5));
        assert!(words(&zed).starts_with("Leurs dégâts sont surtout physiques"));
        let heal = threat(&game(json!([foe("Soraka", 3), foe("Ornn", 0)]), 0), &d);
        assert!(heal.heal > 1.0);
        assert!(adapt(&d, &base, &[], &[1, 3], &heal).path.contains(&3033));
        let Plan { path: list, why, .. } = adapt(&d, &base, &pool, &[1, 3], &heal);
        assert_eq!((list[2], why.as_str()), (3033, "pour réduire leurs soins"));
        assert_eq!(adapt(&d, &[], &[], &[], &calm), Plan::default());
        let long = [1, 3, 2, 60, 61, 62, 63];
        let one = Threat { physical: 0.5, heal: 1.0, ..Default::default() };
        for pool in [vec![], vec![3033]] {
            let path = adapt(&d, &long, &pool, &[], &one).path;
            assert!(path.len() == 6 && path[0] == 1 && path.contains(&3) && path.contains(&3033), "{path:?}");
        }
        let both = Threat { physical: 0.6, heal: 1.0, ..Default::default() };
        let path = adapt(&d, &long, &[], &[], &both).path;
        assert!(path.contains(&3033) && path.iter().any(|i| [5, 50].contains(i)), "{path:?}");
        let shod = adapt(&d, &base, &[], &[4], &calm).path;
        assert!(shod.contains(&4) && !shod.contains(&3));
        assert_eq!(missing(&d, &[70, 71], &[], &Threat { physical: 0.9, ..Default::default() }), vec![51]);
    }
}
