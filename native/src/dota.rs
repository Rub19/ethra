use crate::jeux_plus::strip_tags;
use crate::lang::Tr;
use crate::page_jeux::{letter, tier, Line};
use crate::page_profile::{iconed, toned, txt};
use crate::text::{d2, fr, pct1};
use crate::{good, ms, ss, JeuxCard, JeuxGroup, Stat, TRow};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const API: &str = "https://api.opendota.com/api";
const GAME: &str = "https://www.dota2.com/datafeed";
const ART: &str = "https://cdn.cloudflare.steamstatic.com/apps/dota2";
const MEDALS: [&str; 8] = ["Herald", "Guardian", "Crusader", "Archon", "Legend", "Ancient", "Divine", "Immortal"];

pub const ATTRS: [(&str, Tr, u32); 4] = [("str", Tr("Force", "Strength"), 0xd9503a), ("agi", Tr("Agilité", "Agility"), 0x58b04c), ("int", Tr("Intelligence", "Intelligence"), 0x4a9fd8), ("all", Tr("Polyvalence", "Universal"), 0xc9a94a)];

pub fn sources(view: &str, id: i64) -> Vec<(&'static str, String, bool)> {
    let stats = ("stats", format!("{API}/heroStats"), true);
    if view != "o-heros-fiche" {
        return vec![stats];
    }
    let lang = crate::lang::full();
    vec![stats, ("heros1", format!("{GAME}/herodata?language={lang}&hero_id={id}"), true), ("pros", format!("{API}/heroes/{id}/itemPopularity"), true), ("magasin", format!("{GAME}/itemlist?language={lang}"), true)]
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn slug(h: &Value) -> &str {
    text(&h["name"]).trim_start_matches("npc_dota_hero_")
}

pub fn attr(key: &str) -> (&'static str, u32) {
    ATTRS.iter().find(|a| a.0 == key).map(|a| (a.1.get(), a.2)).unwrap_or((tr!("Héros", "Hero"), 0x8f97a8))
}

fn attack(h: &Value) -> &'static str {
    if h["attack_type"] == "Melee" { tr!("Corps à corps", "Melee") } else { tr!("Distance", "Ranged") }
}

fn face(slug: &str) -> String {
    format!("{ART}/images/dota_react/heroes/{slug}.png")
}

pub fn items(v: &Value) -> HashMap<i64, String> {
    let art = |i: &Value| Some((i["id"].as_i64()?, format!("{ART}{}", i["img"].as_str()?.split('?').next()?.strip_prefix("/apps/dota2")?)));
    v.as_object().into_iter().flat_map(|o| o.values()).filter_map(art).collect()
}

pub fn heroes(stats: &Value) -> HashMap<String, (String, String)> {
    list(stats).map(|h| (h["id"].to_string(), (text(&h["localized_name"]).to_string(), face(slug(h))))).collect()
}

pub fn portrait(stats: &Value, id: &str) -> String {
    list(stats).find(|h| h["id"].to_string() == id).map(|h| format!("{ART}/images/dota_react/heroes/crops/{}.png", slug(h))).unwrap_or_default()
}

fn counts(h: &Value, set: &str) -> (f64, f64) {
    match set {
        "all" => (num(&h["pub_pick"]), num(&h["pub_win"])),
        "turbo" => (num(&h["turbo_picks"]), num(&h["turbo_wins"])),
        n => (num(&h[format!("{n}_pick")]), num(&h[format!("{n}_win")])),
    }
}

fn games(stats: &Value, set: &str) -> f64 {
    list(stats).map(|h| counts(h, set).0).sum::<f64>() / 10.0
}

pub fn ranks(stats: &Value) -> Vec<(String, String)> {
    let mut out = vec![("all".to_string(), tr!("Tous les rangs", "All ranks").to_string())];
    out.extend(MEDALS.iter().enumerate().map(|(i, m)| ((i + 1).to_string(), m.to_string())));
    out.push(("turbo".into(), "Turbo".into()));
    out.retain(|r| r.0 == "all" || games(stats, &r.0) > 0.0);
    out
}

