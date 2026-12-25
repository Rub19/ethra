use crate::lang::Tr;
use crate::jeux_plus as plus;
use crate::net::{json_now, json_url};
use crate::page_profile::{col, iconed, row, sort_col, toned, txt};
use crate::text::{ago, d1, d2, fold, fr, mmss, pct1};
use crate::{good, ms, on_ui, opt, spawn, ss, App, Cell, Data, JeuxBar, JeuxCard, JeuxData, JeuxGroup, JeuxGun, JeuxSpell, Opt};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use std::collections::HashMap;
use std::sync::Arc;

const DL: &str = "https://api.deadlock-api.com/v1";
const LATE: [&str; 2] = ["actus", "enligne"];

#[derive(Default)]
pub struct JeuxState {
    view: String,
    q: String,
    sort: usize,
    asc: bool,
    cat: String,
    rank: String,
    id: i64,
    slug: String,
    err: String,
    data: HashMap<String, Arc<Value>>,
    wait: bool,
}

impl JeuxState {
    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn arm(&mut self) -> bool {
        std::mem::replace(&mut self.wait, true)
    }

    pub fn fail(&mut self, e: String) {
        self.err = e;
    }
}

pub struct Line {
    pub name: String,
    pub group: String,
    pub nums: Vec<f64>,
    pub route: String,
    pub cells: Vec<Cell>,
}

pub fn game_of(page: &str) -> Option<&'static str> {
    if ["v-fiches", "v-fiches-fiche"].contains(&page) {
        return Some("valo");
    }
    if ["t-accueil", "t-objets", "t-augments"].contains(&page) {
        return Some("tft");
    }
    match page.get(..2)? {
        "d-" => Some("deadlock"),
        "f-" => Some("fortnite"),
        "c-" => Some("cs2"),
        "a-" => Some("apex"),
        "r-" => Some("rivals"),
        "o-" => Some("dota"),
        "g-" => Some("rocket"),
        "e-" => Some("echecs"),
        "z-" => Some("tetrio"),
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
        "dota" => Some("o-accueil"),
        "rocket" => Some("g-accueil"),
        "echecs" => Some("e-stats"),
        "tetrio" => Some("z-stats"),
        "tft" => Some("t-accueil"),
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
        ("actus", format!("https://store.steampowered.com/events/ajaxgetpartnereventspageable/?clan_accountid=0&appid={app}&offset=0&count=12&l={}", crate::lang::full()), true),
        ("enligne", format!("https://api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={app}"), false),
    ]
}

fn sources(view: &str, id: i64, slug: &str) -> Vec<(&'static str, String, bool)> {
    let heroes = ("heros", format!("{DL}/assets/heroes?language={}&only_active=true", crate::lang::full()), true);
    match view {
        v if v.ends_with("-offerts") => vec![("offerts", format!("https://www.gamerpower.com/api/giveaways?platform=pc&type=game&sort-by=popularity&jour={}", chrono::Utc::now().format("%Y-%m-%d")), true)],
        "d-heros" => {
            let day = chrono::Utc::now().timestamp() / 86_400 * 86_400;
            let week = 7 * 86_400;
            vec![heroes, ("stats", format!("{DL}/analytics/hero-stats"), true), ("semaine", format!("{DL}/analytics/hero-stats?min_unix_timestamp={}", day - week), true), ("avant", format!("{DL}/analytics/hero-stats?min_unix_timestamp={}&max_unix_timestamp={}", day - 2 * week, day - week), true)]
        }
        "d-accueil" => [home_sources(view), sources("d-heros", 0, "")].concat(),
        "r-accueil" => [home_sources(view), sources("r-heros", 0, "")].concat(),
        "c-accueil" => [home_sources(view), sources("c-caisses", 0, "")].concat(),
        "a-accueil" => [home_sources(view), sources("a-legendes", 0, "")].concat(),
        "f-accueil" => [sources("f-actus", 0, ""), sources("f-boutique", 0, ""), sources("f-nouveautes", 0, "")].concat(),
        "o-accueil" => [home_sources(view), crate::dota::sources("o-heros", 0)].concat(),
        "o-heros" | "o-heros-fiche" => crate::dota::sources(view, id),
        "r-heros-fiche" => vec![("fiche", format!("plus:rival/{slug}"), true), ("rivals", "plus:rivals".into(), true)],
        "a-legendes-fiche" => vec![("fiche", format!("plus:legende/{slug}"), true)],
        "d-heros-fiche" => vec![
            heroes,
            ("heros1", format!("{DL}/assets/heroes/{id}?language={}", crate::lang::full()), true),
            ("stats", format!("{DL}/analytics/hero-stats"), true),
            ("objets", format!("{DL}/assets/items/by-type/upgrade?language={}", crate::lang::full()), true),
            ("achats", format!("{DL}/analytics/item-stats?hero_id={id}"), true),
            ("duels", format!("{DL}/analytics/hero-counter-stats"), true),
            ("sorts", format!("{DL}/assets/items/by-hero-id/{id}?language={}", crate::lang::full()), true),
        ],
        "t-accueil" => vec![("tft", "plus:tft-accueil".into(), true)],
        "g-accueil" => home_sources(view),
        "g-stats" | "g-direct" => vec![],
        "t-objets" => vec![("tft", "plus:tft-objets".into(), true)],
        "t-augments" => vec![("tft", "plus:tft-augments".into(), true)],
        "r-heros" => vec![("rivals", "plus:rivals".into(), true)],
        "a-legendes" => vec![("legendes", "plus:legendes".into(), true)],
        "a-armes" | "a-armes-fiche" => vec![("armes", "plus:armes".into(), true)],
        "c-caisses" => vec![("caisses", "https://raw.githubusercontent.com/ByMykel/CSGO-API/main/public/api/en/crates.json".into(), true)],
        "f-nouveautes" => vec![("neuf", format!("https://fortnite-api.com/v2/cosmetics/new?language={}", crate::lang::code()), true)],
        "d-objets" => vec![("objets", format!("{DL}/assets/items/by-type/upgrade?language={}", crate::lang::full()), true), ("achats", format!("{DL}/analytics/item-stats"), true)],
        "d-direct" => vec![heroes, ("stats", format!("{DL}/analytics/hero-stats"), true), ("direct", format!("{DL}/matches/active"), false)],
        "d-classement" => vec![heroes, ("top", format!("{DL}/leaderboard/Europe"), true)],
        "d-profil" => match steam_id() {
            Some(id) => vec![heroes, ("rangs", format!("{DL}/assets/ranks?language={}", crate::lang::full()), true), ("moi", format!("{DL}/players/steam?account_ids={id}"), true), ("parties", format!("{DL}/players/{id}/match-history"), false), ("rang", format!("{DL}/players/{id}/rank"), false)],
            None => vec![],
        },
        "f-boutique" => vec![("boutique", format!("https://fortnite-api.com/v2/shop?language={}&jour={}", crate::lang::code(), chrono::Utc::now().format("%Y-%m-%d")), true)],
        "f-carte" => vec![("carte", format!("https://fortnite-api.com/v1/map?language={}", crate::lang::code()), true)],
        "c-direct" => vec![("arsenal", "https://raw.githubusercontent.com/ByMykel/CSGO-API/main/public/api/en/base_weapons.json".into(), true)],
        "f-actus" => vec![("actus", format!("https://fortnite-api.com/v2/news/br?language={}", crate::lang::code()), true)],
        _ => vec![("skins", "https://raw.githubusercontent.com/ByMykel/CSGO-API/main/public/api/en/skins.json".into(), true)],
    }
}

pub fn open(a: &mut App, view: &str, id: Option<String>) {
    let slug = id.unwrap_or_default();
    let id = slug.parse().unwrap_or(0);
    a.jeux = JeuxState { view: view.into(), sort: if view == "d-direct" { 4 } else { 1 }, asc: view == "d-classement", cat: match view {
        "c-skins" => "Rifles".into(),
        "c-caisses" => "Case".into(),
        "t-objets" => "core".into(),
        _ => String::new(),
    }, rank: "all".into(), id, slug, ..Default::default() };
    a.ui.global::<Data>().set_jeux_q(ss(""));
    a.ui.global::<Data>().set_jeux(JeuxData { loading: true, tiles: view.ends_with("-accueil") || ["c-skins", "c-caisses", "f-boutique", "f-nouveautes", "a-legendes", "a-armes"].contains(&view), title: ss(title(view)), ..Default::default() });
    if crate::fiches::is(view) || view == "e-conseils" {
        return render(a);
    }
    if view == "c-direct" {
        crate::cs2::listen();
        render(a);
    }
    load(a, view.into(), id);
}

