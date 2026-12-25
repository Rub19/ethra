use crate::lang::Tr;
use crate::net::{cached, json_now, net};
use serde_json::{json, Value};
use std::collections::HashMap;

const RIVALS: &str = "https://www.marvelrivals.com/heroes_data/";
const RIVAL: &str = "https://www.marvelrivals.com/heroes/";
const EA: Tr = Tr("https://www.ea.com/fr/games/apex-legends/apex-legends/characters-hub", "https://www.ea.com/games/apex-legends/apex-legends/characters-hub");
const WIKI: &str = "https://apexlegends.wiki.gg/api.php?format=json&formatversion=2&action=query&prop=imageinfo&iiprop=url&iiurlwidth=640&titles=";
const APEX: &str = "https://apexlegends.fandom.com/api.php?format=json&formatversion=2";
const STEAM_IMG: &str = "https://clan.fastly.steamstatic.com/images/";

pub fn steam_app(game: &str) -> Option<u32> {
    match game {
        "deadlock" => Some(1_422_450),
        "cs2" => Some(730),
        "apex" => Some(1_172_470),
        "rivals" => Some(2_767_030),
        "dota" => Some(570),
        "rocket" => Some(252_950),
        _ => None,
    }
}

pub fn banner(app: u32) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app}/library_hero_2x.jpg")
}

pub async fn load(what: &str) -> Result<Value, String> {
    let key = format!("json:plus2{}:{what}", crate::lang::pick("", "en"));
    let slug = |p: &str| what.strip_prefix(p).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).map(String::from);
    if let Some(s) = slug("rival/") {
        return cached(&key, rival(s)).await;
    }
    if let Some(s) = slug("legende/") {
        return cached(&key, one_legend(s)).await;
    }
    match what {
        "rivals" => cached(&key, rivals()).await,
        "tft-objets" => {
            let (r, d) = (crate::opgg::call("tft_list_item_combinations", json!({"lang": crate::lang::riot()})).await?, crate::tft_api::tft_data().await?);
            Ok(r["data"].as_array().into_iter().flatten().map(|x| json!({"name": x["name"], "kind": x["category"], "desc": x["desc"], "parts": x["composition"], "image": x["apiName"].as_str().and_then(|k| d.items.get(k)).map(|i| i.icon.clone())})).collect())
        }
        "tft-accueil" => {
            let home = async {
                let (r, d) = tokio::join!(crate::tft_api::tft_decks(), crate::tft_api::tft_data());
                let d = d?;
                Ok(tft_home(&r?.decks, &d))
            };
            cached(&key, home).await
        }
        "tft-augments" => {
            let r = crate::opgg::call("tft_list_augments", json!({"lang": crate::lang::riot()})).await?;
            Ok(r["rows"].as_array().into_iter().flatten().map(|x| json!({"desc": x[1], "name": x[2], "kind": x[3], "image": x[4]})).collect())
        }
        "legendes" => cached(&key, legends()).await,
        _ => cached(&key, weapons()).await,
    }
}

fn tft_home(decks: &[Value], d: &crate::tft_api::TftData) -> Value {
    let n = |k: &Value, x: &str| k["stat"]["label"][x].as_f64().unwrap_or(0.0);
    let mut best: Vec<&Value> = decks.iter().filter(|k| n(k, "pickRate") >= 0.005).collect();
    best.sort_by(|x, y| n(y, "top4Rate").total_cmp(&n(x, "top4Rate")));
    let carry = |k: &Value| k["units"].as_array().into_iter().flatten().filter(|u| u["isCore"] == true).max_by_key(|u| u["items"].as_array().map_or(0, Vec::len)).and_then(|u| d.units.get(u["key"].as_str()?)).map(|u| u.icon.clone());
    let cards: Vec<Value> = best
        .iter()
        .take(12)
        .map(|k| json!({"icon": carry(k), "name": k["name"][crate::lang::riot()].as_str().or(k["name"]["en_US"].as_str()), "sub": tf!("Moyenne {}", "Average {}", crate::text::d2(n(k, "avgPlacement"))), "value": crate::text::pct0(n(k, "top4Rate"))}))
        .collect();
    let mut seen: HashMap<&str, i64> = HashMap::new();
    for i in decks.iter().flat_map(|k| k["units"].as_array().into_iter().flatten()).filter(|u| u["isCore"] == true).flat_map(|u| u["items"].as_array().into_iter().flatten()).filter_map(Value::as_str) {
        *seen.entry(i).or_default() += 1;
    }
    let mut seen: Vec<_> = seen.into_iter().filter_map(|(k, c)| Some((d.items.get(k).filter(|i| !i.icon.is_empty())?, c))).collect();
    seen.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.name.cmp(&y.0.name)));
    let items: Vec<Value> = seen.iter().take(6).map(|(i, c)| json!({"icon": i.icon, "name": i.name, "sub": tr!("dans les decks méta", "in meta comps"), "value": format!("× {c}")})).collect();
    json!({"set": d.set, "decks": cards, "items": items})
}

