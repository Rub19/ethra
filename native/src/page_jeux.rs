use crate::net::{json_now, json_url};
use crate::page_profile::{col, iconed, row, sort_col, toned, txt};
use crate::text::{ago, d1, d2, fold, fr, mmss, pct1};
use crate::{good, ms, on_ui, opt, spawn, ss, App, Cell, Data, JeuxCard, JeuxData, Opt};
use serde_json::Value;
use slint::ComponentHandle;
use std::collections::HashMap;
use std::sync::Arc;

const DL: &str = "https://api.deadlock-api.com/v1";

#[derive(Default)]
pub struct JeuxState {
    view: String,
    q: String,
    sort: usize,
    asc: bool,
    cat: String,
    err: String,
    data: HashMap<String, Arc<Value>>,
}

struct Line {
    name: String,
    group: String,
    nums: Vec<f64>,
    cells: Vec<Cell>,
}

pub fn game_of(page: &str) -> Option<&'static str> {
    match page.get(..2)? {
        "d-" => Some("deadlock"),
        "f-" => Some("fortnite"),
        "c-" => Some("cs2"),
        _ => None,
    }
}

pub fn home(game: &str) -> Option<&'static str> {
    match game {
        "deadlock" => Some("d-heros"),
        "fortnite" => Some("f-boutique"),
        "cs2" => Some("c-skins"),
        _ => None,
    }
}

fn steam_id() -> Option<i64> {
    if let Ok(v) = std::env::var("KAIRO_STEAM_ID") {
        return v.parse().ok();
    }
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let steam = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?;
    let live = steam.open_subkey("ActiveProcess").and_then(|k| k.get_value::<u32, _>("ActiveUser")).ok().filter(|i| *i > 0).map(i64::from);
    live.or_else(|| {
        let dir: String = steam.get_value("SteamPath").ok()?;
        last_user(&std::fs::read_to_string(format!("{dir}/config/loginusers.vdf")).ok()?)
    })
}

pub fn last_user(vdf: &str) -> Option<i64> {
    let mut id = None;
    for l in vdf.lines() {
        let w: Vec<&str> = l.split('"').collect();
        if let Some(n) = w.get(1).and_then(|x| x.parse::<i64>().ok()).filter(|n| *n > 76_561_197_960_265_728) {
            id = Some(n - 76_561_197_960_265_728);
        }
        if w.get(1).is_some_and(|k| k.eq_ignore_ascii_case("MostRecent")) && w.get(3) == Some(&"1") {
            return id;
        }
    }
    None
}

fn sources(view: &str) -> Vec<(&'static str, String, bool)> {
    let heroes = ("heros", format!("{DL}/assets/heroes?language=french&only_active=true"), true);
    match view {
        "d-heros" => vec![heroes, ("stats", format!("{DL}/analytics/hero-stats"), true)],
        "d-objets" => vec![("objets", format!("{DL}/assets/items/by-type/upgrade?language=french"), true), ("achats", format!("{DL}/analytics/item-stats"), true)],
        "d-classement" => vec![heroes, ("top", format!("{DL}/leaderboard/Europe"), true)],
        "d-profil" => match steam_id() {
            Some(id) => vec![heroes, ("rangs", format!("{DL}/assets/ranks?language=french"), true), ("moi", format!("{DL}/players/steam?account_ids={id}"), true), ("parties", format!("{DL}/players/{id}/match-history"), false), ("rang", format!("{DL}/players/{id}/rank"), false)],
            None => vec![],
        },
        "f-boutique" => vec![("boutique", format!("https://fortnite-api.com/v2/shop?language=fr&jour={}", chrono::Utc::now().format("%Y-%m-%d")), true)],
        "f-carte" => vec![("carte", "https://fortnite-api.com/v1/map?language=fr".into(), true)],
        "f-actus" => vec![("actus", "https://fortnite-api.com/v2/news/br?language=fr".into(), true)],
        _ => vec![("skins", "https://raw.githubusercontent.com/ByMykel/CSGO-API/main/public/api/en/skins.json".into(), true)],
    }
}