pub fn hero_lines(stats: &Value, set: &str) -> Vec<Line> {
    let total = games(stats, set).max(1.0);
    let wr = |h: &Value| {
        let (n, w) = counts(h, set);
        w / n.max(1.0)
    };
    let mut rows: Vec<&Value> = list(stats).filter(|h| counts(h, set).0 > 0.0).collect();
    rows.sort_by(|x, y| wr(y).total_cmp(&wr(x)));
    let n = rows.len();
    rows.iter()
        .enumerate()
        .map(|(i, h)| {
            let (name, kind, m) = (text(&h["localized_name"]), text(&h["primary_attr"]), counts(h, set).0);
            let (win, pick, (l, t)) = (wr(h), m / total, letter(i, n));
            Line {
                name: name.into(),
                group: kind.into(),
                route: format!("o-heros-fiche/{}", h["id"]),
                nums: vec![win, pick, m],
                cells: vec![iconed(name, face(slug(h))), tier(l, t), toned(attr(kind).0, 4), toned(attack(h), 4), toned(pct1(win), good(win >= 0.5)), txt(pct1(pick)), txt(fr(m as i64))],
            }
        })
        .collect()
}

pub fn rank_rows(stats: &Value, id: i64) -> Vec<TRow> {
    let Some(h) = list(stats).find(|h| h["id"].as_i64() == Some(id)) else { return vec![] };
    ranks(stats)
        .iter()
        .skip(1)
        .filter_map(|(k, name)| {
            let (n, w) = counts(h, k);
            (n > 0.0).then(|| crate::page_profile::row(vec![txt(name), toned(pct1(w / n), good(w / n >= 0.5)), txt(pct1(n / games(stats, k).max(1.0))), txt(fr(n as i64))], ""))
        })
        .collect()
}

fn number(n: f64) -> String {
    let s = format!("{n:.2}");
    crate::lang::dec(s.trim_end_matches('0').trim_end_matches('.').to_string())
}

fn steps(v: &Value) -> String {
    let mut all: Vec<String> = list(v).filter_map(Value::as_f64).map(number).collect();
    if all.windows(2).all(|w| w[0] == w[1]) {
        all.truncate(1);
    }
    if all.len() > 5 {
        return tf!("{} à {}", "{} to {}", all[0], all[all.len() - 1]);
    }
    all.join(" / ")
}

fn fill(raw: &str, specials: &Value, better: &str) -> String {
    let value = |key: &str| {
        let s = list(specials).find(|s| text(&s["name"]).eq_ignore_ascii_case(key))?;
        let own = &s[better];
        Some(steps(if list(own).count() > 0 { own } else { &s["values_float"] }))
    };
    let mut out = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(r) = rest.strip_prefix('%') {
            out.push('%');
            rest = r;
            continue;
        }
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
        if end > 0 && rest[end..].starts_with('%') {
            out.push_str(&value(&rest[..end]).unwrap_or_else(|| "?".into()));
            rest = &rest[end + 1..];
        } else {
            out.push('%');
        }
    }
    out.push_str(rest);
    lines(&out)
}

fn lines(raw: &str) -> String {
    raw.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n").lines().map(strip_tags).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn heading(raw: &str) -> String {
    let clean = strip_tags(raw);
    let clean = clean.trim_end_matches([':', ' ', '\u{a0}']);
    let words: Vec<String> = clean.split(' ').enumerate().map(|(i, w)| if ["PV", "XP", "HP", "MP"].contains(&w) { w.to_string() } else if i == 0 { capital(&w.to_lowercase()) } else { w.to_lowercase() }).collect();
    words.join(" ")
}