async fn page(url: String) -> Result<String, String> {
    let r = net().http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    r.text().await.map_err(|e| e.to_string())
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let s = &s[s.find(a)? + a.len()..];
    Some(&s[..s.find(b)?])
}

async fn rival(id: String) -> Result<Value, String> {
    parse_rival(&page(format!("{RIVAL}{id}/")).await?).ok_or_else(|| tr!("page du héros changée", "hero page changed").into())
}

async fn one_legend(slug: String) -> Result<Value, String> {
    next_data(&page(format!("{EA}/{slug}")).await?).and_then(|v| parse_legend(&v)).ok_or_else(|| tr!("page de la légende changée", "legend page changed").into())
}

async fn rivals() -> Result<Value, String> {
    let html = page(RIVALS.into()).await?;
    let src = html.split("src=\"").skip(1).filter_map(|x| x.split('"').next()).find(|x| x.contains("/js/index")).ok_or(tr!("page des héros changée", "heroes page changed"))?.to_string();
    let base = src.split("/js/").next().unwrap_or_default().to_string();
    let mut v = parse_rivals(&page(src).await?, &base).ok_or(tr!("page des héros changée", "heroes page changed"))?;
    let first = v["heroes"].as_object().and_then(|h| h.keys().next().cloned()).unwrap_or_default();
    if let Ok(html) = page(format!("{RIVAL}{first}/")).await {
        for (id, card) in rival_cards(&html) {
            if v["heroes"][&id].is_object() {
                v["heroes"][&id]["card"] = json!(card);
            }
        }
    }
    Ok(v)
}

fn rival_cards(html: &str) -> Vec<(String, String)> {
    html.split("data-id=\"")
        .skip(1)
        .filter_map(|p| Some((p.split('"').next()?.to_string(), between(p, "src=\"", "\"").filter(|u| u.contains("select-card"))?.to_string())))
        .collect()
}

const RIVAL_STATS: [(&str, Tr); 15] = [
    ("DAMAGE", Tr("Dégâts", "Damage")),
    ("HEALING AMOUNT", Tr("Soin", "Healing")),
    ("HEALING OVER TIME", Tr("Soin continu", "Healing over time")),
    ("COOLDOWN", Tr("Recharge", "Cooldown")),
    ("ENERGY COST", Tr("Énergie", "Energy")),
    ("DURATION", Tr("Durée", "Duration")),
    ("ABILITY DURATION", Tr("Durée", "Duration")),
    ("RANGE", Tr("Zone", "Area")),
    ("MAXIMUM DISTANCE", Tr("Portée", "Range")),
    ("DASH DISTANCE", Tr("Ruée", "Dash")),
    ("AMMO", Tr("Munitions", "Ammo")),
    ("FIRE RATE", Tr("Cadence", "Fire rate")),
    ("CHARGES", Tr("Charges", "Charges")),
    ("BONUS HEALTH", Tr("Vie bonus", "Bonus health")),
    ("SLOW RATE", Tr("Ralentit", "Slow")),
];

fn rival_value(v: &str) -> String {
    let mut out = v.trim().to_string();
    for (a, b) in [(" damage per round", ""), (" rounds per second", tr!(" tirs/s", " shots/s")), (" strikes per second", tr!(" coups/s", " hits/s")), (" hits per second", tr!(" coups/s", " hits/s")), (" per round", ""), (" per hit", ""), ("m spherical radius", " m"), ("Infinite", tr!("Infini", "Infinite"))] {
        out = out.replace(a, b);
    }
    out
}