fn load(a: &mut App, view: String, id: i64) {
    let list = sources(&view, id, &a.jeux.slug);
    if list.is_empty() && view == "g-direct" {
        crate::rocket::listen();
        return render(a);
    }
    if list.is_empty() {
        a.jeux.err = tr!("Ouvre Steam une première fois sur ce PC pour que Kairo trouve ton compte.", "Open Steam once on this PC so Kairo can find your account.").into();
        return render(a);
    }
    let gen = a.gen;
    let home = view.ends_with("-accueil");
    a.jeux.wait = home;
    spawn(async move {
        let mut left: Vec<&str> = list.iter().map(|s| s.0).collect();
        let mut set = tokio::task::JoinSet::new();
        for (key, url, keep) in list {
            set.spawn(async move { (key, if let Some(p) = url.strip_prefix("plus:") { plus::load(p).await } else if keep { json_url(&url).await } else { json_now(url).await }) });
        }
        let soon = tokio::time::Instant::now() + std::time::Duration::from_millis(1200);
        let (mut got, mut err, mut early) = (vec![], String::new(), false);
        loop {
            let next = if home && !early {
                tokio::time::timeout_at(soon, set.join_next()).await
            } else {
                Ok(set.join_next().await)
            };
            match next {
                Err(_) => early = true,
                Ok(None) => break,
                Ok(Some(Err(_))) => continue,
                Ok(Some(Ok((k, r)))) => {
                    left.retain(|x| *x != k);
                    match r {
                        Ok(v) => got.push((k, Arc::new(v))),
                        Err(_) if ["rang", "moi", "enligne", "duels", "sorts", "arsenal", "pros", "magasin"].contains(&k) => {}
                        Err(e) => err = crate::text::friendly_error(&e),
                    }
                    early |= left.iter().all(|k| LATE.contains(k));
                }
            }
            if home && early && !left.is_empty() && !got.is_empty() {
                let part = std::mem::take(&mut got);
                on_ui(move |a| {
                    if a.gen == gen && a.jeux.id == id {
                        a.jeux.data.extend(part.into_iter().map(|(k, v)| (k.to_string(), v)));
                        render(a);
                    }
                });
            }
        }
        on_ui(move |a| {
            if a.gen != gen || a.jeux.id != id {
                return;
            }
            a.jeux.wait = false;
            a.jeux.err = err;
            a.jeux.data.extend(got.into_iter().map(|(k, v)| (k.to_string(), v)));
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
        v if v.ends_with("-offerts") => tr!("Jeux offerts", "Free games"),
        "e-conseils" => tr!("Conseils d'échecs", "Chess tips"),
        "d-heros" => tr!("Héros", "Hero"),
        "d-objets" | "t-objets" => tr!("Objets", "Items"),
        "t-augments" => "Augments",
        "d-classement" => tr!("Classement", "Leaderboard"),
        "d-profil" => tr!("Profil", "Profile"),
        "d-direct" | "c-direct" | "g-direct" => tr!("Partie en direct", "Live game"),
        "d-accueil" => "Deadlock",
        "f-accueil" => "Fortnite",
        "c-accueil" => "Counter-Strike 2",
        "a-accueil" => "Apex Legends",
        "r-accueil" => "Marvel Rivals",
        "o-accueil" => "Dota 2",
        "g-accueil" => "Rocket League",
        "t-accueil" => "Teamfight Tactics",
        "o-heros" | "o-heros-fiche" | "r-heros" | "r-heros-fiche" | "d-heros-fiche" => tr!("Héros", "Hero"),
        "a-legendes-fiche" => tr!("Légende", "Legend"),
        "a-armes-fiche" => tr!("Arme", "Weapon"),
        "a-legendes" => tr!("Légendes", "Legends"),
        "a-armes" => tr!("Armes", "Weapons"),
        "c-caisses" => tr!("Caisses", "Cases"),
        "f-nouveautes" => tr!("Nouveautés", "What's new"),
        "f-boutique" => tr!("Boutique du jour", "Today's shop"),
        "f-carte" => tr!("Carte", "Map"),
        "f-actus" => tr!("Actualités", "News"),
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

pub fn tier(name: &str, tone: i32) -> Cell {
    Cell { kind: 1, ..toned(name, tone) }
}

const KINDS: [(&str, Tr, u32); 5] = [("mystic", Tr("Mystique", "Mystic"), 0x8e6be6), ("marksman", Tr("Tireur", "Marksman"), 0xe0a63c), ("brawler", Tr("Bagarreur", "Brawler"), 0xe05a3c), ("healer", Tr("Soigneur", "Healer"), 0x55b36a), ("assassin", Tr("Assassin", "Assassin"), 0x3fb7c9)];

fn hero_kind(key: &str) -> (&'static str, u32) {
    KINDS.iter().find(|k| k.0 == key).map(|k| (k.1.get(), k.2)).unwrap_or((tr!("Autre", "Other"), 0x8f97a8))
}

fn offers(v: &Value, now: &str) -> Vec<JeuxCard> {
    list(v)
        .filter(|g| g["status"] == "Active" && g["type"] == "Game")
        .filter(|g| !text(&g["end_date"]).starts_with("20") || text(&g["end_date"]) > now)
        .take(24)
        .map(|g| {
            let name = text(&g["title"]).trim_end_matches(" Giveaway");
            let (name, shop) = name.rsplit_once(" (").map(|(n, s)| (n, s.trim_end_matches(')'))).unwrap_or((name, "PC"));
            let end = chrono::NaiveDateTime::parse_from_str(text(&g["end_date"]), "%Y-%m-%d %H:%M:%S").ok().map(|d| tf!("Jusqu'au {}", "Until {}", crate::text::date_long(d.and_utc().timestamp_millis())));
            let worth = Some(text(&g["worth"])).filter(|w| w.starts_with('$')).map(|w| tf!(", au lieu de {w}", ", instead of {w}")).unwrap_or_default();
            JeuxCard { image: ss(text(&g["image"])), title: ss(name), sub: ss(format!("{shop}{worth}")), value: ss(end.unwrap_or_else(|| tr!("Date de fin inconnue", "Unknown end date").into())), route: ss(format!("open:{}", text(&g["gamerpower_url"]))), ..Default::default() }
        })
        .collect()
}

fn moving(mut lines: Vec<Line>, now: &Value, before: &Value) -> Vec<Line> {
    let rates = |v: &Value| -> HashMap<String, f64> { list(v).filter(|s| num(&s["matches"]) >= 500.0).map(|s| (format!("d-heros-fiche/{}", s["hero_id"]), num(&s["wins"]) / num(&s["matches"]))).collect() };
    let (now, before) = (rates(now), rates(before));
    for l in &mut lines {
        let gap = now.get(&l.route).zip(before.get(&l.route)).map(|(n, b)| (n - b) * 100.0);
        l.nums.push(gap.unwrap_or(0.0));
        l.cells.push(match gap {
            Some(g) if g.abs() >= 0.3 => toned(crate::lang::dec(format!("{g:+.1} pt")), good(g > 0.0)),
            Some(_) => txt(tr!("stable", "steady")),
            None => txt("–"),
        });
    }
    lines
}

fn hero_lines(names: &Value, stats: &Value) -> Vec<Line> {
    let kinds: HashMap<i64, String> = list(names).filter_map(|h| Some((h["id"].as_i64()?, text(&h["hero_type"]).to_string()))).collect();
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
            let kind = kinds.get(&s["hero_id"].as_i64().unwrap_or(0)).cloned().unwrap_or_default();
            Line { name: name.clone(), group: kind.clone(), route: format!("d-heros-fiche/{}", s["hero_id"]), nums: vec![wr(s), pick, kda, souls, m], cells: vec![iconed(name, icon), tier(l, t), toned(hero_kind(&kind).0, 4), toned(pct1(wr(s)), good(wr(s) >= 0.5)), txt(pct1(pick)), txt(d2(kda)), txt(fr(souls as i64)), txt(fr(m as i64))] }
        })
        .collect()
}

const SLOTS: [(&str, Tr); 3] = [("weapon", Tr("Arme", "Weapon")), ("vitality", Tr("Vitalité", "Vitality")), ("spirit", Tr("Esprit", "Spirit"))];

fn item_lines(items: &Value, stats: &Value) -> Vec<Line> {
    let known: HashMap<i64, &Value> = list(items).filter(|i| i["shopable"] == true && i["disabled"] != true).filter_map(|i| Some((i["id"].as_i64()?, i))).collect();
    list(stats)
        .filter_map(|s| {
            let i = known.get(&s["item_id"].as_i64()?)?;
            let m = num(&s["matches"]);
            let wr = num(&s["wins"]) / m.max(1.0);
            let slot = text(&i["item_slot_type"]);
            let label = SLOTS.iter().find(|x| x.0 == slot).map(|x| x.1.get()).unwrap_or(tr!("Autre", "Other"));
            let name = text(&i["name"]);
            let icon = i["shop_image"].as_str().or(i["image"].as_str()).unwrap_or_default();
            let (cost, at) = (num(&i["cost"]), num(&s["avg_buy_time_s"]));
            (m > 500.0).then(|| Line { name: name.into(), group: slot.into(), route: String::new(), nums: vec![wr, cost, at, m], cells: vec![iconed(name, icon), toned(label, 4), toned(pct1(wr), good(wr >= 0.5)), txt(fr(cost as i64)), txt(mmss(at)), txt(fr(m as i64))] })
        })
        .collect()
}

fn podium(names: &Value, top: &Value) -> Vec<JeuxCard> {
    list(&top["entries"])
        .take(3)
        .enumerate()
        .map(|(i, e)| {
            let hero = list(names).find(|h| h["id"] == e["top_hero_ids"][0]).unwrap_or(&Value::Null);
            JeuxCard {
                image: ss(hero["images"]["icon_hero_card_webp"].as_str().unwrap_or(text(&hero["images"]["icon_hero_card"]))),
                title: ss(text(&e["account_name"])),
                sub: ss(text(&hero["name"])),
                value: ss(format!("n° {}", i + 1)),
                color: tint([0xe0b23c, 0xb4bccb, 0xc07a45][i]),
                route: ss(hero["id"].as_i64().map(|h| format!("go:d-heros-fiche/{h}")).unwrap_or_default()),
                ..Default::default()
            }
        })
        .collect()
}

fn top_lines(names: &Value, top: &Value) -> Vec<Line> {
    let names = heroes(names);
    list(&top["entries"])
        .take(200)
        .map(|e| {
            let icons: Vec<_> = list(&e["top_hero_ids"]).filter_map(|h| names.get(&h.as_i64()?)).map(|h| ss(&h.1)).collect();
            let first = e["top_hero_ids"][0].as_i64().and_then(|h| names.get(&h));
            let name = text(&e["account_name"]);
            Line { name: name.into(), group: String::new(), route: String::new(), nums: vec![num(&e["rank"])], cells: vec![txt(name), first.map(|h| iconed(&h.0, &h.1)).unwrap_or_else(|| txt("-")), Cell { kind: 2, icons: ms(icons), ..txt("") }] }
        })
        .collect()
}

fn mode(m: &Value) -> &'static str {
    match (m["game_mode_parsed"] == "KECitadelGameModeStreetBrawl", m["match_mode_parsed"] == "Ranked") {
        (true, _) => tr!("Bagarre de rue", "Street Brawl"),
        (_, true) => tr!("Classé", "Ranked"),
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
            let none = (String::from(tr!("Héros", "Hero")), String::new());
            let (name, icon) = names.get(&m["hero_id"].as_i64().unwrap_or(0)).unwrap_or(&none);
            let w = won(m);
            let (k, d, s) = (num(&m["player_kills"]), num(&m["player_deaths"]), num(&m["player_assists"]));
            let (t, len, souls) = (num(&m["start_time"]), num(&m["match_duration_s"]), num(&m["net_worth"]));
            Line {
                name: name.clone(),
                group: String::new(),
                route: format!("d-heros-fiche/{}", m["hero_id"]),
                nums: vec![t, f64::from(w), (k + s) / d.max(1.0), souls, len],
                cells: vec![iconed(name, icon), toned(ago(t as i64 * 1000), 4), toned(if w { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }, good(w)), txt(format!("{k} / {d} / {s}")), txt(fr(souls as i64)), txt(mmss(len))],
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

const WISHES: &str = "rw-envies";

fn wishes() -> Vec<String> {
    crate::store::load(WISHES).unwrap_or_default()
}

fn wished(mut c: JeuxCard, all: &[String]) -> JeuxCard {
    c.route = ss(format!("fn-envie:{}", c.title));
    if all.iter().any(|w| c.title == w.as_str()) {
        c.sub = ss(tf!("Surveillé, {}", "Watched, {}", c.sub.to_lowercase()));
    }
    c
}

pub fn wish_action(a: &mut App, key: &str) -> bool {
    let Some(name) = key.strip_prefix("fn-envie:") else { return false };
    let mut all = wishes();
    if let Some(i) = all.iter().position(|w| w == name) {
        all.remove(i);
        a.toast(tf!("{name} n'est plus surveillé", "{name} is no longer watched"));
    } else {
        all.push(name.into());
        a.toast(tf!("{name} est surveillé : Kairo te prévient quand il est en boutique", "{name} is watched: Kairo tells you when it's in the shop"));
    }
    crate::store::save(WISHES, &all);
    render(a);
    true
}

pub fn watch_wishes() {
    if ["KAIRO_E2E", "KAIRO_SCRIPT", "KAIRO_FAKE"].iter().any(|k| std::env::var(k).is_ok()) {
        return;
    }
    spawn(async {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(20)).await;
            let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
            if !wishes().is_empty() && crate::store::get("rw-envies-vu").as_deref() != Some(&day) {
                if let Ok(v) = json_now(sources("f-boutique", 0, "").remove(0).1).await {
                    let all = wishes();
                    let found: Vec<String> = shop(&v).into_iter().map(|x| x.1.title.to_string()).filter(|t| all.contains(t)).collect();
                    crate::store::set("rw-envies-vu", day);
                    if !found.is_empty() {
                        on_ui(move |a| a.toast(tf!("En boutique Fortnite aujourd'hui : {}", "In the Fortnite shop today: {}", found.join(", "))));
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(1800)).await;
        }
    });
}

fn shop(v: &Value) -> Vec<(String, JeuxCard)> {
    let mut out: Vec<(i64, String, JeuxCard)> = list(&v["data"]["entries"])
        .filter_map(|e| {
            let first = ["brItems", "tracks", "instruments", "cars", "legoKits", "beans"].iter().find_map(|k| e[*k].get(0));
            let name = e["bundle"]["name"].as_str().or_else(|| first.and_then(|i| i["name"].as_str().or(i["title"].as_str())))?;
            let image = e["bundle"]["image"].as_str().or_else(|| e["newDisplayAsset"]["renderImages"][0]["image"].as_str()).or_else(|| first.and_then(|i| i["images"]["featured"].as_str().or(i["images"]["large"].as_str()).or(i["images"]["icon"].as_str()).or(i["albumArt"].as_str())))?;
            let kind = if e["bundle"].is_object() { tr!("Lot", "Bundle") } else { first.and_then(|i| i["type"]["displayValue"].as_str()).unwrap_or(tr!("Musique", "Music")) };
            let section = text(&e["layout"]["name"]).trim();
            let (price, full) = (e["finalPrice"].as_i64()?, e["regularPrice"].as_i64().unwrap_or(0));
            let color = u32::from_str_radix(e["colors"]["color1"].as_str().and_then(|c| c.get(..6)).unwrap_or("2a2433"), 16).unwrap_or(0x2a2433);
            Some((-e["layout"]["rank"].as_i64().unwrap_or(0), section.to_string(), JeuxCard { image: ss(image), title: ss(name), sub: ss(kind), value: ss(fr(price)), old: ss(if full > price { fr(full) } else { String::new() }), color: slint::Color::from_argb_encoded(0xff00_0000 | color), ..Default::default() }))
        })
        .collect();
    out.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)));
    out.into_iter().map(|x| (x.1, x.2)).collect()
}

const CS_KINDS: [(&str, Tr); 7] = [("Rifles", Tr("Fusils", "Rifles")), ("Pistols", Tr("Pistolets", "Pistols")), ("SMGs", Tr("Mitraillettes", "SMGs")), ("Heavy", Tr("Lourdes", "Heavy")), ("Knives", Tr("Couteaux", "Knives")), ("Gloves", Tr("Gants", "Gloves")), ("", Tr("Tout", "All"))];

fn skins(v: &Value, cat: &str, q: &str) -> Vec<JeuxCard> {
    let q = fold(q.trim());
    list(v)
        .filter(|s| (cat.is_empty() || s["category"]["name"] == cat) && fold(text(&s["name"])).contains(&q))
        .map(|s| {
            let name = text(&s["name"]);
            let (weapon, skin) = name.split_once(" | ").unwrap_or((name, tr!("D'origine", "Vanilla")));
            let color = u32::from_str_radix(text(&s["rarity"]["color"]).trim_start_matches('#'), 16).unwrap_or(0x8f97a8);
            JeuxCard { image: ss(text(&s["image"])), title: ss(skin), sub: ss(weapon), value: ss(match (s["min_float"].as_f64(), s["max_float"].as_f64()) {
                (Some(a), Some(b)) => tf!("Usure {} à {}", "Wear {} to {}", d2(a), d2(b)),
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

const ROLES: [(&str, Tr); 4] = [("", Tr("Tous", "All")), ("vanguard", Tr("Avant-garde", "Vanguard")), ("duelist", Tr("Duellistes", "Duelists")), ("strategist", Tr("Stratèges", "Strategists"))];
const RANKS: [(&str, Tr); 8] = [("all", Tr("Tous les rangs", "All ranks")), ("Bronze", Tr("Bronze", "Bronze")), ("Silver", Tr("Argent", "Silver")), ("Gold", Tr("Or", "Gold")), ("Platinum", Tr("Platine", "Platinum")), ("Diamond", Tr("Diamant", "Diamond")), ("Grandmaster", Tr("Grand maître", "Grandmaster")), ("Celestial and Above", Tr("Céleste et plus", "Celestial and above"))];

fn rivals_set<'a>(v: &'a Value, rank: &str) -> &'a Value {
    list(&v["sets"]).find(|s| s["platform"] == "pc" && s["mode"] == "competitive" && s["rank"] == rank).map(|s| &s["rows"]).unwrap_or(&Value::Null)
}

fn role(key: &str) -> (&'static str, u32) {
    match key {
        "vanguard" => (tr!("Avant-garde", "Vanguard"), 0x5fa8e0),
        "duelist" => (tr!("Duelliste", "Duelist"), 0xe05a3c),
        "strategist" => (tr!("Stratège", "Strategist"), 0x55b36a),
        _ => (tr!("Héros", "Hero"), 0x8f97a8),
    }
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
            let kind = text(&r["role"]);
            let (win, pick, ban) = (num(&r["win"]) / 100.0, num(&r["pick"]) / 100.0, num(&r["ban"]) / 100.0);
            let (l, t) = letter(i, n);
            Some(Line { name: name.into(), group: kind.into(), route: format!("r-heros-fiche/{}", text(&r["id"])), nums: vec![win, pick, ban], cells: vec![iconed(name, text(&h["image"])), toned(role(kind).0, 4), tier(l, t), toned(pct1(win), good(win >= 0.5)), txt(pct1(pick)), txt(pct1(ban))] })
        })
        .collect()
}

const TFT_ITEMS: [(&str, Tr, u32); 6] = [("core", Tr("Objets", "Items"), 0xe0a63c), ("component", Tr("Composants", "Components"), 0x8f97a8), ("radiant", Tr("Radieux", "Radiant"), 0xf0d060), ("artifact", Tr("Artefacts", "Artifacts"), 0xe05a3c), ("emblem", Tr("Emblèmes", "Emblems"), 0x5fa8e0), ("support", Tr("Soutien", "Support"), 0x55b36a)];
const TFT_AUGMENTS: [(&str, Tr, u32); 4] = [("", Tr("Tous", "All"), 0x8f97a8), ("silver", Tr("Argent", "Silver"), 0x9fb0c0), ("gold", Tr("Or", "Gold"), 0xe0a63c), ("prism", Tr("Prismatique", "Prismatic"), 0xb48cff)];

fn tft_cards(v: &Value, kinds: &[(&str, Tr, u32)], cat: &str, q: &str) -> Vec<JeuxCard> {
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
    let card = |d: &(f64, i64)| JeuxCard { image: ss(&names[&d.1].1), title: ss(&names[&d.1].0), value: ss(pct1(d.0)), sub: ss(tr!("Winrate", "Win rate")), route: ss(format!("go:d-heros-fiche/{}", d.1)), ..Default::default() };
    vec![JeuxGroup { title: ss(tr!("Gagne le plus contre", "Wins most against")), cards: ms(l.iter().take(5).map(card).collect()), ..Default::default() }, JeuxGroup { title: ss(tr!("Perd le plus contre", "Loses most against")), cards: ms(l.iter().rev().take(5).map(card).collect()), ..Default::default() }]
}

const CLASSES: [(&str, Tr, u32); 5] = [("assault", Tr("Assaut", "Assault"), 0xe05a3c), ("skirmisher", Tr("Escarmouche", "Skirmisher"), 0xe0a63c), ("recon", Tr("Reconnaissance", "Recon"), 0x8e6be6), ("support", Tr("Soutien", "Support"), 0x3fb7c9), ("controller", Tr("Contrôle", "Controller"), 0x55b36a)];

fn class(key: &str) -> (&'static str, u32) {
    CLASSES.iter().find(|c| c.0 == key).map(|c| (c.1.get(), c.2)).unwrap_or((tr!("Légende", "Legend"), 0x8f97a8))
}

fn legend(l: &Value) -> JeuxCard {
    let c = class(text(&l["class"]));
    JeuxCard { image: ss(text(&l["image"])), title: ss(text(&l["name"])), sub: ss(c.0), color: tint(c.1), route: ss(format!("go:a-legendes-fiche/{}", text(&l["slug"]))), ..Default::default() }
}

fn spells(v: &Value, color: u32) -> Vec<JeuxSpell> {
    list(v)
        .map(|s| JeuxSpell {
            icon: ss(text(&s["icon"])),
            mono: text(&s["icon"]).contains("marvelrivals.com"),
            kind: ss(text(&s["kind"])),
            name: ss(text(&s["name"])),
            text: ss(text(&s["text"])),
            color: tint(color),
            stats: ms(list(&s["stats"]).map(|x| crate::stat(text(&x[1]), text(&x[0]), 0)).collect()),
        })
        .collect()
}

const DL_STATS: [(&str, Tr); 4] = [("AbilityCooldown", Tr("Recharge", "Cooldown")), ("AbilityDuration", Tr("Durée", "Duration")), ("AbilityCastRange", Tr("Portée", "Range")), ("AbilityCharges", Tr("Charges", "Charges"))];

fn dl_spells(hero: &Value, items: &Value) -> Value {
    let name = text(&hero["name"]);
    let clean = |v: &Value| plus::strip_tags(text(v)).replace("{s:hero_name}", name).replace(".0 ", " ");
    (1..=4)
        .filter_map(|i| {
            let key = hero["items"][format!("signature{i}")].as_str()?;
            let a = list(items).find(|x| x["class_name"] == key)?;
            let d = &a["description"];
            let mut body: Vec<String> = ["desc"].iter().map(|k| clean(&d[*k])).filter(|x| !x.is_empty()).collect();
            if body.is_empty() {
                body = ["active", "passive"].iter().map(|k| clean(&d[*k])).filter(|x| !x.is_empty()).collect();
            }
            if body.is_empty() {
                body.push(clean(&d["quip"]));
            }
            body.extend((1..=3).map(|n| (n, clean(&d[format!("t{n}_desc")]))).filter(|x| !x.1.is_empty()).map(|(n, x)| tf!("Amélioration {n} : {x}", "Upgrade {n}: {x}")));
            let stats: Vec<Value> = DL_STATS
                .iter()
                .filter_map(|(k, label)| {
                    let p = &a["properties"][*k];
                    let n = p["value"].as_f64().or_else(|| text(&p["value"]).trim_end_matches(char::is_alphabetic).trim().parse().ok())?;
                    let least = if *k == "AbilityCharges" { 1.0 } else { 0.0 };
                    (n > least).then(|| json!([label.get(), format!("{}{}", d1(n).trim_end_matches(tr!(",0", ".0")), text(&p["postfix"]))]))
                })
                .collect();
            Some(json!({"icon": a["image"], "kind": if i == 4 { tr!("Ultime", "Ultimate").to_string() } else { tf!("Capacité {i}", "Ability {i}") }, "name": a["name"], "text": body.join("\n"), "stats": stats}))
        })
        .collect()
}

const GUNS: [(&str, Tr); 7] = [("Assault rifle", Tr("Assaut", "Assault")), ("Sub machine gun", Tr("Mitraillettes", "SMGs")), ("Light machine gun", Tr("Lourdes", "Heavy")), ("Marksman weapon", Tr("Précision", "Marksman")), ("Sniper", Tr("Sniper", "Sniper")), ("Shotgun", Tr("Pompe", "Shotguns")), ("Pistol", Tr("Poing", "Pistols"))];

const AMMO: [(&str, Tr, u32); 7] = [("heavyLight", Tr("Légères ou lourdes", "Light or heavy"), 0xe0a63c), ("Light", Tr("Légères", "Light"), 0xe0a63c), ("Heavy", Tr("Lourdes", "Heavy"), 0x3fb79a), ("Energy", Tr("Énergie", "Energy"), 0xa5c93c), ("Shotgun", Tr("Cartouches", "Shells"), 0xe05a3c), ("Sniper", Tr("Sniper", "Sniper"), 0x7f8cf0), ("Arrow", Tr("Flèches", "Arrows"), 0xc98a5a)];
const GUN_SOURCE: Tr = Tr("Chiffres du wiki Apex Legends de Fandom (CC BY-SA), images de apexlegends.wiki.gg (CC BY-NC-SA). Un équilibrage récent peut manquer.", "Numbers from the Apex Legends wiki on Fandom (CC BY-SA), images from apexlegends.wiki.gg (CC BY-NC-SA). A recent balance change may be missing.");
const GUN_SORTS: [Tr; 6] = [Tr("Nom", "Name"), Tr("Dégâts", "Damage"), Tr("Dégâts à la tête", "Headshot damage"), Tr("Cadence", "Fire rate"), Tr("Chargeur", "Magazine"), Tr("DPS", "DPS")];
const GUN_BARS: [(Tr, &str); 5] = [(Tr("Dégâts", "Damage"), "body"), (Tr("Tête", "Head"), "head"), (Tr("Tirs par minute", "Rounds per minute"), "rate"), (Tr("Chargeur", "Magazine"), "mag"), (Tr("DPS", "DPS"), "dps")];

fn gun_nums(g: &Value) -> [f64; 5] {
    let numbers = |s: &str| s.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|x| x.parse::<f64>().ok()).collect::<Vec<_>>();
    let first = |s: &str| numbers(s).first().copied().unwrap_or(0.0);
    let total = |k: &str| {
        let x = text(&g[k]);
        x.split('×').map(first).filter(|n| *n > 0.0).product::<f64>() * f64::from(u8::from(first(x) > 0.0))
    };
    let mag = text(&g["mag"]);
    [total("body"), total("head"), first(text(&g["rate"])), if mag.contains('∞') { f64::INFINITY } else { numbers(mag).last().copied().unwrap_or(0.0) }, first(text(&g["dps"]))]
}

fn gun_text(g: &Value, k: &str) -> String {
    let x = text(&g[k]);
    if x.is_empty() || x == "?" { "–".to_string() } else { crate::lang::dec(x.to_string()).replace('~', tr!(" à ", " to ")) }
}

fn gun_kind(g: &Value) -> &'static str {
    let kind = text(&g["type"]);
    GUNS.iter().find(|x| x.0 == kind).map(|x| x.1.get()).unwrap_or(tr!("Autre", "Other"))
}

fn gun_ammo(g: &Value) -> (&'static str, u32) {
    AMMO.iter().find(|x| text(&g["ammo"]).contains(x.0)).map(|x| (x.1.get(), x.2)).unwrap_or((tr!("Spéciales", "Specials"), 0x8f97a8))
}

fn gun_tops(v: &Value) -> [f64; 5] {
    list(v).map(gun_nums).fold([1.0; 5], |mut top, n| {
        for (t, x) in top.iter_mut().zip(n) {
            if x.is_finite() {
                *t = t.max(x);
            }
        }
        top
    })
}

fn gun_bars(g: &Value, tops: &[f64; 5], only: &[usize]) -> Vec<JeuxBar> {
    let n = gun_nums(g);
    only.iter().filter(|i| n[**i] > 0.0).map(|i| JeuxBar { label: ss(GUN_BARS[*i].0), value: ss(gun_text(g, GUN_BARS[*i].1)), part: (n[*i] / tops[*i]).min(1.0) as f32 }).collect()
}

fn gun_card(g: &Value, tops: &[f64; 5]) -> JeuxGun {
    let (ammo, color) = gun_ammo(g);
    let name = text(&g["name"]);
    JeuxGun { image: ss(text(&g["image"])), name: ss(name), kind: ss(gun_kind(g)), ammo: ss(ammo), color: tint(color), bars: ms(gun_bars(g, tops, &[0, 2, 3])), route: ss(format!("go:a-armes-fiche/{name}")) }
}

fn gun_lines(v: &Value) -> Vec<Line> {
    list(v).map(|g| Line { name: text(&g["name"]).into(), group: text(&g["type"]).into(), route: String::new(), nums: gun_nums(g).to_vec(), cells: vec![] }).collect()
}

const CRATES: [(&str, Tr); 6] = [("Case", Tr("Caisses", "Cases")), ("Souvenir", Tr("Souvenirs", "Souvenirs")), ("Sticker Capsule", Tr("Stickers", "Stickers")), ("Autograph Capsule", Tr("Autographes", "Autographs")), ("Graffiti", Tr("Graffitis", "Graffiti")), ("Music Kit Box", Tr("Musiques", "Music kits"))];

fn crates(v: &Value, cat: &str, q: &str) -> Vec<JeuxCard> {
    let q = fold(q.trim());
    let mut l: Vec<&Value> = list(v).filter(|c| c["type"] == cat && fold(text(&c["name"])).contains(&q)).collect();
    l.sort_by(|x, y| text(&y["first_sale_date"]).cmp(text(&x["first_sale_date"])));
    l.iter()
        .map(|c| {
            let n = list(&c["contains"]).count();
            JeuxCard { image: ss(text(&c["image"])), title: ss(text(&c["name"])), sub: ss(if n > 0 { tf!("{n} objets", "{n} items") } else { String::new() }), value: ss(text(&c["first_sale_date"]).split(['/', '-']).next().unwrap_or_default()), color: tint(0xe0a63c), ..Default::default() }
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

fn select<L: AsRef<str>>(all: &[(&str, L)], on: &str) -> Vec<Opt> {
    all.iter().map(|(k, l)| opt(format!("jcat:{k}"), l, *k == on)).collect()
}

fn same_groups(old: &[JeuxGroup], new: &[JeuxGroup]) -> bool {
    old.len() == new.len() && old.iter().zip(new).all(|(x, y)| x.title == y.title && x.cards.iter().eq(y.cards.iter()))
}

pub fn render(a: &mut App) {
    let st = &a.jeux;
    if crate::fiches::is(&st.view) {
        let out = crate::fiches::page(&st.view, st.id, &st.q, st.wait);
        a.data().set_jeux(out);
        return;
    }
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
        "e-conseils" => {
            let (cats, tips) = crate::echecs::tips(&st.cat);
            out.search = false;
            out.advice = true;
            out.text = ss(tr!("Des règles simples à appliquer dès ta prochaine partie. Pendant une partie contre un joueur, joue seul : l'aide est interdite.", "Simple rules to use from your next game. When you play a person, play alone: outside help is forbidden."));
            out.cats = ms(select(&cats, &st.cat));
            out.spells = ms(tips);
        }
        v if v.ends_with("-offerts") => {
            out.search = false;
            out.text = ss(tr!("Des jeux PC à récupérer gratuitement, pour un temps limité. Liste de GamerPower.com.", "PC games you can claim for free, for a limited time. List from GamerPower.com."));
            out.actions = ms(vec![opt("open:https://www.gamerpower.com/", "GamerPower.com", false)]);
            out.news = ms(offers(&get("offerts"), &chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()));
            if out.news.row_count() == 0 {
                out.error = ss(tr!("Aucun jeu offert en ce moment. Reviens demain.", "No free games right now. Come back tomorrow."));
            }
        }
        "d-heros" => {
            out.text = ss(tr!("Toutes les parties des 30 derniers jours, d'après deadlock-api.com. Les 15 % de héros qui gagnent le plus sont en S. Clique sur un héros pour voir ses sorts.", "All games from the last 30 days, from deadlock-api.com. The top 15% of heroes by win rate are S. Click a hero to see their abilities."));
            let mut tabs = vec![("", tr!("Tous", "All"))];
            tabs.extend(KINDS.map(|k| (k.0, k.1.get())));
            out.cats = ms(select(&tabs, &st.cat));
            table(&[(tr!("Héros", "Hero"), 0.0), ("-Tier", 70.0), (tr!("-Rôle", "-Role"), 110.0), (tr!("Winrate", "Win rate"), 100.0), (tr!("Présence", "Pick rate"), 100.0), ("KDA", 80.0), (tr!("Âmes", "Souls"), 100.0), (tr!("Parties", "Games"), 100.0), (tr!("Sur 7 jours", "Over 7 days"), 110.0)], moving(hero_lines(&get("heros"), &get("stats")), &get("semaine"), &get("avant")), &mut out);
        }
        "d-objets" => {
            out.text = ss(tr!("Winrate de chaque objet quand il est acheté, d'après deadlock-api.com.", "Win rate of each item when bought, from deadlock-api.com."));
            let mut tabs = vec![("", tr!("Tous", "All"))];
            tabs.extend(SLOTS.map(|x| (x.0, x.1.get())));
            out.cats = ms(select(&tabs, &st.cat));
            table(&[(tr!("Objet", "Item"), 0.0), ("-Type", 100.0), (tr!("Winrate", "Win rate"), 100.0), (tr!("Prix", "Price"), 90.0), (tr!("Acheté vers", "Bought around"), 120.0), (tr!("Parties", "Games"), 120.0)], item_lines(&get("objets"), &get("achats")), &mut out);
        }
        "c-direct" => {
            if st.err.is_empty() {
                crate::cs2::show(&mut out, &get("arsenal"));
            }
        }
        "g-direct" => {
            if st.err.is_empty() {
                crate::rocket::show(&mut out);
            }
        }
        "d-direct" => {
            let (games, names, stats) = (get("direct"), get("heros"), get("stats"));
            let now = chrono::Utc::now().timestamp() as f64;
            out.text = ss(tr!("Les parties que l'on peut regarder en ce moment, d'après deadlock-api.com. Mise à jour chaque minute.", "Games you can watch right now, from deadlock-api.com. Updated every minute."));
            let mut tabs = vec![("", tr!("Toutes", "All"))];
            tabs.extend([(tr!("Classé", "Ranked"), tr!("Classé", "Ranked")), ("Normal", "Normal"), (tr!("Bagarre de rue", "Street Brawl"), tr!("Bagarre de rue", "Street Brawl"))]);
            out.cats = ms(select(&tabs, &st.cat));
            if let Some((m, side)) = steam_id().and_then(|me| own_game(&games, me)) {
                let (faces, lines) = (heroes(&names), hero_lines(&names, &stats));
                let team = |mine: bool| ms(list(&m["players"]).filter(|p| (p["team"].as_i64() == Some(side)) == mine).filter_map(|p| p["hero_id"].as_i64()).filter_map(|id| {
                    let (name, icon) = faces.get(&id)?;
                    let route = format!("d-heros-fiche/{id}");
                    let wr = lines.iter().find(|l| l.route == route).map(|l| pct1(l.nums[0])).unwrap_or_default();
                    Some(JeuxCard { image: ss(icon), title: ss(name), value: ss(wr), sub: ss(tr!("Winrate", "Win rate")), route: ss(format!("go:{route}")), ..Default::default() })
                }).collect());
                let (us, them) = (num(&m[format!("net_worth_team_{side}")]), num(&m[format!("net_worth_team_{}", 1 - side)]));
                out.title = ss(tr!("Ta partie en direct", "Your live game"));
                out.stats = ms(vec![crate::stat(fr(us as i64), tr!("Âmes de ton équipe", "Your team's souls"), good(us >= them)), crate::stat(fr(them as i64), tr!("Âmes en face", "Enemy souls"), 0), crate::stat(mmss((now - num(&m["start_time"])).max(0.0)), tr!("Depuis", "For"), 0), crate::stat(mode(m), "Mode", 0)]);
                out.groups = ms(vec![JeuxGroup { title: ss(tr!("Ton équipe", "Your team")), cards: team(true), ..Default::default() }, JeuxGroup { title: ss(tr!("En face", "Enemy team")), cards: team(false), ..Default::default() }]);
            }
            table(&[("Mode", 130.0), (tr!("-Équipe 1", "-Team 1"), 0.0), (tr!("Âmes 1", "Souls 1"), 90.0), (tr!("-Équipe 2", "-Team 2"), 0.0), (tr!("Âmes 2", "Souls 2"), 90.0), (tr!("Depuis", "For"), 90.0), (tr!("Spectateurs", "Spectators"), 120.0)], live_lines(&names, &games, now), &mut out);
        }
        "d-classement" => {
            out.text = ss(tr!("Les 200 meilleurs joueurs d'Europe et leurs héros favoris.", "The top 200 players in Europe and their favorite heroes."));
            let (names, top) = (get("heros"), get("top"));
            if st.q.trim().is_empty() {
                out.groups = ms(vec![JeuxGroup { title: ss(tr!("Le podium", "The podium")), cards: ms(podium(&names, &top)), cols: 3, ..Default::default() }]);
            }
            table(&[(tr!("Joueur", "Player"), 0.0), (tr!("-Héros le plus joué", "-Most played hero"), 260.0), (tr!("-Héros favoris", "-Favorite heroes"), 180.0)], top_lines(&names, &top), &mut out);
        }
        "d-profil" => {
            out.search = false;
            let games = get("parties");
            let all: Vec<&Value> = list(&games).collect();
            let me = get("moi");
            let who = text(&me[0]["personaname"]);
            if who.is_empty() { out.text = ss(tr!("Ton compte Steam est trouvé tout seul.", "Your Steam account is found automatically.")); } else { out.title = ss(who); }
            let badge = get("rang")["badge"].as_i64().unwrap_or(0);
            let ranks = get("rangs");
            if let Some(r) = list(&ranks).find(|r| r["tier"].as_i64() == Some(badge / 10)).filter(|_| badge > 0) {
                out.text = ss(format!("{} {}", text(&r["name"]), badge % 10));
                out.badge = ss(text(&r["images"]["large"]));
            }
            if all.is_empty() && st.err.is_empty() {
                out.error = ss(tr!("Aucune partie Deadlock trouvée sur ton compte Steam. Kairo demande tes parties à deadlock-api.com, avec ton numéro de compte Steam public.", "No Deadlock games found on your Steam account. Kairo asks deadlock-api.com for your games, using your public Steam account number."));
            } else if !all.is_empty() {
                let last = &all[..all.len().min(20)];
                let w = last.iter().filter(|m| won(m)).count() as f64 / last.len() as f64;
                let sum = |k: &str| last.iter().map(|m| num(&m[k])).sum::<f64>();
                let kda = (sum("player_kills") + sum("player_assists")) / sum("player_deaths").max(1.0);
                let per = sum("net_worth") / (sum("match_duration_s") / 60.0).max(1.0);
                out.stats = ms(vec![crate::stat(crate::text::pct0(w), tr!("Winrate, 20 dernières", "Win rate, last 20"), good(w >= 0.5)), crate::stat(d2(kda), "KDA", 0), crate::stat(fr(per as i64), tr!("Âmes par minute", "Souls per minute"), 0), crate::stat(d1(sum("last_hits") / last.len() as f64), tr!("Derniers coups", "Last hits"), 0), crate::stat(fr(all.len() as i64), tr!("Parties", "Games"), 0)]);
                table(&[(tr!("Héros", "Hero"), 0.0), (tr!("Quand", "When"), 130.0), (tr!("Résultat", "Result"), 110.0), ("KDA", 120.0), (tr!("Âmes", "Souls"), 100.0), (tr!("Durée", "Duration"), 90.0)], match_lines(&get("heros"), &games), &mut out);
            }
        }
        "f-boutique" => {
            let all = shop(&get("boutique"));
            let q = fold(st.q.trim());
            let mut names: Vec<&str> = vec![];
            all.iter().for_each(|x| if !x.0.is_empty() && !names.contains(&x.0.as_str()) { names.push(&x.0) });
            let mut cats = vec![opt("jcat:", tr!("Toute la boutique", "The whole shop"), st.cat.is_empty())];
            cats.extend(names.iter().map(|n| opt(format!("jcat:{n}"), n, *n == st.cat)));
            out.pick_label = ss(if st.cat.is_empty() { tr!("Toute la boutique", "The whole shop") } else { &st.cat });
            out.pick = ms(cats);
            out.text = ss(tr!("Les prix sont en V-Bucks. La boutique change chaque nuit, à 1 h ou 2 h. Clique sur un objet pour être prévenu quand il revient.", "Prices are in V-Bucks. The shop changes every night, at 1 or 2 am (Paris time). Click an item to be told when it comes back."));
            out.cards = ms(all.iter().filter(|x| (st.cat.is_empty() || x.0 == st.cat) && fold(&x.1.title).contains(&q)).map(|x| wished(x.1.clone(), &wishes())).collect());
        }
        "f-carte" => {
            out.search = false;
            out.picture = ss(text(&get("carte")["data"]["images"]["pois"]));
        }
        "f-actus" => {
            out.search = false;
            out.news = ms(motds(&get("actus")));
            out.news_long = true;
        }
        "r-heros" => {
            let v = get("rivals");
            let set = rivals_set(&v, &st.rank);
            let day = |k: &str| text(&v[k]).split('-').rev().take(2).collect::<Vec<_>>().join("/");
            out.text = ss(tf!("Partie classée sur PC, du {} au {}. Chiffres officiels de marvelrivals.com : tier selon le winrate, dans chaque rôle la présence fait 100 %. Clique sur un héros pour voir ses sorts.", "Ranked games on PC, from {} to {}. Official numbers from marvelrivals.com: tier based on win rate, pick rate adds up to 100% within each role. Click a hero to see their abilities.", day("start"), day("end")));
            out.cats = ms(select(&ROLES, &st.cat));
            out.pick = ms(RANKS.iter().map(|(k, l)| opt(format!("jrank:{k}"), l, *k == st.rank)).collect());
            out.pick_label = ss(RANKS.iter().find(|x| x.0 == st.rank).map(|x| x.1).unwrap_or_default());
            table(&[(tr!("Héros", "Hero"), 0.0), (tr!("-Rôle", "-Role"), 130.0), ("-Tier", 80.0), (tr!("Winrate", "Win rate"), 110.0), (tr!("Présence", "Pick rate"), 110.0), (tr!("Banni", "Banned"), 110.0)], rival_lines(&v, set), &mut out);
        }
        "t-objets" | "t-augments" => {
            let items = st.view == "t-objets";
            let kinds: &[(&str, Tr, u32)] = if items { &TFT_ITEMS } else { &TFT_AUGMENTS };
            out.text = ss(if items { tr!("Tous les objets du set, leur recette et leur effet.", "Every item in the set, its recipe and its effect.") } else { tr!("Tous les augments du set et leur effet.", "Every augment in the set and its effect.") });
            out.flat = true;
            out.wide = true;
            let tabs: Vec<(&str, &str)> = kinds.iter().map(|k| (k.0, k.1.get())).collect();
            out.cats = ms(select(&tabs, &st.cat));
            let cards = tft_cards(&get("tft"), kinds, &st.cat, &st.q);
            out.longest = cards.iter().map(|c| c.sub.chars().count()).max().unwrap_or(0) as i32;
            out.cards = ms(cards);
        }
        "o-heros" => {
            let v = get("stats");
            out.text = ss(tr!("Parties publiques des 7 derniers jours, d'après OpenDota. Les 15 % de héros qui gagnent le plus sont en S. Clique sur un héros pour voir ses sorts.", "Public games from the last 7 days, from OpenDota. The top 15% of heroes by win rate are S. Click a hero to see their abilities."));
            let mut tabs = vec![("", tr!("Tous", "All"))];
            tabs.extend(crate::dota::ATTRS.map(|x| (x.0, x.1.get())));
            out.cats = ms(select(&tabs, &st.cat));
            let ranks = crate::dota::ranks(&v);
            out.pick = ms(ranks.iter().map(|(k, l)| opt(format!("jrank:{k}"), l, *k == st.rank)).collect());
            out.pick_label = ss(ranks.iter().find(|x| x.0 == st.rank).map(|x| x.1.as_str()).unwrap_or_default());
            table(&[(tr!("Héros", "Hero"), 0.0), ("-Tier", 80.0), (tr!("-Attribut", "-Attribute"), 130.0), (tr!("-Attaque", "-Attack"), 130.0), (tr!("Winrate", "Win rate"), 110.0), (tr!("Présence", "Pick rate"), 110.0), (tr!("Parties", "Games"), 120.0)], crate::dota::hero_lines(&v, &st.rank), &mut out);
        }
        "o-heros-fiche" => {
            let (sheet, stats) = (get("heros1"), get("stats"));
            let h = crate::dota::hero(&sheet);
            let (tags, color) = crate::dota::head(h, &stats, st.id);
            out.search = false;
            if h.is_null() {
                if st.err.is_empty() {
                    out.error = ss(tr!("Ce héros n'est pas dans la liste de Valve.", "This hero isn't in Valve's list."));
                }
            } else {
                out.title = ss(text(&h["name_loc"]));
                out.text = ss(plus::strip_tags(text(&h["npe_desc_loc"])));
                out.figure = ss(crate::dota::figure(h));
                out.color = tint(color);
                out.tags = ms(tags.iter().map(ss).collect());
                out.stats = ms([crate::dota::summary(&stats, st.id), crate::dota::facts(h)].concat());
                out.spells = ms(spells(&crate::dota::spells(h), color));
                out.lore = ss(crate::dota::lore(h));
                out.groups = ms(crate::dota::bought(&get("pros"), &get("magasin")));
                out.cols = ms(vec![col(tr!("Rang moyen de la partie", "Average rank of the game"), 0.0), col(tr!("Winrate", "Win rate"), 130.0), col(tr!("Présence", "Pick rate"), 130.0), col(tr!("Parties", "Games"), 130.0)]);
                out.rows = ms(crate::dota::rank_rows(&stats, st.id));
                out.foot = ss(tr!("Textes et images officiels de Valve, sur dota2.com. Winrates des 7 derniers jours et achats des 100 dernières parties de pros connues, d'après OpenDota.", "Official texts and images from Valve, on dota2.com. Win rates from the last 7 days and purchases from the latest 100 known pro games, from OpenDota."));
            }
        }
        "d-heros-fiche" => {
            let h = get("heros1");
            let all = hero_lines(&get("heros"), &get("stats"));
            let route = format!("d-heros-fiche/{}", st.id);
            out.title = ss(text(&h["name"]));
            out.text = ss(text(&h["description"]["role"]));
            out.banner = ss(h["images"]["background_image_webp"].as_str().or(h["images"]["background_image"].as_str()).map(|u| format!("hd:500:50:30:{u}")).unwrap_or_default());
            out.portrait = ss(h["images"]["icon_hero_card_webp"].as_str().unwrap_or(text(&h["images"]["icon_hero_card"])));
            let kind = hero_kind(text(&h["hero_type"]));
            let weapon = text(&h["gun_tag"]);
            out.tags = ms(std::iter::once(kind.0).chain(list(&h["tags"]).map(text)).chain(Some(weapon).filter(|w| !w.is_empty())).map(ss).collect());
            out.spells = ms(spells(&dl_spells(&h, &get("sorts")), kind.1));
            out.lore = ss(["playstyle", "lore"].iter().map(|k| text(&h["description"][*k])).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n\n"));
            out.foot = ss(tr!("Sorts et textes du jeu en français, d'après deadlock-api.com.", "In-game abilities and texts, from deadlock-api.com."));
            if let Some((i, l)) = all.iter().enumerate().find(|x| x.1.route == route) {
                out.stats = ms(vec![crate::stat(letter(i, all.len()).0, "Tier", 0), crate::stat(pct1(l.nums[0]), tr!("Winrate", "Win rate"), good(l.nums[0] >= 0.5)), crate::stat(pct1(l.nums[1]), tr!("Présence", "Pick rate"), 0), crate::stat(d2(l.nums[2]), "KDA", 0), crate::stat(fr(l.nums[3] as i64), tr!("Âmes par partie", "Souls per game"), 0)]);
            }
            out.groups = ms(duels(&get("heros"), &get("duels"), st.id));
            let mut tabs = vec![("", tr!("Tous les objets", "All items"))];
            tabs.extend(SLOTS.map(|x| (x.0, x.1.get())));
            out.cats = ms(select(&tabs, &st.cat));
            table(&[(tr!("Objet", "Item"), 0.0), ("-Type", 100.0), (tr!("Winrate", "Win rate"), 100.0), (tr!("Prix", "Price"), 90.0), (tr!("Acheté vers", "Bought around"), 120.0), (tr!("Parties", "Games"), 120.0)], item_lines(&get("objets"), &get("achats")), &mut out);
        }
        "r-heros-fiche" => {
            let (f, v) = (get("fiche"), get("rivals"));
            let (role, color) = role(text(&f["role"]));
            out.search = false;
            out.title = ss(f["name"].as_str().unwrap_or(tr!("Héros", "Hero")));
            out.text = ss(text(&f["real"]));
            out.figure = ss(text(&f["figure"]));
            out.color = tint(color);
            out.tags = ms(vec![ss(role)]);
            let route = format!("r-heros-fiche/{}", st.slug);
            let mut stats = vec![];
            if let Some(l) = rival_lines(&v, rivals_set(&v, "all")).iter().find(|l| l.route == route) {
                stats.extend([crate::stat(&l.cells[2].text, "Tier", 0), crate::stat(pct1(l.nums[0]), tr!("Winrate en classé", "Ranked win rate"), good(l.nums[0] >= 0.5)), crate::stat(pct1(l.nums[1]), tr!("Présence", "Pick rate"), 0), crate::stat(pct1(l.nums[2]), tr!("Banni", "Banned"), 0)]);
            }
            if !text(&f["health"]).is_empty() {
                stats.push(crate::stat(text(&f["health"]), tr!("Points de vie", "Health"), 0));
            }
            out.stats = ms(stats);
            out.spells = ms(spells(&f["spells"], color));
            out.lore = ss(text(&f["lore"]));
            out.foot = ss(tr!("Fiche officielle de marvelrivals.com. Le site n'existe pas en français : les noms et les textes sont en anglais.", "Official page from marvelrivals.com."));
        }
        "a-legendes-fiche" => {
            let f = get("fiche");
            let (label, color) = class(text(&f["class"]));
            out.search = false;
            out.title = ss(f["name"].as_str().unwrap_or(tr!("Légende", "Legend")));
            out.text = ss(text(&f["line"]));
            out.figure = ss(text(&f["figure"]));
            out.color = tint(color);
            out.tags = ms(vec![ss(label)]);
            out.stats = ms(list(&f["facts"]).map(|x| crate::stat(text(&x[1]), text(&x[0]), 0)).collect());
            out.spells = ms(spells(&f["spells"], color));
            let quote = text(&f["quote"]);
            out.lore = ss(if quote.is_empty() { text(&f["lore"]).to_string() } else { tf!("« {quote} »\n\n{}", "\"{quote}\"\n\n{}", text(&f["lore"])) });
            out.foot = ss(tr!("Textes et images officiels d'Electronic Arts, sur ea.com.", "Official texts and images from Electronic Arts, on ea.com."));
        }
        "a-legendes" => {
            out.text = ss(tr!("Toutes les légendes et leur classe, d'après ea.com. Clique sur une légende pour voir ses capacités.", "Every legend and their class, from ea.com. Click a legend to see their abilities."));
            let mut tabs = vec![("", tr!("Toutes", "All"))];
            tabs.extend(CLASSES.map(|c| (c.0, c.1.get())));
            out.cats = ms(select(&tabs, &st.cat));
            out.tall = true;
            let q = fold(st.q.trim());
            out.cards = ms(list(&get("legendes")).filter(|l| (st.cat.is_empty() || l["class"] == st.cat.as_str()) && fold(text(&l["name"])).contains(&q)).map(legend).collect());
        }
        "a-armes" => {
            out.text = ss(tr!("Dégâts par balle, sans bonus. Les barres comparent chaque arme à la meilleure du jeu. Clique sur une arme pour tout voir.", "Damage per bullet, no bonuses. The bars compare each weapon with the best in the game. Click a weapon to see everything."));
            let mut tabs = vec![("", tr!("Toutes", "All"))];
            tabs.extend(GUNS.map(|x| (x.0, x.1.get())));
            out.cats = ms(select(&tabs, &st.cat));
            out.pick = ms(GUN_SORTS.iter().enumerate().map(|(i, l)| opt(format!("jsort:{i}"), l, i == st.sort)).collect());
            out.pick_label = ss(tf!("Tri : {}", "Sort: {}", GUN_SORTS.get(st.sort).unwrap_or(&GUN_SORTS[1])));
            let v = get("armes");
            let tops = gun_tops(&v);
            out.guns = ms(shown(st, gun_lines(&v)).iter().filter_map(|l| list(&v).find(|g| g["name"] == l.name.as_str())).map(|g| gun_card(g, &tops)).collect());
            out.foot = ss(GUN_SOURCE);
        }
        "a-armes-fiche" => {
            let v = get("armes");
            let tops = gun_tops(&v);
            out.search = false;
            let gun = list(&v).find(|g| g["name"] == st.slug.as_str());
            if let Some(g) = gun {
                let (ammo, color) = gun_ammo(g);
                out.title = ss(&st.slug);
                out.text = ss(tr!("Dégâts par balle, sans bonus.", "Damage per bullet, no bonuses."));
                out.figure = ss(g["big"].as_str().or(g["image"].as_str()).map(|u| format!("s:640:{u}")).unwrap_or_default());
                out.color = tint(color);
                out.tags = ms(vec![ss(gun_kind(g)), ss(tf!("Munitions : {}", "Ammo: {}", ammo.to_lowercase()))]);
                out.bars = ms(gun_bars(g, &tops, &[0, 1, 2, 3, 4]));
                let more = [("legs", tr!("Dégâts aux jambes", "Leg damage"), ""), ("quick", tr!("Rechargement rapide", "Tactical reload"), " s"), ("full", tr!("Rechargement complet", "Full reload"), " s")];
                out.stats = ms(more.iter().filter(|m| text(&g[m.0]).starts_with(|c: char| c.is_ascii_digit())).map(|m| crate::stat(format!("{}{}", gun_text(g, m.0), m.2), m.1, 0)).collect());
                out.guns = ms(list(&v).filter(|x| x["type"] == g["type"] && x["name"] != g["name"]).map(|x| gun_card(x, &tops)).collect());
                out.foot = ss(GUN_SOURCE);
            } else if st.err.is_empty() {
                out.error = ss(tr!("Cette arme n'est plus dans la liste.", "This weapon is no longer in the list."));
            }
        }
        "c-caisses" => {
            out.text = ss(tr!("Toutes les caisses et capsules, de la plus récente à la plus ancienne. Les noms sont en anglais.", "Every case and capsule, newest first."));
            out.cats = ms(select(&CRATES, &st.cat));
            out.cards = ms(crates(&get("caisses"), &st.cat, &st.q));
        }
        "f-nouveautes" => {
            out.text = ss(tr!("Les objets ajoutés par la dernière mise à jour du jeu. Ils n'arrivent pas tous en boutique.", "Items added by the latest game update. Not all of them reach the shop."));
            let v = get("neuf");
            let all: Vec<&Value> = list(&v["data"]["items"]["br"]).collect();
            let kinds: std::collections::BTreeSet<&str> = all.iter().map(|x| text(&x["type"]["displayValue"])).filter(|x| !x.is_empty()).collect();
            let mut cats = vec![opt("jcat:", tr!("Tous les types", "All types"), st.cat.is_empty())];
            cats.extend(kinds.iter().map(|k| opt(format!("jcat:{k}"), k, *k == st.cat)));
            out.pick_label = ss(if st.cat.is_empty() { tr!("Tous les types", "All types") } else { &st.cat });
            out.pick = ms(cats);
            let q = fold(st.q.trim());
            out.cards = ms(all.iter().filter(|x| (st.cat.is_empty() || x["type"]["displayValue"] == st.cat.as_str()) && fold(text(&x["name"])).contains(&q)).map(|x| wished(cosmetic(x), &wishes())).collect());
        }
        v if v.ends_with("-accueil") => {
            out.search = false;
            out.home = true;
            let game = game_of(v).unwrap_or_default();
            let feed = get("actus");
            let cut = |url: &str, y: u32| ss(if url.is_empty() { String::new() } else { format!("hd:500:50:{y}:{url}") });
            if let Some(app) = plus::steam_app(game) {
                out.banner = cut(&plus::banner(app), match game {
                    "apex" => 0,
                    "deadlock" => 20,
                    _ => 30,
                });
                let n = num(&get("enligne")["response"]["player_count"]);
                if n > 0.0 {
                    out.text = ss(tf!("{} joueurs en ce moment sur Steam", "{} players on Steam right now", fr(n as i64)));
                }
                let mut news = plus::news(&feed, app);
                if game == "rivals" {
                    let mut seen = std::collections::HashSet::new();
                    news.retain(|n| seen.insert(n.image.clone()));
                }
                news.truncate(if ["rivals", "deadlock"].contains(&game) { 4 } else { 8 });
                out.news = ms(news.into_iter().map(|n| JeuxCard { image: ss(n.image), title: ss(n.title), sub: ss(n.text), value: ss(ago(n.at)), route: ss(format!("open:{}", n.link)), ..Default::default() }).collect());
                out.news_title = ss(tr!("Actualités et patchs", "News and patches"));
            }
            let tall = |lines: &[Line], n: usize, sub: &str, pic: &dyn Fn(&str) -> String, color: &dyn Fn(&str) -> u32| -> Vec<JeuxCard> {
                lines.iter().take(8).map(|l| JeuxCard { image: ss(pic(l.route.rsplit('/').next().unwrap_or_default())), title: ss(&l.name), value: ss(pct1(l.nums[n])), sub: ss(sub), color: tint(color(&l.group)), route: ss(format!("go:{}", l.route)), ..Default::default() }).collect()
            };
            match game {
                "deadlock" => {
                    let names = get("heros");
                    let pic = |id: &str| list(&names).find(|h| h["id"].to_string() == id).map(|h| h["images"]["icon_hero_card_webp"].as_str().unwrap_or(text(&h["images"]["icon_hero_card"])).to_string()).unwrap_or_default();
                    let color = |k: &str| hero_kind(k).1;
                    let mut lines = hero_lines(&names, &get("stats"));
                    let best = tall(&lines, 0, tr!("Winrate", "Win rate"), &pic, &color);
                    lines.sort_by(|x, y| y.nums[1].total_cmp(&x.nums[1]));
                    let played = tall(&lines, 1, tr!("Présence", "Pick rate"), &pic, &color);
                    out.groups = ms([(tr!("Les héros qui gagnent le plus", "Heroes with the highest win rate"), best), (tr!("Les héros les plus joués", "Most played heroes"), played)].into_iter().map(|(t, c)| JeuxGroup { title: ss(t), route: ss("go:d-heros"), cards: ms(c), cols: 8, tall: true }).collect());
                }
                "dota" => {
                    let v = get("stats");
                    let pic = |id: &str| crate::dota::portrait(&v, id);
                    let color = |k: &str| crate::dota::attr(k).1;
                    let mut lines = crate::dota::hero_lines(&v, "all");
                    let best = tall(&lines, 0, tr!("Winrate", "Win rate"), &pic, &color);
                    lines.sort_by(|x, y| y.nums[1].total_cmp(&x.nums[1]));
                    let played = tall(&lines, 1, tr!("Présence", "Pick rate"), &pic, &color);
                    out.groups = ms([(tr!("Les héros qui gagnent le plus", "Heroes with the highest win rate"), best), (tr!("Les héros les plus joués", "Most played heroes"), played)].into_iter().map(|(t, c)| JeuxGroup { title: ss(t), route: ss("go:o-heros"), cards: ms(c), cols: 8, tall: true }).collect());
                }
                "rocket" => out.stats = ms(crate::rocket::summary()),
                "tft" => {
                    let v = get("tft");
                    out.banner = cut(&crate::welcome::tft_splash(), 40);
                    out.text = ss(match text(&v["set"]) {
                        "" => String::new(),
                        set => tf!("Set {set}, d'après les parties classées lues par OP.GG", "Set {set}, from ranked games read by OP.GG"),
                    });
                    let card = |x: &Value, color: u32, route: &str| JeuxCard { image: ss(text(&x["icon"])), title: ss(text(&x["name"])), sub: ss(text(&x["sub"])), value: ss(text(&x["value"])), color: tint(color), route: ss(route), ..Default::default() };
                    out.groups = ms(vec![
                        JeuxGroup { title: ss(tr!("Les decks les plus sûrs pour finir dans le top 4", "The safest comps for a top 4")), route: ss("go:t-decks"), cards: ms(list(&v["decks"]).map(|x| card(x, 0x8e6be6, "go:t-decks")).collect()), cols: 6, ..Default::default() },
                        JeuxGroup { title: ss(tr!("Les objets les plus posés sur les carrys", "Items most often built on carries")), route: ss("go:t-objets"), cards: ms(list(&v["items"]).map(|x| card(x, 0xe0a63c, "go:t-objets")).collect()), cols: 6, ..Default::default() },
                    ]);
                }
                "rivals" => {
                    let v = get("rivals");
                    let pic = |id: &str| v["heroes"][id]["card"].as_str().unwrap_or(text(&v["heroes"][id]["image"])).to_string();
                    let color = |k: &str| role(k).1;
                    out.groups = ms(ROLES[1..]
                        .iter()
                        .map(|(k, label)| {
                            let lines: Vec<Line> = rival_lines(&v, rivals_set(&v, "all")).into_iter().filter(|l| l.group == *k).collect();
                            JeuxGroup { title: ss(tf!("{label}, les meilleurs winrates en classé", "{label}, best ranked win rates")), route: ss("go:r-heros"), cards: ms(tall(&lines, 0, tr!("Winrate", "Win rate"), &pic, &color)), cols: 8, tall: true }
                        })
                        .collect());
                }
                "apex" => {
                    out.groups = ms(vec![JeuxGroup { title: ss(tr!("Les légendes", "Legends")), route: ss("go:a-legendes"), cards: ms(list(&get("legendes")).take(14).map(legend).collect()), cols: 7, tall: true }]);
                }
                "cs2" => {
                    out.groups = ms(vec![JeuxGroup { title: ss(tr!("Les dernières caisses", "Latest cases")), route: ss("go:c-caisses"), cards: ms(crates(&get("caisses"), "Case", "").into_iter().take(6).map(|c| JeuxCard { route: ss("go:c-caisses"), ..c }).collect()), cols: 6, ..Default::default() }]);
                }
                _ => {
                    let motds = motds(&feed);
                    out.banner = cut(crate::welcome::FORTNITE, 42);
                    out.text = ss(tr!("Boutique du jour, carte et nouveautés du jeu.", "Today's shop, map and what's new in the game."));
                    let neuf = get("neuf");
                    let fresh = &neuf["data"]["items"]["br"];
                    let all = shop(&get("boutique"));
                    let mut stats = vec![];
                    if !all.is_empty() {
                        stats.push(crate::stat(fr(all.len() as i64), tr!("Articles en boutique", "Items in the shop"), 0));
                    }
                    if list(fresh).count() > 0 {
                        stats.push(crate::stat(fr(list(fresh).count() as i64), tr!("Nouveaux objets", "New items"), 0));
                    }
                    if let Some(n) = text(&neuf["data"]["build"]).split("Release-").nth(1).and_then(|x| x.split('-').next()) {
                        stats.push(crate::stat(n, tr!("Version du jeu", "Game version"), 0));
                    }
                    out.stats = ms(stats);
                    let mut seen = std::collections::HashSet::new();
                    let cards: Vec<JeuxCard> = all.into_iter().filter(|x| seen.insert(x.0.clone())).take(12).map(|x| JeuxCard { route: ss("go:f-boutique"), ..x.1 }).collect();
                    let added: Vec<JeuxCard> = list(fresh).filter(|x| x["type"]["value"] == "outfit").chain(list(fresh).filter(|x| x["type"]["value"] != "outfit")).take(6).map(|x| JeuxCard { route: ss("go:f-nouveautes"), ..cosmetic(x) }).collect();
                    out.groups = ms([(tr!("En boutique aujourd'hui", "In the shop today"), "go:f-boutique", cards), (tr!("Nouveau dans le jeu", "New in the game"), "go:f-nouveautes", added)].into_iter().filter(|g| !g.2.is_empty()).map(|(t, r, c)| JeuxGroup { title: ss(t), route: ss(r), cards: ms(c), cols: 6, tall: false }).collect());
                    out.news = ms(motds);
                    out.news_long = true;
                    out.news_title = ss(tr!("Actualités", "News"));
                }
            }
            let old = a.data().get_jeux();
            let groups: Vec<JeuxGroup> = out.groups.iter().filter(|g| g.cards.row_count() > 0).collect();
            out.groups = if same_groups(&old.groups.iter().collect::<Vec<_>>(), &groups) { old.groups } else { ms(groups) };
            out.news = crate::refill(old.news, out.news.iter().collect());
            let empty = out.news.row_count() == 0 && out.groups.row_count() == 0;
            out.loading = st.wait && empty;
            if !empty {
                out.error = ss("");
            }
        }
        _ => {
            out.text = ss(tr!("Tous les skins du jeu, avec leur rareté et leur usure possible. Les noms sont en anglais.", "Every skin in the game, with its rarity and possible wear."));
            out.cats = ms(select(&CS_KINDS, &st.cat));
            out.cards = ms(skins(&get("skins"), &st.cat, &st.q));
        }
    }
    let old = a.data().get_jeux();
    if old.cards.row_count() == out.cards.row_count() && old.cards.iter().eq(out.cards.iter()) {
        out.cards = old.cards;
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
    fn home_waits_for_its_main_source() {
        for v in ["d-accueil", "f-accueil", "c-accueil", "a-accueil", "r-accueil", "o-accueil", "t-accueil"] {
            assert!(sources(v, 0, "").iter().any(|s| !LATE.contains(&s.0)), "{v}");
        }
    }

    #[test]
    fn groups_are_compared_by_content() {
        let g = |t: &str| JeuxGroup { title: ss("g"), cards: ms(vec![JeuxCard { title: ss(t), ..Default::default() }]), ..Default::default() };
        assert!(same_groups(&[g("a")], &[g("a")]));
        assert!(!same_groups(&[g("a")], &[g("b")]));
        assert!(!same_groups(&[], &[g("a")]));
    }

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
        assert_eq!((game_of("d-heros"), game_of("o-stats"), game_of("champion"), game_of("x")), (Some("deadlock"), Some("dota"), None, None));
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
    fn only_open_offers_are_shown() {
        let g = |title: &str, status: &str, end: &str| json!({"title": title, "status": status, "type": "Game", "end_date": end, "worth": "$5.99", "image": "i", "gamerpower_url": "https://www.gamerpower.com/x"});
        let v = json!([g("Lune (Steam) Giveaway", "Active", "2026-12-30 23:59:00"), g("Vieux (Epic) Giveaway", "Active", "2026-12-01 10:00:00"), g("Fini", "Expired", "N/A"), g("Libre Giveaway", "Active", "N/A")]);
        let l = offers(&v, "2026-12-25 12:00:00");
        assert_eq!((l.len(), l[0].title.as_str(), l[0].sub.as_str(), l[1].title.as_str()), (2, "Lune", "Steam, au lieu de $5.99", "Libre"));
    }

    #[test]
    fn heroes_are_ranked_and_sorted() {
        let h = json!([{"id": 1, "name": "Abrams", "images": {}}, {"id": 2, "name": "Vindicta", "images": {}}]);
        let s = json!([{"hero_id": 1, "wins": 40, "matches": 100, "total_deaths": 1}, {"hero_id": 2, "wins": 60, "matches": 100, "total_deaths": 1}, {"hero_id": 9, "wins": 9, "matches": 9}]);
        let l = hero_lines(&h, &s);
        assert_eq!((l.len(), l[0].name.as_str(), l[0].cells[1].text.as_str()), (2, "Vindicta", "S"));
        let st = JeuxState { sort: 1, asc: true, ..Default::default() };
        assert_eq!(shown(&st, l)[0].name, "Abrams");
        let week = |w: i64| json!([{"hero_id": 1, "wins": w, "matches": 1000}, {"hero_id": 2, "wins": 1, "matches": 2}]);
        let m = moving(hero_lines(&h, &s), &week(520), &week(500));
        let last = |i: usize| m[i].cells.last().unwrap().text.to_string();
        assert_eq!((last(0).as_str(), last(1).as_str(), m[1].nums.len()), ("–", "+2,0 pt", 6));
        assert!(won(&json!({"match_result": 1, "player_team": 1})));
    }

    #[test]
    fn deadlock_spells() {
        let h = json!({"name": "Infernus", "items": {"signature1": "a", "signature4": "b"}});
        let i = json!([{"class_name": "a", "name": "Napalm", "image": "u", "description": {"desc": "Inflige <svg x=\"1\"><path/></svg><b>dégâts</b>.", "t2_desc": "<i>+20</i> %"}, "properties": {"AbilityCooldown": {"value": 25.0, "postfix": "\u{a0}s"}, "AbilityCastRange": {"value": "20m", "postfix": "\u{a0}m"}, "AbilityCharges": {"value": "1"}}}, {"class_name": "b", "name": "Bombe", "description": {"active": "{s:hero_name} explose"}}]);
        let l = dl_spells(&h, &i);
        assert_eq!((l[0]["text"].as_str(), l[0]["stats"].clone()), (Some("Inflige dégâts.\nAmélioration 2 : +20 %"), json!([["Recharge", "25\u{a0}s"], ["Portée", "20\u{a0}m"]])));
        assert_eq!((l[1]["kind"].as_str(), l[1]["text"].as_str()), (Some("Ultime"), Some("Infernus explose")));
        assert_eq!(spells(&l, 0).len(), 2);
    }

    #[test]
    fn apex_guns() {
        let v = json!([{"name": "Peacekeeper", "type": "Shotgun", "body": "11×9", "head": "14×9", "rate": "44 à 51", "mag": "5", "ammo": "Shotgun Shells"}, {"name": "R-301", "type": "Assault rifle", "body": "13", "head": "23", "rate": "810", "mag": "21 à 31", "ammo": "Light Rounds", "image": "u"}, {"name": "Bocek", "type": "Marksman weapon", "body": "25-70", "mag": "∞", "ammo": "Mythic Arrows"}]);
        assert_eq!(gun_nums(&v[0]), [99.0, 126.0, 44.0, 5.0, 0.0]);
        let tops = gun_tops(&v);
        assert_eq!((tops[0], tops[2], tops[3]), (99.0, 810.0, 31.0));
        let c = gun_card(&v[1], &tops);
        assert_eq!((c.kind.as_str(), c.ammo.as_str(), c.bars.row_count(), c.bars.row_data(1).unwrap().part), ("Assaut", "Légères", 3, 1.0));
        assert_eq!(gun_bars(&v[2], &tops, &[3])[0].part, 1.0);
        assert_eq!(gun_ammo(&v[2]).0, "Flèches");
        assert_eq!(shown(&JeuxState { sort: 3, ..Default::default() }, gun_lines(&v))[0].name, "R-301");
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
