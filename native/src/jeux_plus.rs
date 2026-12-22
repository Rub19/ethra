use crate::net::{cached, json_now, net};
use serde_json::{json, Value};
use std::collections::HashMap;

const RIVALS: &str = "https://www.marvelrivals.com/heroes_data/";
const APEX: &str = "https://apexlegends.fandom.com/api.php?format=json&formatversion=2";
const STEAM_IMG: &str = "https://clan.fastly.steamstatic.com/images/";

pub fn steam_app(game: &str) -> Option<u32> {
    match game {
        "deadlock" => Some(1_422_450),
        "cs2" => Some(730),
        "apex" => Some(1_172_470),
        "rivals" => Some(2_767_030),
        _ => None,
    }
}

pub fn banner(app: u32) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app}/library_hero.jpg")
}

pub async fn load(what: &str) -> Result<Value, String> {
    let key = format!("json:plus:{what}");
    match what {
        "rivals" => cached(&key, rivals()).await,
        "tft-objets" => {
            let (r, d) = (crate::opgg::call("tft_list_item_combinations", json!({"lang": "fr_FR"})).await?, crate::tft_api::tft_data().await?);
            Ok(r["data"].as_array().into_iter().flatten().map(|x| json!({"name": x["name"], "kind": x["category"], "desc": x["desc"], "parts": x["composition"], "image": x["apiName"].as_str().and_then(|k| d.items.get(k)).map(|i| i.icon.clone())})).collect())
        }
        "tft-augments" => {
            let r = crate::opgg::call("tft_list_augments", json!({"lang": "fr_FR"})).await?;
            Ok(r["rows"].as_array().into_iter().flatten().map(|x| json!({"desc": x[1], "name": x[2], "kind": x[3], "image": x[4]})).collect())
        }
        "legendes" => cached(&key, legends()).await,
        _ => cached(&key, weapons()).await,
    }
}

async fn page(url: String) -> Result<String, String> {
    let r = net().http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    r.text().await.map_err(|e| e.to_string())
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let s = &s[s.find(a)? + a.len()..];
    Some(&s[..s.find(b)?])
}

async fn rivals() -> Result<Value, String> {
    let html = page(RIVALS.into()).await?;
    let src = html.split("src=\"").skip(1).filter_map(|x| x.split('"').next()).find(|x| x.contains("/js/index")).ok_or("page des héros changée")?.to_string();
    let base = src.split("/js/").next().unwrap_or_default().to_string();
    parse_rivals(&page(src).await?, &base).ok_or_else(|| "page des héros changée".into())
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

pub fn parse_legends(wiki: &str) -> Vec<(String, String, String)> {
    let mut out = vec![];
    for part in wiki.split("=== [[File:").skip(1) {
        let class = part.split(" Class").next().unwrap_or_default();
        let Some(list) = part.split("<gallery").nth(1).and_then(|x| between(x, ">", "</gallery>")) else { continue };
        for l in list.lines() {
            let Some((_, rest)) = l.split_once('|') else { continue };
            let Some(link) = between(rest, "[[", "]]") else { continue };
            let line = plain(rest.rsplit("]]").next().unwrap_or_default());
            out.push((class.to_string(), link.split('|').next().unwrap_or(link).trim().to_string(), line));
        }
    }
    out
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
    let v = json_now(format!("{APEX}&action=parse&page=Legend&prop=wikitext")).await?;
    let list = parse_legends(v["parse"]["wikitext"].as_str().unwrap_or_default());
    if list.is_empty() {
        return Err("page des légendes changée".into());
    }
    Ok(list.into_iter().map(|(class, name, line)| json!({"class": class, "name": name, "line": line})).collect())
}

pub fn field(wiki: &str, key: &str) -> String {
    let raw = wiki.lines().filter_map(|l| l.trim().strip_prefix('|')?.split_once('=')).find(|x| x.0.trim() == key).map(|x| x.1.trim()).unwrap_or_default();
    if let Some(levels) = between(raw, "{{Level0123|", "}}").filter(|_| raw.starts_with("{{")) {
        let l: Vec<&str> = levels.split('|').collect();
        return format!("{} à {}", l[0], l[l.len() - 1]);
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
                for (k, f) in [("type", "type"), ("body", "damageBody"), ("head", "damageHead"), ("rate", "rateOfFire"), ("mag", "magazineSize"), ("ammo", "ammoType")] {
                    e[k] = json!(field(w, f));
                }
            }
        }
        let Some(c) = v["continue"].as_object() else { break };
        next = c.iter().map(|(k, x)| format!("&{k}={}", x.as_str().unwrap_or_default().replace('|', "%7C"))).collect();
    }
    let list: Vec<Value> = out.into_values().filter(|x| x["type"].as_str().is_some_and(|t| !t.is_empty()) && x["body"].as_str().is_some_and(|t| !t.is_empty())).collect();
    if list.is_empty() {
        return Err("page des armes changée".into());
    }
    Ok(json!(list))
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
        let w = "=== [[File:Assault Class.svg|25px]] Assault ===\n<gallery widths=\"200\">\nFile:Fuse Legend Card.png|link=Fuse|<big>'''[[Fuse]]'''</big><br>Bombastic Expert\nFile:Revenant Reborn Legend Card.png|<big>[[Revenant|'''Revenant''']]</big> Synthetic Nightmare  \n</gallery>";
        let l = parse_legends(w);
        assert_eq!((l.len(), l[0].0.as_str(), l[0].1.as_str(), l[0].2.as_str()), (2, "Assault", "Fuse", "Bombastic Expert"));
        assert_eq!((l[1].1.as_str(), l[1].2.as_str()), ("Revenant", "Synthetic Nightmare"));
        let i = "| damageHead = 23 <small>(1.75×)</small>\n| magazineSize = {{Level0123|21|23|28|31}}\n| type = Assault rifle";
        assert_eq!((field(i, "damageHead").as_str(), field(i, "magazineSize").as_str(), field(i, "type").as_str(), field(i, "dps").as_str()), ("23", "21 à 31", "Assault rifle", ""));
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