fn rival_stats(list: &Value) -> Vec<Value> {
    let mut out: Vec<(&str, String)> = vec![];
    for (key, label) in RIVAL_STATS {
        let found = list.as_array().into_iter().flatten().find(|s| s["label"].as_str().is_some_and(|l| l.trim() == key));
        let Some(value) = found.and_then(|s| s["value"].as_str()).map(rival_value).filter(|v| !v.is_empty() && v.chars().count() <= 18) else { continue };
        if out.len() < 5 && !out.iter().any(|x| x.0 == label.get()) {
            out.push((label.get(), value));
        }
    }
    out.into_iter().map(|(l, v)| json!([l, v])).collect()
}

pub fn parse_rival(html: &str) -> Option<Value> {
    let raw = html.split("window.__HERO_DATA__ = ").nth(1)?;
    let d = serde_json::Deserializer::from_str(raw).into_iter::<Value>().next()?.ok()?;
    let name = title_case(d["nickname"].as_str()?);
    let mut spells: Vec<Value> = vec![];
    for s in d["skills"].as_array()? {
        let (kind, text) = (s["type"].as_str().unwrap_or_default(), plain(s["description"].as_str().unwrap_or_default()));
        let label = title_case(s["name"].as_str().unwrap_or_default());
        if kind == "unused" || label.is_empty() || spells.iter().any(|x| x["name"] == label.as_str() && x["text"] == text.as_str()) {
            continue;
        }
        let key = match s["key"].as_str().unwrap_or_default() {
            "mouse-left" => tr!("clic gauche", "left click"),
            "mouse-right" => tr!("clic droit", "right click"),
            "shift" => tr!("Maj", "Shift"),
            "space" => tr!("Espace", "Space"),
            "none" => "",
            k => k,
        };
        let ult = key == "Q" && s["stats"].as_array().into_iter().flatten().any(|x| x["label"].as_str().is_some_and(|l| l.trim() == "ENERGY COST"));
        let base = if ult { tr!("Ultime", "Ultimate") } else if kind == "normal" { tr!("Attaque", "Attack") } else { tr!("Capacité", "Ability") };
        let kind = if key == "passive" { tr!("Passif", "Passive").to_string() } else if key.is_empty() { base.to_string() } else { format!("{base}, {key}") };
        spells.push(json!({"icon": s["icon"], "kind": kind, "name": label, "text": text, "stats": rival_stats(&s["stats"])}));
    }
    for t in d["teamups"].as_array().into_iter().flatten() {
        let text = t["tiers"][0]["description"].as_str().unwrap_or_default().split("Enhanced Effect").next().unwrap_or_default().trim().trim_start_matches("Base Effect:");
        if let Some(n) = t["name"].as_str().filter(|_| !text.is_empty()) {
            spells.push(json!({"icon": t["icon"], "kind": tr!("Combo d'équipe", "Team-Up"), "name": title_case(n), "text": plain(text), "stats": []}));
        }
    }
    let pic = |k: &str| html.split(['"', '\'', '(', ')']).find(|u| u.starts_with("https://") && u.contains(k)).unwrap_or_default().to_string();
    let base = |k: &str| d["variants"][0]["stats"].as_array().into_iter().flatten().find(|s| s["label"] == k).and_then(|s| s["value"].as_str()).unwrap_or_default().to_string();
    let lore = html.split("hero-intro").nth(1).and_then(|x| between(x, "<p>", "</p>")).map(|x| unescape(&plain(x))).unwrap_or_default();
    (!spells.is_empty()).then(|| json!({"name": name, "real": title_case(d["realName"].as_str().unwrap_or_default()), "role": d["jobs"][0], "lore": lore, "figure": pic("career-icon-extra"), "health": base("HEALTH"), "spells": spells}))
}

