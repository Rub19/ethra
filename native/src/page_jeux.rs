use crate::jeux_plus as plus;
use crate::net::{json_now, json_url};
use crate::page_profile::{col, iconed, row, sort_col, toned, txt};
use crate::text::{ago, d1, d2, fold, fr, mmss, pct1};
use crate::{good, ms, on_ui, opt, spawn, ss, App, Cell, Data, JeuxCard, JeuxData, JeuxGroup, Opt};
use serde_json::Value;
use slint::{ComponentHandle, Model};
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
    rank: String,
    id: i64,
    err: String,
    data: HashMap<String, Arc<Value>>,
}

impl JeuxState {
    pub fn fail(&mut self, e: String) {
        self.err = e;
    }
}

struct Line {
    name: String,
    group: String,
    nums: Vec<f64>,
    route: String,
    cells: Vec<Cell>,
}

pub fn game_of(page: &str) -> Option<&'static str> {
    if ["t-objets", "t-augments"].contains(&page) {
        return Some("tft");
    }
    match page.get(..2)? {
        "d-" => Some("deadlock"),
        "f-" => Some("fortnite"),
        "c-" => Some("cs2"),
        "a-" => Some("apex"),
        "r-" => Some("rivals"),
        _ => None,
    }
}

pub fn home(game: &str) -> Option<&'static str> {
    match game {
        "deadlock" => Some("d-accueil"),
        "fortnite" => Some("f-accueil"),
        "cs2" => Some("c-accueil"),
        "apex" => Some("a-accueil"),
        "rivals" => Some("r-accueil"),
        _ => None,
    }
}

pub fn steam_dir() -> Option<String> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?.get_value("SteamPath").ok()
}