pub fn spells(hero: &Value) -> Value {
    let mut n = 0;
    list(&hero["abilities"])
        .filter(|a| !text(&a["name_loc"]).is_empty() && !text(&a["desc_loc"]).is_empty())
        .map(|a| {
            let specials = &a["special_values"];
            let kind = if a["ability_is_innate"] == true {
                tr!("Capacité innée", "Innate ability").to_string()
            } else if a["ability_is_granted_by_scepter"] == true {
                tr!("Avec Aghanim's Scepter", "With Aghanim's Scepter").to_string()
            } else if a["ability_is_granted_by_shard"] == true {
                tr!("Avec Aghanim's Shard", "With Aghanim's Shard").to_string()
            } else if a["type"] == 1 {
                tr!("Ultime", "Ultimate").to_string()
            } else {
                n += 1;
                tf!("Capacité {n}", "Ability {n}")
            };
            let mut body = vec![fill(text(&a["desc_loc"]), specials, "values_float")];
            body.extend(list(specials).filter(|s| !text(&s["heading_loc"]).is_empty() && !text(&s["heading_loc"]).contains('$') && list(&s["values_float"]).any(|x| num(x) != 0.0)).take(6).map(|s| format!("{} : {}{}", heading(text(&s["heading_loc"])), steps(&s["values_float"]), if s["is_percentage"] == true { " %" } else { "" })).map(|l| if crate::lang::en() { l.replace(" : ", ": ").replace(" %", "%") } else { l }));
            for (key, own, better) in [("scepter_loc", "Aghanim's Scepter", "values_scepter"), ("shard_loc", "Aghanim's Shard", "values_shard")] {
                let more = fill(text(&a[key]), specials, better);
                if !more.is_empty() {
                    body.push(tf!("{own} : {more}", "{own}: {more}"));
                }
            }
            let stats: Vec<Value> = [("cooldowns", tr!("Recharge", "Cooldown"), " s"), ("mana_costs", "Mana", ""), ("cast_ranges", tr!("Portée", "Range"), "")]
                .iter()
                .filter(|(k, _, _)| list(&a[*k]).any(|x| num(x) > 0.0))
                .map(|(k, label, unit)| json!([label, format!("{}{unit}", steps(&a[*k]))]))
                .collect();
            json!({"icon": format!("{ART}/images/dota_react/abilities/{}.png", text(&a["name"])), "kind": kind, "name": a["name_loc"], "text": body.join("\n"), "stats": stats})
        })
        .collect()
}

pub fn hero(v: &Value) -> &Value {
    &v["result"]["data"]["heroes"][0]
}

pub fn figure(hero: &Value) -> String {
    let s = slug(hero);
    if s.is_empty() { String::new() } else { format!("s:900:{ART}/videos/dota_react/heroes/renders/{s}.png") }
}

pub fn lore(hero: &Value) -> String {
    [text(&hero["hype_loc"]), text(&hero["bio_loc"])].iter().map(|t| lines(t).replace('\n', "\n\n")).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

pub fn facts(hero: &Value) -> Vec<Stat> {
    let one = |k: &str, label: &str| crate::stat(number(num(&hero[k]).round()), label, 0);
    if num(&hero["max_health"]) < 1.0 {
        return vec![];
    }
    vec![one("max_health", tr!("Vie au départ", "Starting health")), one("max_mana", tr!("Mana au départ", "Starting mana")), one("armor", tr!("Armure", "Armor")), one("movement_speed", tr!("Vitesse", "Speed")), one("attack_range", tr!("Portée d'attaque", "Attack range"))]
}

pub fn bought(counts: &Value, shop: &Value) -> Vec<JeuxGroup> {
    let names: HashMap<String, (&str, &str)> = list(&shop["result"]["data"]["itemabilities"]).map(|i| (i["id"].to_string(), (text(&i["name_loc"]), text(&i["name"]).trim_start_matches("item_")))).filter(|i| !i.1 .0.is_empty() && !i.1 .1.starts_with("recipe")).collect();
    [("start_game_items", tr!("Achetés au départ par les pros", "Bought at the start by pros")), ("mid_game_items", tr!("Achetés entre 10 et 25 minutes par les pros", "Bought between 10 and 25 minutes by pros")), ("late_game_items", tr!("Achetés après 25 minutes par les pros", "Bought after 25 minutes by pros"))]
        .into_iter()
        .filter_map(|(key, title)| {
            let mut all: Vec<(f64, &str, &str)> = counts[key].as_object()?.iter().filter_map(|(id, n)| names.get(id).map(|i| (num(n), i.0, i.1))).collect();
            all.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(y.1)));
            let cards: Vec<JeuxCard> = all.iter().take(8).map(|(n, name, key)| JeuxCard { image: ss(format!("{ART}/images/dota_react/items/{key}.png")), title: ss(name), sub: ss(if *n > 1.0 { tr!("achats", "purchases") } else { tr!("achat", "purchase") }), value: ss(fr(*n as i64)), ..Default::default() }).collect();
            (!cards.is_empty()).then(|| JeuxGroup { title: ss(title), cards: ms(cards), cols: 8, ..Default::default() })
        })
        .collect()
}