pub fn open(a: &mut App, view: &str) {
    a.jeux = JeuxState { view: view.into(), sort: 1, asc: view == "d-classement", cat: if view == "c-skins" { "Rifles".into() } else { String::new() }, ..Default::default() };
    a.ui.global::<Data>().set_jeux_q(ss(""));
    a.ui.global::<Data>().set_jeux(JeuxData { loading: true, title: ss(title(view)), ..Default::default() });
    let list = sources(view);
    if list.is_empty() {
        a.jeux.err = "Ouvre Steam une première fois sur ce PC pour que Kairo trouve ton compte.".into();
        return render(a);
    }
    let gen = a.gen;
    spawn(async move {
        let mut set = tokio::task::JoinSet::new();
        for (key, url, keep) in list {
            set.spawn(async move { (key, if keep { json_url(&url).await } else { json_now(url).await }) });
        }
        let got = set.join_all().await;
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            for (k, r) in got {
                match r {
                    Ok(v) => {
                        a.jeux.data.insert(k.into(), Arc::new(v));
                    }
                    Err(_) if k == "rang" || k == "moi" => {}
                    Err(e) => a.jeux.err = crate::text::friendly_error(&e),
                }
            }
            render(a);
        });
    });
}

fn title(view: &str) -> &'static str {
    match view {
        "d-heros" => "Héros",
        "d-objets" => "Objets",
        "d-classement" => "Classement",
        "d-profil" => "Profil",
        "f-boutique" => "Boutique du jour",
        "f-carte" => "Carte",
        "f-actus" => "Actualités",
        _ => "Skins",
    }
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn text<'a>(v: &'a Value) -> &'a str {
    v.as_str().unwrap_or_default()
}

fn heroes(v: &Value) -> HashMap<i64, (String, String)> {
    list(v).filter_map(|h| Some((h["id"].as_i64()?, (text(&h["name"]).to_string(), text(&h["images"]["icon_image_small"]).to_string())))).collect()
}

pub fn letter(rank: usize, total: usize) -> (&'static str, i32) {
    match rank * 100 / total.max(1) {
        0..=14 => ("S", 1),
        15..=39 => ("A", 2),
        40..=69 => ("B", 3),
        _ => ("C", 4),
    }
}

fn tier(name: &str, tone: i32) -> Cell {
    Cell { kind: 1, ..toned(name, tone) }
}

fn hero_lines(names: &Value, stats: &Value) -> Vec<Line> {
    let names = heroes(names);
    let total: f64 = list(stats).map(|s| num(&s["matches"])).sum::<f64>() / 12.0;
    let mut rows: Vec<&Value> = list(stats).filter(|s| num(&s["matches"]) > 0.0 && s["hero_id"].as_i64().is_some_and(|i| names.contains_key(&i))).collect();
    let wr = |s: &Value| num(&s["wins"]) / num(&s["matches"]).max(1.0);
    rows.sort_by(|x, y| wr(y).total_cmp(&wr(x)));
    let n = rows.len();
    rows.iter()
        .enumerate()
        .map(|(i, s)| {
            let (name, icon) = &names[&s["hero_id"].as_i64().unwrap_or(0)];
            let m = num(&s["matches"]);
            let kda = (num(&s["total_kills"]) + num(&s["total_assists"])) / num(&s["total_deaths"]).max(1.0);
            let (pick, souls) = (m / total.max(1.0), num(&s["total_net_worth"]) / m);
            let (l, t) = letter(i, n);
            Line { name: name.clone(), group: String::new(), nums: vec![wr(s), pick, kda, souls, m], cells: vec![iconed(name, icon), tier(l, t), toned(pct1(wr(s)), good(wr(s) >= 0.5)), txt(pct1(pick)), txt(d2(kda)), txt(fr(souls as i64)), txt(fr(m as i64))] }
        })
        .collect()
}

const SLOTS: [(&str, &str); 3] = [("weapon", "Arme"), ("vitality", "Vitalité"), ("spirit", "Esprit")];