pub fn strip_tags(s: &str) -> String {
    let mut text = s.to_string();
    while let Some(a) = text.find("<svg") {
        let end = text[a..].find("</svg>").map(|e| a + e + 6).unwrap_or(text.len());
        text.replace_range(a..end, "");
    }
    let mut out = String::new();
    let mut inside = false;
    for c in text.replace("<br", " <br").chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn unescape(s: &str) -> String {
    let mut out = s.to_string();
    for (a, b) in [("&#39;", "'"), ("&#x27;", "'"), ("&quot;", "\""), ("&lt;", "<"), ("&gt;", ">"), ("&nbsp;", " "), ("&amp;", "&")] {
        out = out.replace(a, b);
    }
    out
}

fn next_data(html: &str) -> Option<Value> {
    let raw = between(html.split("id=\"__NEXT_DATA__\"").nth(1)?, ">", "</script>")?;
    let mut v: Value = serde_json::from_str(raw).ok()?;
    v.pointer_mut("/props/pageProps").map(Value::take)
}

pub fn title_case(s: &str) -> String {
    let mut up = true;
    s.chars()
        .map(|c| {
            let out = if up { c.to_uppercase().to_string() } else { c.to_lowercase().to_string() };
            up = !c.is_alphanumeric() && c != '\'';
            out
        })
        .collect()
}

pub fn parse_rivals(js: &str, base: &str) -> Option<Value> {
    let js = &js[js.find("{statistics:")?..];
    let js = js.get(12..).and_then(|x| x.find("{statistics:")).map(|end| &js[..end + 12]).unwrap_or(js);
    let mut heroes = serde_json::Map::new();
    for part in js.split("{heroId:\"").skip(1) {
        let part = &part[..part.find('}').unwrap_or(part.len())];
        let (Some(id), Some(name), Some(face)) = (part.split('"').next(), between(part, "name:\"", "\""), between(part, "avatar:\"", "\"")) else { continue };
        heroes.insert(id.into(), json!({"name": title_case(name), "image": format!("{base}/{face}")}));
    }
    let mut sets = vec![];
    for part in js.split("scope:{").skip(1) {
        let Some(rows) = between(part, "rows:[", "]").filter(|r| r.contains("heroId:")) else { continue };
        let num = |r: &str, k: &str| r.split(k).nth(1).and_then(|x| x.split([',', '}']).next()).and_then(|x| x.parse::<f64>().ok());
        let rows: Vec<Value> = rows
            .split('{')
            .skip(1)
            .filter_map(|r| Some(json!({"id": between(r, "heroId:\"", "\"")?, "role": between(r, "role:\"", "\"")?, "pick": num(r, "pickRate:")?, "win": num(r, "winRate:")?, "ban": num(r, "banRate:")})))
            .collect();
        sets.push(json!({"platform": between(part, "platform:\"", "\""), "mode": between(part, "mode:\"", "\""), "rank": between(part, "rank:\"", "\""), "rows": rows}));
    }
    let day = |k: &str| between(js, "period:{", "}").and_then(|p| between(p, k, "T")).unwrap_or_default().to_string();
    (!heroes.is_empty() && !sets.is_empty()).then(|| json!({"heroes": heroes, "sets": sets, "start": day("start:\""), "end": day("end:\"")}))
}

pub fn parse_legends(page: &Value) -> Vec<Value> {
    page["gameObjectBasePage"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| Some(json!({"slug": x["slug"].as_str()?, "name": x["name"].as_str()?, "class": x["categories"][0]["slug"].as_str()?, "image": x["image"]["ar3X4"]})))
        .collect()
}

pub fn parse_legend(page: &Value) -> Option<Value> {
    let g = &page["gameObject"];
    let (mut quote, mut line) = (String::new(), String::new());
    let (mut lore, mut facts) = (vec![], vec![]);
    for l in unescape(g["description"].as_str().unwrap_or_default()).lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(f) = l.strip_prefix("- ") {
            let f = f.replace('*', "");
            if let Some((k, v)) = f.split_once(':').map(|(k, v)| (k.trim(), v.trim())).filter(|(k, v)| !v.is_empty() && !k.starts_with("Class") && !k.starts_with("Capacité")) {
                facts.push(json!([k, v]));
            }
        } else if !l.starts_with("**Class") {
            let clean = l.trim_matches(|c: char| "*#\"«» \u{a0}".contains(c)).to_string();
            if quote.is_empty() {
                quote = clean;
            } else if line.is_empty() {
                line = clean;
            } else {
                lore.push(l.replace('*', ""));
            }
        }
    }
    let spells: Vec<Value> = g["properties"]
        .as_array()?
        .iter()
        .filter_map(|p| {
            let raw = p["description"].as_str()?;
            let (head, text) = raw.split_once(':').filter(|x| x.0.starts_with("CAPACIT") || x.0.ends_with(" ABILITY")).unwrap_or(("", raw));
            let kind = [("TACTI", tr!("Tactique", "Tactical")), ("PASSIVE", tr!("Passif", "Passive")), ("ULTIM", tr!("Ultime", "Ultimate"))].iter().find(|k| head.contains(k.0)).map(|k| k.1).unwrap_or(tr!("Capacité", "Ability"));
            Some(json!({"icon": p["iconUrl"], "kind": kind, "name": p["name"].as_str()?.trim(), "text": unescape(&plain(text)), "stats": []}))
        })
        .collect();
    let class = g["categories"][0]["slug"].as_str().unwrap_or_default();
    Some(json!({"name": g["name"].as_str()?, "class": class, "quote": quote, "line": line, "lore": lore.join("\n\n"), "facts": facts, "figure": g["image"]["ar16X9"], "spells": spells})).filter(|_| !spells.is_empty())
}