pub fn medal(rank: i64, place: Option<i64>) -> Option<(String, String)> {
    let name = MEDALS.get(usize::try_from(rank / 10 - 1).ok()?)?;
    let label = if rank >= 80 { name.to_string() } else { format!("{name} {}", rank % 10) };
    let sub = place.filter(|p| *p > 0).map(|p| tf!("Rang {} au classement", "Rank {} on the leaderboard", fr(p))).unwrap_or_else(|| tr!("Rang actuel", "Current rank").into());
    Some((label, sub))
}

pub fn medal_image(rank: i64) -> String {
    format!("https://www.opendota.com/assets/images/dota2/rank_icons/rank_icon_{}.png", (rank / 10).clamp(0, 8))
}

pub fn mode(id: &str) -> &'static str {
    match id {
        "1" | "22" => "All Pick",
        "2" => "Captains Mode",
        "3" => "Random Draft",
        "4" => "Single Draft",
        "5" => "All Random",
        "12" => "Least Played",
        "16" => "Captains Draft",
        "18" => "Ability Draft",
        "23" => "Turbo",
        _ => tr!("Autre mode", "Other mode"),
    }
}

pub fn number_of(who: &str) -> Option<i64> {
    let who = who.trim().trim_end_matches('/');
    let id: i64 = who.rsplit('/').next()?.parse().ok()?;
    let id = if id > 76_561_197_960_265_728 { id - 76_561_197_960_265_728 } else { id };
    (1..=i64::from(u32::MAX)).contains(&id).then_some(id)
}

pub fn head(h: &Value, stats: &Value, id: i64) -> (Vec<String>, u32) {
    let s = list(stats).find(|x| x["id"].as_i64() == Some(id)).unwrap_or(&Value::Null);
    let kind = match h["primary_attr"].as_i64() {
        Some(0) => "str",
        Some(1) => "agi",
        Some(2) => "int",
        Some(3) => "all",
        _ => text(&s["primary_attr"]),
    };
    let (label, color) = attr(kind);
    (std::iter::once(label.to_string()).chain((!s.is_null()).then(|| attack(s).to_string())).collect(), color)
}

pub fn summary(stats: &Value, id: i64) -> Vec<Stat> {
    let all = hero_lines(stats, "all");
    let route = format!("o-heros-fiche/{id}");
    all.iter().enumerate().find(|x| x.1.route == route).map(|(i, l)| vec![crate::stat(letter(i, all.len()).0, "Tier", 0), crate::stat(pct1(l.nums[0]), tr!("Winrate", "Win rate"), good(l.nums[0] >= 0.5)), crate::stat(pct1(l.nums[1]), tr!("Présence", "Pick rate"), 0)]).unwrap_or_default()
}