pub fn steam_id() -> Option<i64> {
    if let Ok(v) = std::env::var("KAIRO_STEAM_ID") {
        return v.parse().ok();
    }
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let steam = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?;
    let live = steam.open_subkey("ActiveProcess").and_then(|k| k.get_value::<u32, _>("ActiveUser")).ok().filter(|i| *i > 0).map(i64::from);
    live.or_else(|| {
        let dir = steam_dir()?;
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

fn home_sources(view: &str) -> Vec<(&'static str, String, bool)> {
    let Some(app) = game_of(view).and_then(plus::steam_app) else { return vec![] };
    vec![
        ("actus", format!("https://store.steampowered.com/events/ajaxgetpartnereventspageable/?clan_accountid=0&appid={app}&offset=0&count=12&l=french"), true),
        ("enligne", format!("https://api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={app}"), false),
    ]
}

fn sources(view: &str, id: i64) -> Vec<(&'static str, String, bool)> {
    let heroes = ("heros", format!("{DL}/assets/heroes?language=french&only_active=true"), true);
    match view {
        "d-heros" => vec![heroes, ("stats", format!("{DL}/analytics/hero-stats"), true)],
        "d-accueil" => [home_sources(view), sources("d-heros", 0)].concat(),
        "r-accueil" => [home_sources(view), sources("r-heros", 0)].concat(),
        "c-accueil" | "a-accueil" => home_sources(view),
        "f-accueil" => [sources("f-actus", 0), sources("f-boutique", 0)].concat(),
        "d-heros-fiche" => vec![
            heroes,
            ("heros1", format!("{DL}/assets/heroes/{id}?language=french"), true),
            ("stats", format!("{DL}/analytics/hero-stats"), true),
            ("objets", format!("{DL}/assets/items/by-type/upgrade?language=french"), true),
            ("achats", format!("{DL}/analytics/item-stats?hero_id={id}"), true),
            ("duels", format!("{DL}/analytics/hero-counter-stats"), true),
        ],
        "t-objets" => vec![("tft", "plus:tft-objets".into(), true)],
        "t-augments" => vec![("tft", "plus:tft-augments".into(), true)],
        "r-heros" => vec![("rivals", "plus:rivals".into(), true)],
        "a-legendes" => vec![("legendes", "plus:legendes".into(), true)],
        "a-armes" => vec![("armes", "plus:armes".into(), true)],
        "c-caisses" => vec![("caisses", "https://raw.githubusercontent.com/ByMykel/CSGO-API/main/public/api/en/crates.json".into(), true)],
        "f-nouveautes" => vec![("neuf", "https://fortnite-api.com/v2/cosmetics/new?language=fr".into(), true)],
        "d-objets" => vec![("objets", format!("{DL}/assets/items/by-type/upgrade?language=french"), true), ("achats", format!("{DL}/analytics/item-stats"), true)],
        "d-direct" => vec![heroes, ("stats", format!("{DL}/analytics/hero-stats"), true), ("direct", format!("{DL}/matches/active"), false)],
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

pub fn open(a: &mut App, view: &str, id: Option<String>) {
    let id = id.and_then(|x| x.parse().ok()).unwrap_or(0);
    a.jeux = JeuxState { view: view.into(), sort: if view == "d-direct" { 4 } else { 1 }, asc: view == "d-classement", cat: match view {
        "c-skins" => "Rifles".into(),
        "c-caisses" => "Case".into(),
        "t-objets" => "core".into(),
        _ => String::new(),
    }, rank: "all".into(), id, ..Default::default() };
    a.ui.global::<Data>().set_jeux_q(ss(""));
    a.ui.global::<Data>().set_jeux(JeuxData { loading: true, title: ss(title(view)), ..Default::default() });
    if view == "c-direct" {
        crate::cs2::listen();
        return render(a);
    }
    load(a, view.into(), id);
}

fn load(a: &mut App, view: String, id: i64) {
    let list = sources(&view, id);
    if list.is_empty() {
        a.jeux.err = "Ouvre Steam une première fois sur ce PC pour que Kairo trouve ton compte.".into();
        return render(a);
    }
    let gen = a.gen;
    spawn(async move {
        let mut set = tokio::task::JoinSet::new();
        for (key, url, keep) in list {
            set.spawn(async move { (key, if let Some(p) = url.strip_prefix("plus:") { plus::load(p).await } else if keep { json_url(&url).await } else { json_now(url).await }) });
        }
        let got = set.join_all().await;
        on_ui(move |a| {
            if a.gen != gen || a.jeux.id != id {
                return;
            }
            a.jeux.err.clear();
            for (k, r) in got {
                match r {
                    Ok(v) => {
                        a.jeux.data.insert(k.into(), Arc::new(v));
                    }
                    Err(_) if ["rang", "moi", "enligne", "duels"].contains(&k) => {}
                    Err(e) => a.jeux.err = crate::text::friendly_error(&e),
                }
            }
            render(a);
            if view == "d-direct" {
                spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    on_ui(move |a| {
                        if a.gen == gen {
                            load(a, view, id);
                        }
                    });
                });
            }
        });
    });
}

fn title(view: &str) -> &'static str {
    match view {
        "d-heros" => "Héros",
        "d-objets" | "t-objets" => "Objets",
        "t-augments" => "Augments",
        "d-classement" => "Classement",
        "d-profil" => "Profil",
        "d-direct" | "c-direct" => "Partie en direct",
        "d-accueil" => "Deadlock",
        "f-accueil" => "Fortnite",
        "c-accueil" => "Counter-Strike 2",
        "a-accueil" => "Apex Legends",
        "r-accueil" => "Marvel Rivals",
        "r-heros" => "Héros",
        "a-legendes" => "Légendes",
        "a-armes" => "Armes",
        "c-caisses" => "Caisses",
        "f-nouveautes" => "Nouveautés",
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
            Line { name: name.clone(), group: String::new(), route: format!("d-heros-fiche/{}", s["hero_id"]), nums: vec![wr(s), pick, kda, souls, m], cells: vec![iconed(name, icon), tier(l, t), toned(pct1(wr(s)), good(wr(s) >= 0.5)), txt(pct1(pick)), txt(d2(kda)), txt(fr(souls as i64)), txt(fr(m as i64))] }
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
            (m > 500.0).then(|| Line { name: name.into(), group: slot.into(), route: String::new(), nums: vec![wr, cost, at, m], cells: vec![iconed(name, icon), toned(label, 4), toned(pct1(wr), good(wr >= 0.5)), txt(fr(cost as i64)), txt(mmss(at)), txt(fr(m as i64))] })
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
            Line { name: name.into(), group: String::new(), route: String::new(), nums: vec![num(&e["rank"])], cells: vec![txt(name), Cell { kind: 2, icons: ms(icons), ..txt("") }] }
        })
        .collect()
}

fn mode(m: &Value) -> &'static str {
    match (m["game_mode_parsed"] == "KECitadelGameModeStreetBrawl", m["match_mode_parsed"] == "Ranked") {
        (true, _) => "Bagarre de rue",
        (_, true) => "Classé",
        _ => "Normal",
    }
}