pub fn effect(s: &str) -> String {
    let parts: Vec<&str> = s.split('%').collect();
    let mut out = String::new();
    for (i, p) in parts.iter().enumerate() {
        if p.starts_with("i:") {
            continue;
        }
        if i > 0 && !parts[i - 1].starts_with("i:") {
            out.push('%');
        }
        out.push_str(p);
    }
    short(plain(&out).replace(".?", "."), 120)
}

fn short(s: String, n: usize) -> String {
    if s.chars().count() > n {
        s.chars().take(n).collect::<String>().trim_end().to_string() + "…"
    } else {
        s
    }
}

fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '<' | '[' => depth += 1,
            '>' | ']' => {
                depth -= 1;
                if depth == 0 {
                    out.push(' ');
                }
            }
            _ if depth <= 0 => out.push(c),
            _ => {}
        }
    }
    out.replace("'''", "").split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn legends() -> Result<Value, String> {
    let mut out: Vec<Value> = vec![];
    let pages: Vec<_> = (1..=4).map(|n| tokio::spawn(page(format!("{EA}?page={n}")))).collect();
    for p in pages {
        let Some(v) = next_data(&p.await.map_err(|e| e.to_string())??) else { break };
        let got = parse_legends(&v);
        let total = v["gameObjectBasePage"]["totalItems"].as_u64().unwrap_or(0) as usize;
        let more = !got.is_empty();
        for x in got {
            if !out.iter().any(|y| y["slug"] == x["slug"]) {
                out.push(x);
            }
        }
        if !more || out.len() >= total {
            break;
        }
    }
    if out.is_empty() {
        return Err(tr!("page des légendes changée", "legends page changed").into());
    }
    Ok(json!(out))
}

pub fn field(wiki: &str, key: &str) -> String {
    let raw = wiki.lines().filter_map(|l| l.trim().strip_prefix('|')?.split_once('=')).find(|x| x.0.trim() == key).map(|x| x.1.trim()).unwrap_or_default();
    if let Some(levels) = between(raw, "{{Level0123|", "}}").filter(|_| raw.starts_with("{{")) {
        let l: Vec<&str> = levels.split('|').collect();
        return tf!("{} à {}", "{} to {}", l[0], l[l.len() - 1]);
    }
    let end = raw.find(['<', '{', '[', '(']).unwrap_or(raw.len());
    raw[..end].trim().to_string()
}