fn item_lines(items: &Value, stats: &Value) -> Vec<Line> {
    let known: HashMap<i64, &Value> = list(items).filter(|i| i["shopable"] == true && i["disabled"] != true).filter_map(|i| Some((i["id"].as_i64()?, i))).collect();
    list(stats)
        .filter_map(|s| {
            let i = known.get(&s["item_id"].as_i64()?)?;
            let m = num(&s["matches"]);
            let wr = num(&s["wins"]) / m.max(1.0);
            let slot = text(&i["item_slot_type"]);
            let label = SLOTS.iter().find(|x| x.0 == slot).map(|x| x.1).unwrap_or("Autre");
            let name = text(&i["name"]);
            let icon = i["shop_image"].as_str().or(i["image"].as_str()).unwrap_or_default();
            let (cost, at) = (num(&i["cost"]), num(&s["avg_buy_time_s"]));
            (m > 500.0).then(|| Line { name: name.into(), group: slot.into(), nums: vec![wr, cost, at, m], cells: vec![iconed(name, icon), toned(label, 4), toned(pct1(wr), good(wr >= 0.5)), txt(fr(cost as i64)), txt(mmss(at)), txt(fr(m as i64))] })
        })
        .collect()
}

fn top_lines(names: &Value, top: &Value) -> Vec<Line> {
    let names = heroes(names);
    list(&top["entries"])
        .take(200)
        .map(|e| {
            let icons: Vec<_> = list(&e["top_hero_ids"]).filter_map(|h| names.get(&h.as_i64()?)).map(|h| ss(&h.1)).collect();
            let name = text(&e["account_name"]);
            Line { name: name.into(), group: String::new(), nums: vec![num(&e["rank"])], cells: vec![txt(name), txt(fr(num(&e["rank"]) as i64)), Cell { kind: 2, icons: ms(icons), ..txt("") }] }
        })
        .collect()
}

fn won(m: &Value) -> bool {
    m["match_result"] == m["player_team"]
}

fn match_lines(names: &Value, games: &Value) -> Vec<Line> {
    let names = heroes(names);
    list(games)
        .take(100)
        .map(|m| {
            let none = (String::from("Héros"), String::new());
            let (name, icon) = names.get(&m["hero_id"].as_i64().unwrap_or(0)).unwrap_or(&none);
            let w = won(m);
            let (k, d, s) = (num(&m["player_kills"]), num(&m["player_deaths"]), num(&m["player_assists"]));
            let (t, len, souls) = (num(&m["start_time"]), num(&m["match_duration_s"]), num(&m["net_worth"]));
            Line {
                name: name.clone(),
                group: String::new(),
                nums: vec![t, f64::from(w), (k + s) / d.max(1.0), souls, len],
                cells: vec![iconed(name, icon), toned(ago(t as i64 * 1000), 4), toned(if w { "Victoire" } else { "Défaite" }, good(w)), txt(format!("{k} / {d} / {s}")), txt(fr(souls as i64)), txt(mmss(len))],
            }
        })
        .collect()
}

fn shown(st: &JeuxState, mut lines: Vec<Line>) -> Vec<Line> {
    let q = fold(st.q.trim());
    lines.retain(|l| (st.cat.is_empty() || l.group == st.cat) && fold(&l.name).contains(&q));
    lines.sort_by(|x, y| {
        let c = if st.sort == 0 { fold(&x.name).cmp(&fold(&y.name)) } else { x.nums.get(st.sort - 1).unwrap_or(&0.0).total_cmp(y.nums.get(st.sort - 1).unwrap_or(&0.0)) };
        if st.asc { c } else { c.reverse() }
    });
    lines
}