fn live_lines(names: &Value, games: &Value, now: f64) -> Vec<Line> {
    let names = heroes(names);
    list(games)
        .map(|m| {
            let team = |t: i64| Cell { kind: 2, icons: ms(list(&m["players"]).filter(|p| p["team"].as_i64() == Some(t)).filter_map(|p| names.get(&p["hero_id"].as_i64()?)).map(|h| ss(&h.1)).collect()), ..txt("") };
            let (x, y, len, eyes) = (num(&m["net_worth_team_0"]), num(&m["net_worth_team_1"]), (now - num(&m["start_time"])).max(0.0), num(&m["spectators"]));
            Line { name: mode(m).into(), group: mode(m).into(), route: String::new(), nums: vec![x, y, len, eyes], cells: vec![txt(mode(m)), team(0), toned(fr(x as i64), good(x >= y)), team(1), toned(fr(y as i64), good(y >= x)), txt(mmss(len)), txt(eyes.to_string())] }
        })
        .collect()
}

fn own_game<'a>(games: &'a Value, me: i64) -> Option<(&'a Value, i64)> {
    list(games).find_map(|m| list(&m["players"]).find(|p| p["account_id"].as_i64() == Some(me)).and_then(|p| Some((m, p["team"].as_i64()?))))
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
                route: format!("d-heros-fiche/{}", m["hero_id"]),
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
            Some((-e["layout"]["rank"].as_i64().unwrap_or(0), section.to_string(), JeuxCard { image: ss(image), title: ss(name), sub: ss(kind), value: ss(fr(price)), old: ss(if full > price { fr(full) } else { String::new() }), color: slint::Color::from_argb_encoded(0xff00_0000 | color), ..Default::default() }))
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

fn motds(v: &Value) -> Vec<JeuxCard> {
    list(&v["data"]["motds"]).filter(|m| m["hidden"] != true && text(&m["title"]).len() > 2).map(|m| JeuxCard { image: ss(text(&m["image"])), title: ss(text(&m["title"])), sub: ss(text(&m["body"])), ..Default::default() }).collect()
}

fn tint(c: u32) -> slint::Color {
    slint::Color::from_argb_encoded(0xff00_0000 | c)
}

const ROLES: [(&str, &str); 4] = [("", "Tous"), ("vanguard", "Avant-garde"), ("duelist", "Duellistes"), ("strategist", "Stratèges")];
const RANKS: [(&str, &str); 8] = [("all", "Tous les rangs"), ("Bronze", "Bronze"), ("Silver", "Argent"), ("Gold", "Or"), ("Platinum", "Platine"), ("Diamond", "Diamant"), ("Grandmaster", "Grand maître"), ("Celestial and Above", "Céleste et plus")];

fn rivals_set<'a>(v: &'a Value, rank: &str) -> &'a Value {
    list(&v["sets"]).find(|s| s["platform"] == "pc" && s["mode"] == "competitive" && s["rank"] == rank).map(|s| &s["rows"]).unwrap_or(&Value::Null)
}

fn rival_lines(v: &Value, rows: &Value) -> Vec<Line> {
    let mut rows: Vec<&Value> = list(rows).collect();
    rows.sort_by(|x, y| num(&y["win"]).total_cmp(&num(&x["win"])));
    let n = rows.len();
    rows.iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let h = &v["heroes"][text(&r["id"])];
            let name = h["name"].as_str()?;
            let role = text(&r["role"]);
            let (win, pick, ban) = (num(&r["win"]) / 100.0, num(&r["pick"]) / 100.0, num(&r["ban"]) / 100.0);
            let (l, t) = letter(i, n);
            Some(Line { name: name.into(), group: role.into(), route: String::new(), nums: vec![win, pick, ban], cells: vec![iconed(name, text(&h["image"])), toned(ROLES.iter().find(|x| x.0 == role).map(|x| x.1.trim_end_matches('s')).unwrap_or_default(), 4), tier(l, t), toned(pct1(win), good(win >= 0.5)), txt(pct1(pick)), txt(pct1(ban))] })
        })
        .collect()
}