async fn weapons() -> Result<Value, String> {
    let mut out: HashMap<String, Value> = HashMap::new();
    let mut next = String::new();
    for _ in 0..6 {
        let v = json_now(format!("{APEX}&action=query&generator=embeddedin&geititle=Template:Infobox-Weapon&geilimit=100&geinamespace=0&prop=revisions&rvprop=content&rvslots=main&rvsection=0{next}")).await?;
        for p in v["query"]["pages"].as_array().into_iter().flatten() {
            let name = p["title"].as_str().unwrap_or_default().to_string();
            if name.is_empty() || name.contains(['/', '(']) {
                continue;
            }
            let e = out.entry(name.clone()).or_insert_with(|| json!({"name": name}));
            if let Some(w) = p["revisions"][0]["slots"]["main"]["content"].as_str() {
                for (k, f) in [("type", "type"), ("body", "damageBody"), ("head", "damageHead"), ("rate", "rateOfFire"), ("mag", "magazineSize"), ("ammo", "ammoType"), ("legs", "damageLegs"), ("dps", "dps"), ("quick", "tacReload"), ("full", "fullReload")] {
                    e[k] = json!(field(w, f));
                }
            }
        }
        let Some(c) = v["continue"].as_object() else { break };
        next = c.iter().map(|(k, x)| format!("&{k}={}", x.as_str().unwrap_or_default().replace('|', "%7C"))).collect();
    }
    let mut list: Vec<Value> = out.into_values().filter(|x| x["type"].as_str().is_some_and(|t| !t.is_empty()) && x["body"].as_str().is_some_and(|t| !t.is_empty())).collect();
    if list.is_empty() {
        return Err(tr!("page des armes changée", "weapons page changed").into());
    }
    for part in list.chunks_mut(50) {
        let titles: Vec<String> = part.iter().map(|x| format!("File:{}.png", x["name"].as_str().unwrap_or_default())).collect();
        let Ok(v) = json_now(format!("{WIKI}{}", titles.join("%7C").replace(' ', "%20"))).await else { break };
        gun_images(part, &v);
    }
    Ok(json!(list))
}

fn gun_images(guns: &mut [Value], v: &Value) {
    for p in v["query"]["pages"].as_array().into_iter().flatten() {
        let name = p["title"].as_str().and_then(|t| between(t, "File:", ".png")).unwrap_or_default();
        if let (Some(g), Some(u)) = (guns.iter_mut().find(|g| g["name"] == name), p["imageinfo"][0]["thumburl"].as_str()) {
            g["image"] = json!(u);
            g["big"] = p["imageinfo"][0]["url"].clone();
        }
    }
}

pub struct News {
    pub title: String,
    pub text: String,
    pub image: String,
    pub link: String,
    pub at: i64,
}

pub fn news(v: &Value, app: u32) -> Vec<News> {
    v["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let post = &e["announcement_body"];
            let body = post["body"].as_str().unwrap_or_default();
            let more: Value = serde_json::from_str(e["jsondata"].as_str().unwrap_or_default()).unwrap_or_default();
            let local = |k: &str| more[k][2].as_str().or(more[k][0].as_str()).filter(|x| !x.is_empty()).map(String::from);
            let clan = post["clanid"].as_i64().map(|i| i.to_string()).or_else(|| post["clanid"].as_str().map(String::from)).unwrap_or_default();
            let inside = || {
                let at = body.find("CLAN_IMAGE}/").map(|i| i + 12).or_else(|| body.find("CLAN_LOC_IMAGE}/").map(|i| i + 16))?;
                let end = body[at..].find(['"', '[', ' '])?;
                Some(format!("{STEAM_IMG}{}", &body[at..at + end]))
            };
            let image = local("localized_capsule_image").or_else(|| local("localized_title_image")).map(|i| format!("{STEAM_IMG}{clan}/{i}")).or_else(inside).unwrap_or_else(|| banner(app));
            let text = short(local("localized_summary").or_else(|| local("localized_subtitle")).unwrap_or_else(|| strip(body)), 120);
            let title = e["event_name"].as_str()?.trim().to_string();
            (!title.is_empty()).then(|| News { title, text, image, link: format!("https://store.steampowered.com/news/app/{app}/view/{}", e["gid"].as_str().unwrap_or_default()), at: e["rtime32_start_time"].as_i64().unwrap_or(0) * 1000 })
        })
        .collect()
}