fn shop(v: &Value) -> Vec<(String, JeuxCard)> {
    let mut out: Vec<(i64, String, JeuxCard)> = list(&v["data"]["entries"])
        .filter_map(|e| {
            let first = ["brItems", "tracks", "instruments", "cars", "legoKits", "beans"].iter().find_map(|k| e[*k].get(0));
            let name = e["bundle"]["name"].as_str().or_else(|| first.and_then(|i| i["name"].as_str().or(i["title"].as_str())))?;
            let image = e["bundle"]["image"].as_str().or_else(|| e["newDisplayAsset"]["renderImages"][0]["image"].as_str()).or_else(|| first.and_then(|i| i["images"]["featured"].as_str().or(i["images"]["large"].as_str()).or(i["images"]["icon"].as_str()).or(i["albumArt"].as_str())))?;
            let kind = if e["bundle"].is_object() { "Lot" } else { first.and_then(|i| i["type"]["displayValue"].as_str()).unwrap_or("Musique") };
            let section = text(&e["layout"]["name"]).trim();
            let (price, full) = (e["finalPrice"].as_i64()?, e["regularPrice"].as_i64().unwrap_or(0));
            let color = u32::from_str_radix(e["colors"]["color1"].as_str().and_then(|c| c.get(..6)).unwrap_or("2a2433"), 16).unwrap_or(0x2a2433);
            Some((-e["layout"]["rank"].as_i64().unwrap_or(0), section.to_string(), JeuxCard { image: ss(image), title: ss(name), sub: ss(kind), value: ss(fr(price)), old: ss(if full > price { fr(full) } else { String::new() }), color: slint::Color::from_argb_encoded(0xff00_0000 | color) }))
        })
        .collect();
    out.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)));
    out.into_iter().map(|x| (x.1, x.2)).collect()
}

const CS_KINDS: [(&str, &str); 7] = [("Rifles", "Fusils"), ("Pistols", "Pistolets"), ("SMGs", "Mitraillettes"), ("Heavy", "Lourdes"), ("Knives", "Couteaux"), ("Gloves", "Gants"), ("", "Tout")];

fn skins(v: &Value, cat: &str, q: &str) -> Vec<JeuxCard> {
    let q = fold(q.trim());
    list(v)
        .filter(|s| (cat.is_empty() || s["category"]["name"] == cat) && fold(text(&s["name"])).contains(&q))
        .map(|s| {
            let name = text(&s["name"]);
            let (weapon, skin) = name.split_once(" | ").unwrap_or((name, "D'origine"));
            let color = u32::from_str_radix(text(&s["rarity"]["color"]).trim_start_matches('#'), 16).unwrap_or(0x8f97a8);
            JeuxCard { image: ss(text(&s["image"])), title: ss(skin), sub: ss(weapon), value: ss(match (s["min_float"].as_f64(), s["max_float"].as_f64()) {
                (Some(a), Some(b)) => format!("Usure {} à {}", d2(a), d2(b)),
                _ => String::new(),
            }), color: slint::Color::from_argb_encoded(0xff00_0000 | color), ..Default::default() }
        })
        .collect()
}

fn select(all: &[(&str, &str)], on: &str) -> Vec<Opt> {
    all.iter().map(|(k, l)| opt(format!("jcat:{k}"), l, *k == on)).collect()
}