const TFT_ITEMS: [(&str, &str, u32); 6] = [("core", "Objets", 0xe0a63c), ("component", "Composants", 0x8f97a8), ("radiant", "Radieux", 0xf0d060), ("artifact", "Artefacts", 0xe05a3c), ("emblem", "Emblèmes", 0x5fa8e0), ("support", "Soutien", 0x55b36a)];
const TFT_AUGMENTS: [(&str, &str, u32); 4] = [("", "Tous", 0x8f97a8), ("silver", "Argent", 0x9fb0c0), ("gold", "Or", 0xe0a63c), ("prism", "Prismatique", 0xb48cff)];

fn tft_cards(v: &Value, kinds: &[(&str, &str, u32)], cat: &str, q: &str) -> Vec<JeuxCard> {
    let q = fold(q.trim());
    list(v)
        .filter(|x| cat.is_empty() || x["kind"] == cat)
        .filter_map(|x| {
            let kind = kinds.iter().find(|k| x["kind"] == k.0)?;
            let (name, desc) = (text(&x["name"]), plus::effect(text(&x["desc"])));
            let parts = list(&x["parts"]).map(text).collect::<Vec<_>>().join(" + ");
            fold(&format!("{name} {parts} {desc}")).contains(&q).then(|| JeuxCard { image: ss(text(&x["image"])), title: ss(name), sub: ss(desc), value: ss(if parts.is_empty() { kind.1.trim_end_matches('s') } else { &parts }), color: tint(kind.2), ..Default::default() })
        })
        .collect()
}

fn duels(names: &Value, all: &Value, id: i64) -> Vec<JeuxGroup> {
    let names = heroes(names);
    let mut l: Vec<(f64, i64)> = list(all).filter(|d| d["hero_id"].as_i64() == Some(id) && num(&d["matches_played"]) > 200.0).filter_map(|d| Some((num(&d["wins"]) / num(&d["matches_played"]), d["enemy_hero_id"].as_i64()?))).filter(|d| d.1 != id && names.contains_key(&d.1)).collect();
    l.sort_by(|x, y| y.0.total_cmp(&x.0));
    if l.len() < 10 {
        return vec![];
    }
    let card = |d: &(f64, i64)| JeuxCard { image: ss(&names[&d.1].1), title: ss(&names[&d.1].0), value: ss(pct1(d.0)), sub: ss("Winrate"), route: ss(format!("go:d-heros-fiche/{}", d.1)), ..Default::default() };
    vec![JeuxGroup { title: ss("Gagne le plus contre"), route: ss(""), cards: ms(l.iter().take(5).map(card).collect()) }, JeuxGroup { title: ss("Perd le plus contre"), route: ss(""), cards: ms(l.iter().rev().take(5).map(card).collect()) }]
}

const CLASSES: [(&str, &str, u32); 5] = [("Assault", "Assaut", 0xe05a3c), ("Skirmisher", "Escarmouche", 0xe0a63c), ("Recon", "Reconnaissance", 0x8e6be6), ("Support", "Soutien", 0x3fb7c9), ("Controller", "Contrôle", 0x55b36a)];

fn legend(l: &Value) -> JeuxCard {
    let c = CLASSES.iter().find(|c| l["class"] == c.0).unwrap_or(&CLASSES[0]);
    JeuxCard { title: ss(text(&l["name"])), sub: ss(text(&l["line"])), value: ss(c.1), color: tint(c.2), ..Default::default() }
}

const GUNS: [(&str, &str); 7] = [("Assault rifle", "Assaut"), ("Sub machine gun", "Mitraillettes"), ("Light machine gun", "Lourdes"), ("Marksman weapon", "Précision"), ("Sniper", "Sniper"), ("Shotgun", "Pompe"), ("Pistol", "Poing")];