pub fn ratio(k: f64, d: f64, a: f64) -> String {
    d2((k + a) / d.max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    fn stats() -> Value {
        json!([
            {"id": 1, "name": "npc_dota_hero_antimage", "localized_name": "Anti-Mage", "primary_attr": "agi", "attack_type": "Melee", "pub_pick": 40, "pub_win": 18, "4_pick": 10, "4_win": 6, "8_pick": 0, "8_win": 0, "turbo_picks": 5, "turbo_wins": 1},
            {"id": 2, "name": "npc_dota_hero_axe", "localized_name": "Axe", "primary_attr": "str", "attack_type": "Melee", "pub_pick": 60, "pub_win": 33, "4_pick": 0, "4_win": 0, "turbo_picks": 5, "turbo_wins": 4}
        ])
    }

    #[test]
    fn heroes_by_rank() {
        let l = hero_lines(&stats(), "all");
        assert_eq!((l.len(), l[0].name.as_str(), l[0].nums.clone(), l[0].cells[1].text.as_str()), (2, "Axe", vec![0.55, 6.0, 60.0], "S"));
        assert_eq!(l[1].route, "o-heros-fiche/1");
        assert_eq!(hero_lines(&stats(), "4").len(), 1);
        assert_eq!(ranks(&stats()).into_iter().map(|r| r.0).collect::<Vec<_>>(), ["all", "4", "turbo"]);
        assert_eq!(rank_rows(&stats(), 1).len(), 2);
        assert!(portrait(&stats(), "1").ends_with("/crops/antimage.png") && portrait(&stats(), "9").is_empty());
    }

    #[test]
    fn values_replace_their_names() {
        let s = json!([{"name": "Bonus", "values_float": [10, 20.5], "values_scepter": [30]}, {"name": "same", "values_float": [2.0, 2.0]}]);
        assert_eq!(fill("Gagne %bonus% %% pendant %same%&nbsp;s<br>100 % sûr, %rien%", &s, "values_float"), "Gagne 10 / 20,5 % pendant 2 s\n100 % sûr, ?");
        assert_eq!(fill("%bonus%%%", &s, "values_scepter"), "30%");
        assert_eq!(heading("<b>PV MAX.</b> DU HÉROS\u{a0}:"), "PV max. du héros");
    }

    #[test]
    fn hero_sheet() {
        let h = json!({"name": "npc_dota_hero_antimage", "primary_attr": 1, "max_health": 620, "armor": 6.17, "abilities": [
            {"name": "a", "name_loc": "Mana Break", "desc_loc": "Brûle.", "type": 0, "cooldowns": [30, 26], "mana_costs": [0], "special_values": [{"name": "x", "heading_loc": "MANA CONSUMÉ\u{a0}:", "values_float": [25, 30], "is_percentage": true}, {"name": "y", "heading_loc": "RIEN :", "values_float": [0]}], "scepter_loc": "Plus fort."},
            {"name": "b", "name_loc": "Mana Void", "desc_loc": "Explose.", "type": 1},
            {"name": "c", "name_loc": "Inné", "desc_loc": "Toujours là.", "ability_is_innate": true},
            {"name": "d", "name_loc": "", "desc_loc": ""}
        ]});
        let l = spells(&h);
        assert_eq!(l.as_array().unwrap().iter().map(|x| x["kind"].as_str().unwrap()).collect::<Vec<_>>(), ["Capacité 1", "Ultime", "Capacité innée"]);
        assert_eq!((l[0]["text"].as_str(), l[0]["stats"].clone()), (Some("Brûle.\nMana consumé : 25 / 30 %\nAghanim's Scepter : Plus fort."), json!([["Recharge", "30 / 26 s"]])));
        assert_eq!((facts(&h)[0].value.as_str(), facts(&h)[2].value.as_str()), ("620", "6"));
        assert_eq!(head(&h, &stats(), 1).0, ["Agilité", "Corps à corps"]);
        assert!(facts(&Value::Null).is_empty() && figure(&Value::Null).is_empty());
    }

    #[test]
    fn items_of_the_pros() {
        let shop = json!({"result": {"data": {"itemabilities": [{"id": 1, "name": "item_blink", "name_loc": "Blink Dagger"}, {"id": 2, "name": "item_recipe_x", "name_loc": "Recette"}, {"id": 3, "name": "item_tango", "name_loc": "Tango"}]}}});
        let g = bought(&json!({"start_game_items": {"3": 1, "2": 90}, "mid_game_items": {"1": 5, "3": 9, "77": 4}, "late_game_items": {}}), &shop);
        assert_eq!((g.len(), g[1].cards.row_count(), g[1].cards.row_data(0).unwrap().title.as_str()), (2, 2, "Tango"));
        assert!(bought(&Value::Null, &shop).is_empty());
    }

    #[test]
    fn players_and_ranks() {
        assert_eq!(medal(42, None).unwrap().0, "Archon 2");
        assert_eq!(medal(80, Some(1200)).unwrap(), ("Immortal".to_string(), format!("Rang {} au classement", fr(1200))));
        assert!(medal(0, None).is_none() && medal(5, None).is_none());
        assert_eq!((number_of("105248644"), number_of("https://steamcommunity.com/profiles/76561197960265738/"), number_of("Miracle-"), number_of("0")), (Some(105_248_644), Some(10), None, None));
        assert_eq!((mode("22"), mode("99")), ("All Pick", "Autre mode"));
    }
}