pub fn render(a: &mut App) {
    let st = &a.jeux;
    let get = |k: &str| st.data.get(k).cloned().unwrap_or_default();
    let mut out = JeuxData { title: ss(title(&st.view)), error: ss(&st.err), search: true, ..Default::default() };
    let table = |heads: &[(&str, f32)], lines: Vec<Line>, out: &mut JeuxData| {
        let lines = shown(st, lines);
        let mut cols = vec![col("#", 44.0)];
        cols.extend(heads.iter().enumerate().map(|(i, (l, px))| {
            let key = l.trim_start_matches('-');
            if l.starts_with('-') { col(key, *px) } else { sort_col(key, *px, format!("jsort:{}", heads[..i].iter().filter(|h| !h.0.starts_with('-')).count()), heads[..i].iter().filter(|h| !h.0.starts_with('-')).count() == st.sort, !st.asc) }
        }));
        out.cols = ms(cols);
        out.rows = ms(lines
            .into_iter()
            .enumerate()
            .map(|(i, l)| {
                let mut c = vec![toned((i + 1).to_string(), 4)];
                c.extend(l.cells);
                row(c, "")
            })
            .collect());
    };
    match st.view.as_str() {
        "d-heros" => {
            out.text = ss("Toutes les parties des 30 derniers jours, d'après deadlock-api.com. Les 15 % de héros qui gagnent le plus sont en S.");
            table(&[("Héros", 0.0), ("-Tier", 70.0), ("Winrate", 100.0), ("Présence", 100.0), ("KDA", 80.0), ("Âmes", 100.0), ("Parties", 120.0)], hero_lines(&get("heros"), &get("stats")), &mut out);
        }
        "d-objets" => {
            out.text = ss("Winrate de chaque objet quand il est acheté, d'après deadlock-api.com.");
            let mut tabs = vec![("", "Tous")];
            tabs.extend(SLOTS);
            out.cats = ms(select(&tabs, &st.cat));
            table(&[("Objet", 0.0), ("-Type", 100.0), ("Winrate", 100.0), ("Prix", 90.0), ("Acheté vers", 120.0), ("Parties", 120.0)], item_lines(&get("objets"), &get("achats")), &mut out);
        }
        "d-classement" => {
            out.text = ss("Les 200 meilleurs joueurs d'Europe et leurs héros favoris.");
            table(&[("Joueur", 0.0), ("Place", 100.0), ("-Héros", 220.0)], top_lines(&get("heros"), &get("top")), &mut out);
        }
        "d-profil" => {
            out.search = false;
            let games = get("parties");
            let all: Vec<&Value> = list(&games).collect();
            let me = get("moi");
            let who = text(&me[0]["personaname"]);
            if who.is_empty() { out.text = ss("Ton compte Steam est trouvé tout seul."); } else { out.title = ss(who); }
            let badge = get("rang")["badge"].as_i64().unwrap_or(0);
            let ranks = get("rangs");
            if let Some(r) = list(&ranks).find(|r| r["tier"].as_i64() == Some(badge / 10)).filter(|_| badge > 0) {
                out.text = ss(format!("{} {}", text(&r["name"]), badge % 10));
                out.badge = ss(text(&r["images"]["large"]));
            }
            if all.is_empty() && st.err.is_empty() {
                out.error = ss("Aucune partie Deadlock trouvée sur ton compte Steam. Kairo demande tes parties à deadlock-api.com, avec ton numéro de compte Steam public.");
            } else if !all.is_empty() {
                let last = &all[..all.len().min(20)];
                let w = last.iter().filter(|m| won(m)).count() as f64 / last.len() as f64;
                let sum = |k: &str| last.iter().map(|m| num(&m[k])).sum::<f64>();
                let kda = (sum("player_kills") + sum("player_assists")) / sum("player_deaths").max(1.0);
                let per = sum("net_worth") / (sum("match_duration_s") / 60.0).max(1.0);
                out.stats = ms(vec![crate::stat(crate::text::pct0(w), "Winrate, 20 dernières", good(w >= 0.5)), crate::stat(d2(kda), "KDA", 0), crate::stat(fr(per as i64), "Âmes par minute", 0), crate::stat(d1(sum("last_hits") / last.len() as f64), "Derniers coups", 0), crate::stat(fr(all.len() as i64), "Parties", 0)]);
                table(&[("Héros", 0.0), ("Quand", 130.0), ("Résultat", 110.0), ("KDA", 120.0), ("Âmes", 100.0), ("Durée", 90.0)], match_lines(&get("heros"), &games), &mut out);
            }
        }
        "f-boutique" => {
            let all = shop(&get("boutique"));
            let q = fold(st.q.trim());
            let mut names: Vec<&str> = vec![];
            all.iter().for_each(|x| if !x.0.is_empty() && !names.contains(&x.0.as_str()) { names.push(&x.0) });
            let mut cats = vec![opt("jcat:", "Toute la boutique", st.cat.is_empty())];
            cats.extend(names.iter().map(|n| opt(format!("jcat:{n}"), n, *n == st.cat)));
            out.pick_label = ss(if st.cat.is_empty() { "Toute la boutique" } else { &st.cat });
            out.pick = ms(cats);
            out.text = ss("Les prix sont en V-Bucks. La boutique change chaque nuit, à 1 h ou 2 h.");
            out.cards = ms(all.iter().filter(|x| (st.cat.is_empty() || x.0 == st.cat) && fold(&x.1.title).contains(&q)).map(|x| x.1.clone()).collect());
        }
        "f-carte" => {
            out.search = false;
            out.picture = ss(text(&get("carte")["data"]["images"]["pois"]));
        }
        "f-actus" => {
            out.search = false;
            out.news = ms(list(&get("actus")["data"]["motds"]).filter(|m| m["hidden"] != true && text(&m["title"]).len() > 2).map(|m| JeuxCard { image: ss(text(&m["image"])), title: ss(text(&m["title"])), sub: ss(text(&m["body"])), ..Default::default() }).collect());
        }
        _ => {
            out.text = ss("Tous les skins du jeu, avec leur rareté et leur usure possible. Les noms sont en anglais.");
            out.cats = ms(select(&CS_KINDS, &st.cat));
            out.cards = ms(skins(&get("skins"), &st.cat, &st.q));
        }
    }
    a.data().set_jeux(out);
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("jsort:") {
        let k = k.parse().unwrap_or(1);
        a.jeux.asc = if a.jeux.sort == k { !a.jeux.asc } else { k == 0 };
        a.jeux.sort = k;
    } else if let Some(k) = key.strip_prefix("jcat:") {
        a.jeux.cat = k.into();
    } else if let Some(k) = key.strip_prefix("jq:") {
        a.jeux.q = k.into();
    } else {
        return false;
    }
    render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steam_account() {
        let vdf = "\"users\"\n{\n\"76561197960265729\"\n{\n\"MostRecent\" \"0\"\n}\n\"76561197960265738\"\n{\n\"MostRecent\" \"1\"\n}\n}";
        assert_eq!(last_user(vdf), Some(10));
        assert_eq!(last_user(""), None);
        assert_eq!((game_of("d-heros"), game_of("champion"), game_of("x")), (Some("deadlock"), None, None));
    }

    #[test]
    fn heroes_are_ranked_and_sorted() {
        let h = json!([{"id": 1, "name": "Abrams", "images": {}}, {"id": 2, "name": "Vindicta", "images": {}}]);
        let s = json!([{"hero_id": 1, "wins": 40, "matches": 100, "total_deaths": 1}, {"hero_id": 2, "wins": 60, "matches": 100, "total_deaths": 1}, {"hero_id": 9, "wins": 9, "matches": 9}]);
        let l = hero_lines(&h, &s);
        assert_eq!((l.len(), l[0].name.as_str(), l[0].cells[1].text.as_str()), (2, "Vindicta", "S"));
        let st = JeuxState { sort: 1, asc: true, ..Default::default() };
        assert_eq!(shown(&st, l)[0].name, "Abrams");
        assert!(won(&json!({"match_result": 1, "player_team": 1})));
    }

    #[test]
    fn shop_and_skins() {
        let v = json!({"data": {"entries": [{"finalPrice": 500, "regularPrice": 800, "layout": {"name": "Fête ", "rank": 3}, "newDisplayAsset": {"renderImages": [{"image": "u"}]}, "brItems": [{"name": "Lance", "type": {"displayValue": "Pioche"}}]}, {"finalPrice": 1}]}});
        let s = shop(&v);
        assert_eq!((s.len(), s[0].0.as_str(), s[0].1.sub.as_str(), s[0].1.old.as_str()), (1, "Fête", "Pioche", "800"));
        let k = json!([{"name": "AK-47 | Redline", "category": {"name": "Rifles"}, "rarity": {"color": "#d32ce6"}, "min_float": 0.1, "max_float": 0.7}]);
        assert_eq!(skins(&k, "Rifles", "red")[0].title, "Redline");
        assert!(skins(&k, "Pistols", "").is_empty());
    }
}