fn strip(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(i) = rest.find('[') {
        out.push_str(&rest[..i]);
        out.push(' ');
        let tag = &rest[i..];
        let end = if tag.starts_with("[img]") { tag.find("[/img]").map(|e| e + 6) } else { tag.find(']').map(|e| e + 1) };
        rest = &tag[end.unwrap_or(tag.len())..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tft_home_ranks_comps_and_items() {
        let mut d = crate::tft_api::TftData { set: "19".into(), ..Default::default() };
        d.units.insert("A".into(), crate::tft_api::Asset { name: "Ashe".into(), icon: "a.png".into(), cost: 2 });
        d.items.insert("I".into(), crate::tft_api::Asset { name: "Lame".into(), icon: "i.png".into(), cost: 0 });
        let deck = |name: &str, top: f64, pick: f64| json!({"name": {"fr_FR": name, "en_US": name}, "stat": {"label": {"top4Rate": top, "pickRate": pick, "avgPlacement": 4.1}}, "units": [{"key": "A", "isCore": true, "items": ["I", "?"]}]});
        let v = tft_home(&[deck("x", 0.5, 0.02), deck("y", 0.6, 0.02), deck("rare", 0.9, 0.0)], &d);
        assert_eq!((v["decks"].as_array().unwrap().len(), &v["decks"][0]["name"], &v["decks"][0]["icon"], &v["decks"][0]["value"]), (2, &json!("y"), &json!("a.png"), &json!("60%")));
        assert_eq!((&v["items"][0]["name"], &v["items"][0]["value"]), (&json!("Lame"), &json!("× 3")));
    }

    #[test]
    fn rivals_page() {
        let js = r#"x={en:{statistics:{heroStats:[{period:{start:"2026-11-13T00",end:"2026-12-07T00"},scope:{platform:"pc",mode:"competitive",rank:"all"},rows:[{heroId:"a1",role:"vanguard",pickRate:4.5,winRate:53.9,banRate:.24},{heroId:"b2",role:"duelist",pickRate:1,winRate:null}]},{scope:{platform:"pc",mode:"quick",rank:"all"},rows:[{lineupId:"0-3-3",pickRate:.9}]}]},ui:{heroes:[{heroId:"a1",name:"STAR-LORD",avatar:"data/header/2.png"}]}},jp:{statistics:{heroStats:[{scope:{platform:"pc"},rows:[{heroId:"z"}]}]}}}"#;
        let v = parse_rivals(js, "https://x/1").unwrap();
        assert_eq!(v["heroes"]["a1"], json!({"name": "Star-Lord", "image": "https://x/1/data/header/2.png"}));
        assert_eq!((v["sets"].as_array().unwrap().len(), v["sets"][0]["rows"].as_array().unwrap().len()), (1, 1));
        assert_eq!((v["sets"][0]["rows"][0]["ban"].as_f64(), v["end"].as_str()), (Some(0.24), Some("2026-12-07")));
        assert!(parse_rivals("rien", "").is_none());
    }

    #[test]
    fn apex_wiki() {
        let i = "| damageHead = 23 <small>(1.75×)</small>\n| magazineSize = {{Level0123|21|23|28|31}}\n| type = Assault rifle";
        assert_eq!((field(i, "damageHead").as_str(), field(i, "magazineSize").as_str(), field(i, "type").as_str(), field(i, "dps").as_str()), ("23", "21 à 31", "Assault rifle", ""));
    }

    #[test]
    fn apex_images() {
        let mut g = vec![json!({"name": "R-99 SMG"}), json!({"name": "P2020"})];
        gun_images(&mut g, &json!({"query": {"pages": [{"title": "File:R-99 SMG.png", "imageinfo": [{"thumburl": "u"}]}, {"title": "File:P2020.png", "missing": true}]}}));
        assert_eq!((g[0]["image"].as_str(), g[1]["image"].as_str()), (Some("u"), None));
    }

    #[test]
    fn apex_legend() {
        let html = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"gameObjectBasePage":{"items":[{"slug":"axle","name":"Axle","categories":[{"slug":"skirmisher"}],"image":{"ar3X4":"i"}}]}}}}</script>"#;
        assert_eq!(parse_legends(&next_data(html).unwrap()), vec![json!({"slug": "axle", "name": "Axle", "class": "skirmisher", "image": "i"})]);
        let v = json!({"gameObject": {"name": "Seer", "categories": [{"slug": "recon"}], "image": {"ar16X9": "f"}, "description": "\n\"S&#39;ils vous fixent.\"\n*Artiste*\n\n**Classe\u{a0}: Reconnaissance**\n\nObi est né.\n\n- **Âge**: 27\n- **Classe**: Reconnaissance\n- **Capacité ultime**: Exposition", "properties": [{"name": "Exposition", "description": "CAPACITÉ ULTIME\u{a0}: \r\nCrée une sphère.", "iconUrl": "u"}, {"name": "Élan", "description": "Cours.", "iconUrl": null}]}});
        let l = parse_legend(&v).unwrap();
        assert_eq!((l["quote"].as_str(), l["line"].as_str(), l["lore"].as_str()), (Some("S'ils vous fixent."), Some("Artiste"), Some("Obi est né.")));
        assert_eq!(l["facts"], json!([["Âge", "27"]]));
        assert_eq!((l["spells"][0]["kind"].as_str(), l["spells"][0]["text"].as_str(), l["spells"][1]["kind"].as_str()), (Some("Ultime"), Some("Crée une sphère."), Some("Capacité")));
    }

    #[test]
    fn rival_fiche() {
        let html = r#"<img src="https://x/career-icon-extra_1.png"><div class="hero-intro"><p>Frank&#39;s war</p></div><li data-id="a1"><img src="https://x/select-card_9.png"></li><script>window.__HERO_DATA__ = {"nickname":"THE PUNISHER","realName":"FRANK CASTLE","jobs":["duelist"],"variants":[{"stats":[{"label":"HEALTH","value":"300"}]}],"skills":[{"type":"ability","name":"FINAL","key":"Q","icon":"i","description":"Boom","stats":[{"label":"ENERGY COST","value":"3400"},{"label":"DAMAGE","value":"8 damage per round"}]},{"type":"ability","name":"FINAL","key":"Q","icon":"i","description":"Boom","stats":[]},{"type":"unused","name":"X","key":"C","description":"d","stats":[]}],"teamups":[{"name":"HUNT","icon":"t","tiers":[{"description":"Base Effect: Pierce.\nEnhanced Effect: More."}]}]};window.b={};</script>"#;
        let v = parse_rival(html).unwrap();
        assert_eq!((v["name"].as_str(), v["health"].as_str(), v["figure"].as_str(), v["lore"].as_str()), (Some("The Punisher"), Some("300"), Some("https://x/career-icon-extra_1.png"), Some("Frank's war")));
        assert_eq!((v["spells"].as_array().unwrap().len(), v["spells"][0]["kind"].as_str(), v["spells"][1]["text"].as_str()), (2, Some("Ultime, Q"), Some("Pierce.")));
        assert_eq!(v["spells"][0]["stats"], json!([["Dégâts", "8"], ["Énergie", "3400"]]));
        assert_eq!(rival_cards(html), vec![("a1".to_string(), "https://x/select-card_9.png".to_string())]);
        assert!(parse_rival("rien").is_none());
    }

    #[test]
    fn tft_effect() {
        assert_eq!(effect("%i:scaleAD% +10 % dégâts<br><br>Gagne 5 % de mana"), "+10 % dégâts Gagne 5 % de mana");
        assert_eq!(effect(&"a".repeat(200)).chars().count(), 121);
    }

    #[test]
    fn steam_news() {
        let v = json!({"events": [{"gid": "5", "event_name": " Mise à jour ", "rtime32_start_time": 10, "jsondata": "{\"localized_subtitle\":[\"en\",null,\"fr\"]}", "announcement_body": {"clanid": "7", "body": "[p][img src=\"{STEAM_CLAN_IMAGE}/7/a.png\"][/img]Salut[/p]"}},
            {"gid": "6", "event_name": "B", "jsondata": "", "announcement_body": {"clanid": "7", "body": "[img]{STEAM_CLAN_LOC_IMAGE}/7/b.jpg[/img] [b]Oui[/b] non"}}]});
        let n = news(&v, 730);
        assert_eq!((n[0].title.as_str(), n[0].text.as_str(), n[0].image.as_str(), n[0].at), ("Mise à jour", "fr", "https://clan.fastly.steamstatic.com/images/7/a.png", 10_000));
        assert_eq!((n[1].text.as_str(), n[1].image.as_str()), ("Oui non", "https://clan.fastly.steamstatic.com/images/7/b.jpg"));
    }
}