fn gun_lines(v: &Value) -> Vec<Line> {
    let first = |s: &str| s.split(|c: char| !c.is_ascii_digit() && c != '.').find_map(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
    list(v)
        .map(|g| {
            let t = |k: &str| {
                let x = text(&g[k]);
                if x.is_empty() || x == "?" { "–".to_string() } else { x.replace('.', ",").replace('~', " à ") }
            };
            let kind = text(&g["type"]);
            let ammo = text(&g["ammo"]);
            let ammo = [("Light", "Légères"), ("Heavy", "Lourdes"), ("Energy", "Énergie"), ("Shotgun", "Cartouches"), ("Sniper", "Sniper"), ("Arrow", "Flèches")].iter().find(|x| ammo.contains(x.0)).map(|x| x.1).unwrap_or("–");
            let total = |k: &str| { let x = text(&g[k]); x.split('×').map(first).filter(|n| *n > 0.0).product::<f64>() * f64::from(u8::from(first(x) > 0.0)) };
            Line { name: text(&g["name"]).into(), group: kind.into(), route: String::new(), nums: vec![total("body"), total("head"), first(text(&g["rate"]))], cells: vec![txt(text(&g["name"])), toned(GUNS.iter().find(|x| x.0 == kind).map(|x| x.1).unwrap_or("Autre"), 4), txt(t("body")), txt(t("head")), txt(t("rate")), txt(t("mag")), toned(ammo, 4)] }
        })
        .collect()
}

const CRATES: [(&str, &str); 6] = [("Case", "Caisses"), ("Souvenir", "Souvenirs"), ("Sticker Capsule", "Stickers"), ("Autograph Capsule", "Autographes"), ("Graffiti", "Graffitis"), ("Music Kit Box", "Musiques")];

fn crates(v: &Value, cat: &str, q: &str) -> Vec<JeuxCard> {
    let q = fold(q.trim());
    let mut l: Vec<&Value> = list(v).filter(|c| c["type"] == cat && fold(text(&c["name"])).contains(&q)).collect();
    l.sort_by(|x, y| text(&y["first_sale_date"]).cmp(text(&x["first_sale_date"])));
    l.iter()
        .map(|c| {
            let n = list(&c["contains"]).count();
            JeuxCard { image: ss(text(&c["image"])), title: ss(text(&c["name"])), sub: ss(if n > 0 { format!("{n} objets") } else { String::new() }), value: ss(text(&c["first_sale_date"]).split(['/', '-']).next().unwrap_or_default()), color: tint(0xe0a63c), ..Default::default() }
        })
        .collect()
}

fn cosmetic(x: &Value) -> JeuxCard {
    let i = &x["images"];
    let c = match text(&x["rarity"]["value"]) {
        "uncommon" => 0x5fa83a,
        "rare" => 0x3f8fe0,
        "epic" => 0x9b4fd8,
        "legendary" => 0xe08a3c,
        "common" => 0x8f97a8,
        _ => 0xe05a8c,
    };
    JeuxCard { image: ss(i["icon"].as_str().or(i["featured"].as_str()).or(i["smallIcon"].as_str()).unwrap_or_default()), title: ss(text(&x["name"])), sub: ss(text(&x["type"]["displayValue"])), value: ss(text(&x["rarity"]["displayValue"])), color: tint(c), ..Default::default() }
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
                row(c, l.route)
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
        "c-direct" => {
            if st.err.is_empty() {
                crate::cs2::show(&mut out);
            }
        }
        "d-direct" => {
            let (games, names, stats) = (get("direct"), get("heros"), get("stats"));
            let now = chrono::Utc::now().timestamp() as f64;
            out.text = ss("Les parties que l'on peut regarder en ce moment, d'après deadlock-api.com. Mise à jour chaque minute.");
            let mut tabs = vec![("", "Toutes")];
            tabs.extend([("Classé", "Classé"), ("Normal", "Normal"), ("Bagarre de rue", "Bagarre de rue")]);
            out.cats = ms(select(&tabs, &st.cat));
            if let Some((m, side)) = steam_id().and_then(|me| own_game(&games, me)) {
                let (faces, lines) = (heroes(&names), hero_lines(&names, &stats));
                let team = |mine: bool| ms(list(&m["players"]).filter(|p| (p["team"].as_i64() == Some(side)) == mine).filter_map(|p| p["hero_id"].as_i64()).filter_map(|id| {
                    let (name, icon) = faces.get(&id)?;
                    let route = format!("d-heros-fiche/{id}");
                    let wr = lines.iter().find(|l| l.route == route).map(|l| pct1(l.nums[0])).unwrap_or_default();
                    Some(JeuxCard { image: ss(icon), title: ss(name), value: ss(wr), sub: ss("Winrate"), route: ss(format!("go:{route}")), ..Default::default() })
                }).collect());
                let (us, them) = (num(&m[format!("net_worth_team_{side}")]), num(&m[format!("net_worth_team_{}", 1 - side)]));
                out.title = ss("Ta partie en direct");
                out.stats = ms(vec![crate::stat(fr(us as i64), "Âmes de ton équipe", good(us >= them)), crate::stat(fr(them as i64), "Âmes en face", 0), crate::stat(mmss((now - num(&m["start_time"])).max(0.0)), "Depuis", 0), crate::stat(mode(m), "Mode", 0)]);
                out.groups = ms(vec![JeuxGroup { title: ss("Ton équipe"), cards: team(true), ..Default::default() }, JeuxGroup { title: ss("En face"), cards: team(false), ..Default::default() }]);
            }
            table(&[("Mode", 130.0), ("-Équipe 1", 0.0), ("Âmes 1", 90.0), ("-Équipe 2", 0.0), ("Âmes 2", 90.0), ("Depuis", 90.0), ("Spectateurs", 120.0)], live_lines(&names, &games, now), &mut out);
        }
        "d-classement" => {
            out.text = ss("Les 200 meilleurs joueurs d'Europe et leurs héros favoris.");
            table(&[("Joueur", 0.0), ("-Héros favoris", 220.0)], top_lines(&get("heros"), &get("top")), &mut out);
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
            out.news = ms(motds(&get("actus")));
        }
        "r-heros" => {
            let v = get("rivals");
            let set = rivals_set(&v, &st.rank);
            let day = |k: &str| text(&v[k]).split('-').rev().take(2).collect::<Vec<_>>().join("/");
            out.text = ss(format!("Partie classée sur PC, du {} au {}. Chiffres officiels de marvelrivals.com : tier selon le winrate, dans chaque rôle la présence fait 100 %.", day("start"), day("end")));
            out.cats = ms(select(&ROLES, &st.cat));
            out.pick = ms(RANKS.iter().map(|(k, l)| opt(format!("jrank:{k}"), l, *k == st.rank)).collect());
            out.pick_label = ss(RANKS.iter().find(|x| x.0 == st.rank).map(|x| x.1).unwrap_or_default());
            table(&[("Héros", 0.0), ("-Rôle", 130.0), ("-Tier", 80.0), ("Winrate", 110.0), ("Présence", 110.0), ("Banni", 110.0)], rival_lines(&v, set), &mut out);
        }
        "t-objets" | "t-augments" => {
            let items = st.view == "t-objets";
            let kinds: &[(&str, &str, u32)] = if items { &TFT_ITEMS } else { &TFT_AUGMENTS };
            out.text = ss(if items { "Tous les objets du set, leur recette et leur effet." } else { "Tous les augments du set et leur effet." });
            out.flat = true;
            out.wide = true;
            let tabs: Vec<(&str, &str)> = kinds.iter().map(|k| (k.0, k.1)).collect();
            out.cats = ms(select(&tabs, &st.cat));
            out.cards = ms(tft_cards(&get("tft"), kinds, &st.cat, &st.q));
        }
        "d-heros-fiche" => {
            let h = get("heros1");
            let all = hero_lines(&get("heros"), &get("stats"));
            let route = format!("d-heros-fiche/{}", st.id);
            out.title = ss(text(&h["name"]));
            out.text = ss(text(&h["description"]["role"]));
            out.banner = ss(h["images"]["background_image_webp"].as_str().unwrap_or(text(&h["images"]["background_image"])));
            out.portrait = ss(h["images"]["icon_hero_card_webp"].as_str().unwrap_or(text(&h["images"]["icon_hero_card"])));
            out.tags = ms(list(&h["tags"]).map(|t| ss(text(t))).collect());
            if let Some((i, l)) = all.iter().enumerate().find(|x| x.1.route == route) {
                out.stats = ms(vec![crate::stat(letter(i, all.len()).0, "Tier", 0), crate::stat(pct1(l.nums[0]), "Winrate", good(l.nums[0] >= 0.5)), crate::stat(pct1(l.nums[1]), "Présence", 0), crate::stat(d2(l.nums[2]), "KDA", 0), crate::stat(fr(l.nums[3] as i64), "Âmes par partie", 0)]);
            }
            out.groups = ms(duels(&get("heros"), &get("duels"), st.id));
            let mut tabs = vec![("", "Tous les objets")];
            tabs.extend(SLOTS);
            out.cats = ms(select(&tabs, &st.cat));
            table(&[("Objet", 0.0), ("-Type", 100.0), ("Winrate", 100.0), ("Prix", 90.0), ("Acheté vers", 120.0), ("Parties", 120.0)], item_lines(&get("objets"), &get("achats")), &mut out);
        }
        "a-legendes" => {
            out.text = ss("Les légendes et leur classe, d'après le wiki Apex Legends (Fandom, CC BY-SA). Les surnoms sont en anglais.");
            let mut tabs = vec![("", "Toutes")];
            tabs.extend(CLASSES.map(|c| (c.0, c.1)));
            out.cats = ms(select(&tabs, &st.cat));
            out.flat = true;
            let q = fold(st.q.trim());
            out.cards = ms(list(&get("legendes")).filter(|l| (st.cat.is_empty() || l["class"] == st.cat.as_str()) && fold(text(&l["name"])).contains(&q)).map(legend).collect());
        }
        "a-armes" => {
            out.text = ss("Dégâts par balle, sans bonus. D'après le wiki Apex Legends (Fandom, CC BY-SA) : un équilibrage récent peut manquer.");
            let mut tabs = vec![("", "Toutes")];
            tabs.extend(GUNS);
            out.cats = ms(select(&tabs, &st.cat));
            table(&[("Arme", 0.0), ("-Type", 150.0), ("Corps", 90.0), ("Tête", 90.0), ("Tirs par minute", 140.0), ("-Chargeur", 110.0), ("-Munitions", 120.0)], gun_lines(&get("armes")), &mut out);
        }
        "c-caisses" => {
            out.text = ss("Toutes les caisses et capsules, de la plus récente à la plus ancienne. Les noms sont en anglais.");
            out.cats = ms(select(&CRATES, &st.cat));
            out.cards = ms(crates(&get("caisses"), &st.cat, &st.q));
        }
        "f-nouveautes" => {
            out.text = ss("Les objets ajoutés par la dernière mise à jour du jeu. Ils n'arrivent pas tous en boutique.");
            let v = get("neuf");
            let all: Vec<&Value> = list(&v["data"]["items"]["br"]).collect();
            let kinds: std::collections::BTreeSet<&str> = all.iter().map(|x| text(&x["type"]["displayValue"])).filter(|x| !x.is_empty()).collect();
            let mut cats = vec![opt("jcat:", "Tous les types", st.cat.is_empty())];
            cats.extend(kinds.iter().map(|k| opt(format!("jcat:{k}"), k, *k == st.cat)));
            out.pick_label = ss(if st.cat.is_empty() { "Tous les types" } else { &st.cat });
            out.pick = ms(cats);
            let q = fold(st.q.trim());
            out.cards = ms(all.iter().filter(|x| (st.cat.is_empty() || x["type"]["displayValue"] == st.cat.as_str()) && fold(text(&x["name"])).contains(&q)).map(|x| cosmetic(x)).collect());
        }
        v if v.ends_with("-accueil") => {
            out.search = false;
            out.home = true;
            let game = game_of(v).unwrap_or_default();
            let feed = get("actus");
            if let Some(app) = plus::steam_app(game) {
                out.banner = ss(plus::banner(app));
                let n = num(&get("enligne")["response"]["player_count"]);
                if n > 0.0 {
                    out.text = ss(format!("{} joueurs en ce moment sur Steam", fr(n as i64)));
                }
                out.news = ms(plus::news(&feed, app).into_iter().map(|n| JeuxCard { image: ss(n.image), title: ss(n.title), sub: ss(n.text), value: ss(ago(n.at)), route: ss(format!("open:{}", n.link)), ..Default::default() }).collect());
                out.news_title = ss("Actualités et patchs");
            } else {
                let motds = motds(&feed);
                out.banner = motds.first().map(|m| m.image.clone()).unwrap_or_default();
                out.text = ss("Boutique du jour, carte et nouveautés du jeu.");
                let mut cards: Vec<JeuxCard> = shop(&get("boutique")).into_iter().map(|x| JeuxCard { route: ss("go:f-boutique"), ..x.1 }).collect();
                cards.truncate(6);
                out.groups = ms(vec![JeuxGroup { title: ss("En boutique aujourd'hui"), route: ss("go:f-boutique"), cards: ms(cards) }]);
                out.news = ms(motds);
                out.news_title = ss("Actualités");
            }
            let top = |lines: Vec<Line>, images: &dyn Fn(&Line) -> (slint::SharedString, slint::SharedString), route: &str| -> Vec<JeuxCard> {
                lines.into_iter().take(6).map(|l| { let (image, title) = images(&l); JeuxCard { image, title, value: ss(pct1(l.nums[0])), sub: ss("Winrate"), route: ss(if l.route.is_empty() { format!("go:{route}") } else { format!("go:{}", l.route) }), ..Default::default() } }).collect()
            };
            let face = |l: &Line| (l.cells[0].icon.clone(), l.cells[0].text.clone());
            if game == "deadlock" {
                out.groups = ms(vec![JeuxGroup { title: ss("Les héros qui gagnent le plus"), route: ss("go:d-heros"), cards: ms(top(hero_lines(&get("heros"), &get("stats")), &face, "d-heros")) }]);
            } else if game == "rivals" {
                let v = get("rivals");
                out.groups = ms(vec![JeuxGroup { title: ss("Les héros qui gagnent le plus en classé"), route: ss("go:r-heros"), cards: ms(top(rival_lines(&v, rivals_set(&v, "all")), &face, "r-heros")) }]);
            }
            if out.news.row_count() > 0 {
                out.error = ss("");
            }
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
    if key == "cs2-link" {
        crate::cs2::link(a);
        return true;
    }
    if let Some(k) = key.strip_prefix("jsort:") {
        let k = k.parse().unwrap_or(1);
        a.jeux.asc = if a.jeux.sort == k { !a.jeux.asc } else { k == 0 };
        a.jeux.sort = k;
    } else if let Some(k) = key.strip_prefix("jcat:") {
        a.jeux.cat = k.into();
    } else if let Some(k) = key.strip_prefix("jrank:") {
        a.jeux.rank = k.into();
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
    fn tft_search() {
        let v = json!([{"name": "Buff bleu", "kind": "core", "desc": "mana", "parts": ["Larme", "Larme"]}, {"name": "X", "kind": "synergy", "desc": ""}, {"name": "Larme", "kind": "component", "desc": ""}]);
        let l = tft_cards(&v, &TFT_ITEMS, "core", "larme");
        assert_eq!((l.len(), l[0].value.as_str()), (1, "Larme + Larme"));
        assert_eq!(tft_cards(&v, &TFT_ITEMS, "component", "")[0].value, "Composant");
    }

    #[test]
    fn steam_account() {
        let vdf = "\"users\"\n{\n\"76561197960265729\"\n{\n\"MostRecent\" \"0\"\n}\n\"76561197960265738\"\n{\n\"MostRecent\" \"1\"\n}\n}";
        assert_eq!(last_user(vdf), Some(10));
        assert_eq!(last_user(""), None);
        assert_eq!((game_of("d-heros"), game_of("champion"), game_of("x")), (Some("deadlock"), None, None));
    }

    #[test]
    fn live_games() {
        let g = json!([{"start_time": 100, "net_worth_team_0": 5, "net_worth_team_1": 9, "spectators": 3, "match_mode_parsed": "Ranked", "players": [{"account_id": 7, "team": 1, "hero_id": 1}, {"account_id": 8, "team": 0, "hero_id": 1}]}]);
        let l = live_lines(&json!([{"id": 1, "name": "Abrams", "images": {"icon_image_small": "i"}}]), &g, 160.0);
        assert_eq!((l[0].name.as_str(), l[0].nums.clone(), l[0].cells[1].icons.row_count()), ("Classé", vec![5.0, 9.0, 60.0, 3.0], 1));
        assert_eq!(own_game(&g, 7).map(|x| x.1), Some(1));
        assert!(own_game(&g, 9).is_none());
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
