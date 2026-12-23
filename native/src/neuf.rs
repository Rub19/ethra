use crate::lol::{img_champ, CDN, DD};
use crate::{ss, store, AnCard};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

const KEY: &str = "rw-neuf";
const DAY: i64 = 86_400_000;
const PAUSE: i64 = 14 * DAY;
const SHOWN: i64 = 7 * DAY;
const MAX: usize = 8;
const GLOBAL: f64 = 20_000.0;
const STATS: [(&str, &str); 18] = [
    ("hp", "PV"),
    ("hpperlevel", "PV par niveau"),
    ("hpregen", "Régénération (PV)"),
    ("hpregenperlevel", "Régénération (PV) par niveau"),
    ("mp", "{}"),
    ("mpperlevel", "{} par niveau"),
    ("mpregen", "Régénération ({})"),
    ("mpregenperlevel", "Régénération ({}) par niveau"),
    ("attackdamage", "Dégâts d'attaque"),
    ("attackdamageperlevel", "Dégâts d'attaque par niveau"),
    ("attackspeed", "Vitesse d'attaque"),
    ("attackspeedperlevel", "Vitesse d'attaque par niveau (%)"),
    ("armor", "Armure"),
    ("armorperlevel", "Armure par niveau"),
    ("spellblock", "Résistance magique"),
    ("spellblockperlevel", "Résistance magique par niveau"),
    ("attackrange", "Portée d'attaque"),
    ("movespeed", "Vitesse de déplacement"),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Neuf {
    pub from: String,
    pub to: String,
    pub back: bool,
    pub champs: Vec<(i64, Vec<String>)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Seen {
    version: String,
    from: String,
    since: i64,
    last: i64,
    back: bool,
}

fn short(v: &str) -> String {
    v.split('.').take(2).collect::<Vec<_>>().join(".")
}

fn step(old: Option<Seen>, version: &str, before: &str, now: i64) -> Seen {
    let version = version.to_string();
    let Some(s) = old else {
        return Seen { version, from: before.into(), since: now, last: now, back: false };
    };
    let pause = now - s.last >= PAUSE;
    let patch = short(&s.version) != short(&version);
    if !pause && !patch {
        return Seen { version, last: now, ..s };
    }
    let keep = !patch || (!pause && now - s.since < SHOWN);
    Seen { from: if keep { s.from } else { s.version }, version, since: now, last: now, back: pause || (keep && s.back) }
}

fn champ_diff(a: &Value, b: &Value) -> Vec<String> {
    let mut out = vec![];
    let mut add = |label: String, x: String, y: String, unit: &str| {
        if x != y {
            out.push(format!("{label} : {} → {}{unit}", x.replace('.', ","), y.replace('.', ",")));
        }
    };
    let res = b["partype"].as_str().filter(|p| !p.is_empty() && *p != "Aucune");
    for (key, label) in STATS {
        let (Some(x), Some(y)) = (a["stats"][key].as_f64(), b["stats"][key].as_f64()) else { continue };
        if label.contains("{}") && res.is_none() {
            continue;
        }
        add(label.replace("{}", res.unwrap_or_default()), x.to_string(), y.to_string(), "");
    }
    let spells = |c: &Value| c["spells"].as_array().cloned().unwrap_or_default();
    for ((x, y), key) in spells(a).iter().zip(&spells(b)).zip(["A", "Z", "E", "R"]) {
        let name = y["name"].as_str().unwrap_or_default();
        for (field, label, unit) in [("cooldownBurn", "temps de recharge", " s"), ("costBurn", "coût", ""), ("rangeBurn", "portée", "")] {
            let (Some(p), Some(q)) = (x[field].as_str(), y[field].as_str()) else { continue };
            let real = |s: &Value, burn: &str| match field {
                "costBurn" => s["resource"].as_str().is_some_and(|r| r.contains("{{ cost }}")),
                "rangeBurn" => burn.split('/').all(|n| n.parse::<f64>().is_ok_and(|n| n < GLOBAL)),
                _ => true,
            };
            if real(x, p) && real(y, q) {
                add(format!("{key} ({name}), {label}"), p.into(), q.into(), unit);
            }
        }
    }
    out
}

pub fn compare(old: &Value, new: &Value, champs: &[i64]) -> Vec<(i64, Vec<String>)> {
    let find = |all: &Value, id: i64| all["data"].as_object()?.values().find(|c| c["key"].as_str() == Some(id.to_string().as_str())).cloned();
    champs.iter().take(MAX).filter_map(|&id| Some((id, champ_diff(&find(old, id)?, &find(new, id)?)))).filter(|x| !x.1.is_empty()).collect()
}

pub async fn load(d: Arc<DD>, champs: Vec<i64>) -> Option<Neuf> {
    if champs.is_empty() {
        return None;
    }
    let list = crate::net::json_url("https://ddragon.leagueoflegends.com/api/versions.json").await.ok()?;
    let old = format!("{}.", crate::meta_tabs::before(&list, &d.v)?);
    let before = list.as_array()?.iter().filter_map(Value::as_str).find(|v| v.starts_with(&old))?;
    let now = crate::text::now_ms();
    let seen = step(store::load(KEY), &d.v, before, now);
    if now - seen.since >= SHOWN {
        store::save(KEY, &seen);
        return None;
    }
    let url = |v: &str| format!("{CDN}/{v}/data/fr_FR/championFull.json");
    let (a, b) = (url(&seen.from), url(&d.v));
    let (a, b) = tokio::join!(crate::net::json_url(&a), crate::net::json_url(&b));
    let (a, b) = (a.ok()?, b.ok()?);
    if !a["data"].is_object() || !b["data"].is_object() {
        return None;
    }
    store::save(KEY, &seen);
    Some(Neuf { from: short(&seen.from), to: short(&d.v), back: seen.back, champs: compare(&a, &b, &champs) })
}

pub fn title(n: &Neuf) -> String {
    if n.back { "Ce qui a changé pendant ton absence".into() } else { "Quoi de neuf pour toi".into() }
}

pub fn sub(n: &Neuf) -> String {
    format!("Changements repérés sur tes champions les plus joués, du patch {} au patch {}. Les dégâts des sorts ne sont pas couverts par ces données.", n.from, n.to)
}

pub fn cards(n: &Neuf, d: &DD) -> Vec<AnCard> {
    if n.champs.is_empty() {
        return vec![AnCard { title: ss("Aucun changement repéré"), text: ss(format!("Tes champions les plus joués ont les mêmes chiffres qu'au patch {}.", n.from)), ..Default::default() }];
    }
    n.champs
        .iter()
        .map(|(id, list)| AnCard {
            tag: ss(if list.len() > 1 { format!("{} changements repérés", list.len()) } else { "1 changement repéré".into() }),
            title: ss(d.champs.get(id).map(|c| c.name.as_str()).unwrap_or_default()),
            text: ss(list.join("\n")),
            icon: ss(img_champ(d, *id)),
            route: ss(format!("champion/{id}")),
            ..Default::default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compares_two_versions() {
        let full = |hp: f64, cd: &str, range: &str, cost: &str| json!({ "data": { "Darius": { "key": "122", "partype": "Mana", "stats": { "hp": hp, "armor": 37 }, "spells": [{ "name": "Décimation", "cooldownBurn": cd, "costBurn": cost, "rangeBurn": range, "resource": "Pas de coût" }] } } });
        let (a, b) = (full(652.0, "9/8/7/6/5", "25000", "10"), full(630.5, "9/7.75/6.5/5.25/4", "500", "20"));
        assert_eq!(compare(&a, &b, &[1, 122]), vec![(122, vec!["PV : 652 → 630,5".to_string(), "A (Décimation), temps de recharge : 9/8/7/6/5 → 9/7,75/6,5/5,25/4 s".to_string()])]);
        assert!(compare(&a, &a, &[122]).is_empty());
    }

    #[test]
    fn keeps_the_right_starting_patch() {
        let first = step(None, "16.23.1", "16.22.1", 0);
        assert_eq!((first.from.as_str(), first.since), ("16.22.1", 0));
        let same = step(Some(first.clone()), "16.23.1", "16.22.1", 10 * DAY);
        assert_eq!((same.from.as_str(), same.since), ("16.22.1", 0));
        let patch = step(Some(same.clone()), "16.24.1", "16.23.1", 13 * DAY);
        assert_eq!((patch.from.as_str(), patch.since, patch.back), ("16.23.1", 13 * DAY, false));
        let away = step(Some(same), "17.2.1", "17.1.1", 60 * DAY);
        assert_eq!((away.from.as_str(), away.since, away.back), ("16.23.1", 60 * DAY, true));
        let soon = step(Some(away), "17.3.1", "17.2.1", 63 * DAY);
        assert_eq!((soon.from.as_str(), soon.back), ("16.23.1", true));
        let idle = step(Some(first), "16.23.1", "16.22.1", 20 * DAY);
        assert_eq!((idle.from.as_str(), idle.since, idle.back), ("16.22.1", 20 * DAY, true));
    }
}
