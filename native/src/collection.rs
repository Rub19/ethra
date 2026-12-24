use crate::lang::Tr;
use crate::net::{disk_json, get, json_url};
use crate::{ms, on_ui, opt, spawn, ss, App, CollCard, CollChroma, CollCount, CollData, CollGroup};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;
use slint::Color;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

const CDG: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/";
const CAP: usize = 240;
const SKINS: &str = "/lol-inventory/v2/inventory/CHAMPION_SKIN";
const WARDS: &str = "/lol-inventory/v2/inventory/WARD_SKIN";
const SHOP: &str = "/lol-catalog/v1/items/CHAMPION_SKIN";
const RARITIES: [(&str, Tr, u32); 8] = [
    ("kTranscendent", Tr("Transcendant", "Transcendent"), 0xc9a7ff),
    ("kExalted", Tr("Exalté", "Exalted"), 0xffd36e),
    ("kUltimate", Tr("Ultime", "Ultimate"), 0xff9c3a),
    ("kMythic", Tr("Mythique", "Mythic"), 0xd36bff),
    ("kLegendary", Tr("Légendaire", "Legendary"), 0xff5468),
    ("kEpic", Tr("Épique", "Epic"), 0x3fd0e0),
    ("kRare", Tr("Rare", "Rare"), 0x6aa8ff),
    ("kNoRarity", Tr("Standard", "Standard"), 0x9a918a),
];

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub id: i64,
    pub champ: i64,
    pub name: String,
    pub rarity: String,
    pub lines: Vec<i64>,
    pub pic: String,
    pub wide: String,
    pub sub: String,
    pub chromas: Vec<(i64, String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub skins: Vec<Item>,
    pub wards: Vec<Item>,
    pub lines: HashMap<i64, String>,
    pub champs: HashMap<i64, String>,
}

#[derive(Clone, Debug)]
pub struct St {
    pub cat: std::sync::Arc<Catalog>,
    pub owned: HashMap<i64, i64>,
    pub owned_wards: HashMap<i64, i64>,
    pub shop: HashMap<i64, (i64, i64)>,
    pub wards: bool,
    pub own: u8,
    pub q: String,
    pub rarity: String,
    pub champ: i64,
    pub line: i64,
    pub group: String,
    pub sort: String,
    pub size: i32,
    pub shown: Vec<usize>,
    pub open: Option<usize>,
}

impl St {
    fn new(cat: std::sync::Arc<Catalog>) -> St {
        St { cat, owned: HashMap::new(), owned_wards: HashMap::new(), shop: HashMap::new(), wards: false, own: 0, q: String::new(), rarity: String::new(), champ: 0, line: 0, group: "year".into(), sort: "date".into(), size: 1, shown: vec![], open: None }
    }
    fn items(&self) -> &[Item] {
        if self.wards {
            &self.cat.wards
        } else {
            &self.cat.skins
        }
    }
    fn bought(&self, id: i64) -> Option<i64> {
        if self.wards {
            self.owned_wards.get(&id).copied()
        } else {
            self.owned.get(&id).copied()
        }
    }
}

static ST: Mutex<Option<St>> = Mutex::new(None);

pub fn forget() {
    *ST.lock().unwrap() = None;
}

pub fn cd(path: &str) -> String {
    match path.strip_prefix("/lol-game-data/assets/") {
        Some(r) => format!("{CDG}default/{}", r.to_lowercase()),
        None => String::new(),
    }
}

pub fn date(s: &str) -> i64 {
    s.get(..8).and_then(|d| d.parse().ok()).unwrap_or(0)
}

pub fn day(d: i64, year: bool) -> String {
    if d == 0 {
        return String::new();
    }
    let m = crate::text::SHORT.get(((d / 100 % 100) - 1).clamp(0, 11) as usize).map(|m| m.get()).unwrap_or("");
    if year {
        tf!("{} {m} {}", "{m} {}, {}", d % 100, d / 10000)
    } else {
        tf!("{} {m}", "{m} {}", d % 100)
    }
}

fn rarity(k: &str) -> (&'static str, Color) {
    let r = RARITIES.iter().find(|r| r.0 == k).unwrap_or(&RARITIES[7]);
    (r.1.get(), Color::from_argb_encoded(0xff000000 | r.2))
}

#[derive(Deserialize)]
struct Line {
    id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chroma {
    id: Option<i64>,
    name: Option<String>,
    chroma_path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Skin {
    id: Option<i64>,
    is_base: Option<bool>,
    name: Option<String>,
    rarity: Option<String>,
    skin_lines: Option<Vec<Line>>,
    load_screen_path: Option<String>,
    splash_path: Option<String>,
    description: Option<String>,
    chromas: Option<Vec<Chroma>>,
}

const FRESH: u64 = 6 * 3600;
const STALE: u64 = 14 * 86400;

pub fn rows<T: DeserializeOwned>(b: &[u8]) -> Result<Vec<T>, String> {
    serde_json::from_slice::<Vec<T>>(b).or_else(|_| serde_json::from_slice::<BTreeMap<String, T>>(b).map(|m| m.into_values().collect())).map_err(|e| e.to_string())
}

async fn fetch_rows<T: DeserializeOwned + Send + 'static>(url: String) -> Result<Vec<T>, String> {
    let res = crate::net::net().http.get(&url).send().await.map_err(|e| e.to_string())?;
    let status = res.status();
    if !status.is_success() {
        return Err(status.to_string());
    }
    let b = res.bytes().await.map_err(|e| e.to_string())?;
    let work = tokio::task::spawn_blocking(move || {
        let list = rows::<T>(&b)?;
        let path = crate::images::disk(&format!("json:{url}"));
        let _ = path.parent().map(std::fs::create_dir_all);
        let tmp = path.with_extension(format!("tmp{:?}", std::thread::current().id()));
        if std::fs::write(&tmp, &b).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
        Ok::<Vec<T>, String>(list)
    });
    work.await.map_err(|e| e.to_string())?
}

pub async fn light<T: DeserializeOwned + Send + 'static>(url: &str, renew: bool) -> Result<Vec<T>, String> {
    let url = url.to_string();
    let path = crate::images::disk(&format!("json:{url}"));
    let read = move || {
        let age = std::fs::metadata(&path).ok()?.modified().ok()?.elapsed().unwrap_or_default().as_secs();
        Some((age, rows::<T>(&std::fs::read(&path).ok()?).ok()?))
    };
    match tokio::task::spawn_blocking(read).await.ok().flatten() {
        Some((age, list)) if !renew && age < STALE => {
            if age >= FRESH {
                tokio::spawn(fetch_rows::<T>(url));
            }
            Ok(list)
        }
        old => fetch_rows(url).await.or_else(|e| old.map(|x| x.1).ok_or(e)),
    }
}

fn parse_skins(list: Vec<Skin>) -> Vec<Item> {
    let path = |p: Option<String>| cd(&p.unwrap_or_default());
    let mut out: Vec<Item> = list
        .into_iter()
        .filter(|s| !s.is_base.unwrap_or(true))
        .filter(|s| !(s.skin_lines.is_none() && s.name.as_deref().unwrap_or("").to_lowercase().contains("classic")))
        .map(|s| {
            let id = s.id.unwrap_or(0);
            Item {
                id,
                champ: id / 1000,
                name: s.name.unwrap_or_default().trim().to_string(),
                rarity: s.rarity.unwrap_or_else(|| "kNoRarity".into()),
                lines: s.skin_lines.into_iter().flatten().filter_map(|l| l.id).collect(),
                pic: path(s.load_screen_path),
                wide: path(s.splash_path),
                sub: s.description.unwrap_or_default(),
                chromas: s.chromas.into_iter().flatten().filter_map(|c| Some((c.id?, c.name.unwrap_or_default().trim().to_string(), path(c.chroma_path)))).collect(),
            }
        })
        .collect();
    out.sort_by_key(|s| s.id);
    out
}

fn parse_wards(v: &Value) -> Vec<Item> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|w| w["id"].as_i64().unwrap_or(0) > 0)
        .map(|w| {
            let pic = cd(w["wardImagePath"].as_str().unwrap_or(""));
            Item { id: w["id"].as_i64().unwrap_or(0), name: w["name"].as_str().unwrap_or("").trim().to_string(), rarity: "kNoRarity".into(), wide: pic.clone(), pic, sub: w["description"].as_str().unwrap_or("").to_string(), ..Default::default() }
        })
        .collect()
}

pub fn shop(v: &Value) -> HashMap<i64, (i64, i64)> {
    use chrono::TimeZone;
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let rp = x["prices"].as_array().into_iter().flatten().find(|p| p["currency"] == "RP").and_then(|p| p["cost"].as_i64()).unwrap_or(0);
            let rel = match &x["releaseDate"] {
                Value::Number(n) => n.as_i64().and_then(|ms| chrono::Utc.timestamp_millis_opt(ms).single()).map(|d| d.format("%Y%m%d").to_string().parse().unwrap_or(0)).unwrap_or(0),
                Value::String(t) => date(&t.replace('-', "")),
                _ => 0,
            };
            Some((x["itemId"].as_i64()?, (rp, if rel > 20000101 { rel } else { 0 })))
        })
        .collect()
}

fn owned(v: &Value) -> HashMap<i64, i64> {
    v.as_array().into_iter().flatten().filter(|x| x["owned"].as_bool().unwrap_or(false)).filter_map(|x| Some((x["itemId"].as_i64()?, date(x["purchaseDate"].as_str().unwrap_or(""))))).collect()
}

pub async fn catalog() -> Result<std::sync::Arc<Catalog>, String> {
    static KEPT: [tokio::sync::Mutex<Option<(String, std::sync::Arc<Catalog>)>>; 2] = [const { tokio::sync::Mutex::const_new(None) }; 2];
    let mut kept = KEPT[crate::lang::en() as usize].lock().await;
    let d = crate::lol::ddragon().await?;
    if let Some((_, c)) = kept.as_ref().filter(|x| x.0 == d.v) {
        return Ok(c.clone());
    }
    let f = |x: &str| format!("{CDG}{}/v1/{x}.json", crate::lang::cdragon());
    let (us, uw, ul) = (f("skins"), f("ward-skins"), f("skinlines"));
    let renew = kept.is_some();
    let get = |u: &str| {
        let u = u.to_string();
        async move {
            match renew {
                true => match crate::net::json_now(u.clone()).await {
                    Err(_) => json_url(&u).await,
                    ok => ok,
                },
                false => json_url(&u).await,
            }
        }
    };
    let (s, w, l) = tokio::join!(light::<Skin>(&us, renew), get(&uw), get(&ul));
    let lines = l.unwrap_or(Value::Null).as_array().into_iter().flatten().filter_map(|x| Some((x["id"].as_i64()?, x["name"].as_str()?.to_string()))).filter(|x| !x.1.is_empty()).collect();
    let c = std::sync::Arc::new(Catalog { skins: parse_skins(s?), wards: parse_wards(&w.unwrap_or(Value::Null)), lines, champs: d.champs.iter().map(|(id, c)| (*id, c.name.clone())).collect() });
    *kept = Some((d.v.clone(), c.clone()));
    Ok(c)
}

pub fn open(a: &mut App) {
    a.data().set_coll(CollData { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let kept = disk_json(&format!("lcu:{SKINS}"));
        let known = kept.is_some();
        if let Some(skins) = kept {
            let r = catalog().await.map(|c| (c, owned(&skins), owned(&disk_json(&format!("lcu:{WARDS}")).unwrap_or(Value::Null)), shop(&disk_json(&format!("lcu:{SHOP}")).unwrap_or(Value::Null))));
            show(gen, r);
        }
        let r: Result<_, String> = async {
            let (cat, skins, wards, store) = tokio::join!(catalog(), get(SKINS), get(WARDS), get(SHOP));
            Ok((cat?, owned(&skins?), owned(&wards.unwrap_or(Value::Null)), shop(&store.unwrap_or(Value::Null))))
        }
        .await;
        if r.is_ok() || !known {
            show(gen, r);
        }
    });
}

type Owned = HashMap<i64, i64>;

fn show(gen: u64, r: Result<(std::sync::Arc<Catalog>, Owned, Owned, HashMap<i64, (i64, i64)>), String>) {
    {
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match r {
                Ok((cat, o, ow, sh)) => {
                    let mut g = ST.lock().unwrap();
                    let st = g.get_or_insert_with(|| St::new(cat.clone()));
                    if !a.data().get_coll().loading && st.owned == o && st.owned_wards == ow && st.shop == sh {
                        return;
                    }
                    st.cat = cat;
                    st.owned = o;
                    st.owned_wards = ow;
                    st.shop = sh;
                    st.open = None;
                    a.data().set_coll(view(st));
                }
                Err(e) => {
                    let closed = e.contains("LCU_CLOSED") || e.contains("404");
                    a.data().set_coll(CollData { error: ss(if closed { tr!("Ouvre League une première fois. Kairo garde ensuite ta collection, même client fermé.", "Open League once. Kairo then keeps your collection, even with the client closed.").to_string() } else { crate::text::friendly_error(&e) }), ..Default::default() });
                }
            }
        });
    }
}

pub async fn champ_skins(champ: i64) -> Option<(Vec<Item>, HashMap<i64, i64>, bool)> {
    let cat = catalog().await.ok()?;
    let kept = tokio::task::spawn_blocking(|| disk_json(&format!("lcu:{SKINS}"))).await.ok().flatten();
    let known = kept.is_some();
    Some((cat.skins.iter().filter(|s| s.champ == champ).cloned().collect(), kept.map(|k| owned(&k)).unwrap_or_default(), known))
}

pub fn skin_cards(list: &[Item], have: &HashMap<i64, i64>, filter: &str) -> Vec<CollCard> {
    let mut l: Vec<&Item> = list.iter().filter(|s| filter == "all" || have.contains_key(&s.id) == (filter == "yes")).collect();
    l.sort_by_key(|s| (!have.contains_key(&s.id), std::cmp::Reverse(s.id)));
    l.iter().map(|s| {
        let (label, color) = rarity(&s.rarity);
        let mine = have.contains_key(&s.id);
        CollCard { title: ss(&s.name), sub: ss(if mine { tf!("Possédé, {}", "Owned, {}", label.to_lowercase()) } else { label.to_string() }), pic: ss(&s.pic), gem: color, gem_on: true, idx: 0, owned: mine || have.is_empty() }
    }).collect()
}

pub async fn refresh() {
    let _ = tokio::join!(get(SKINS), get(WARDS), get(SHOP), catalog());
    on_ui(|a| {
        if a.page() == "collection" {
            open(a);
        }
    });
}

fn group_key(st: &St, it: &Item) -> (String, String) {
    let bought = st.bought(it.id).unwrap_or(0);
    match st.group.as_str() {
        "year" => {
            if bought > 0 {
                (format!("{:04}", 9999 - bought / 10000), (bought / 10000).to_string())
            } else {
                ("9999".into(), tr!("Date inconnue", "Unknown date").into())
            }
        }
        "rarity" => {
            let i = RARITIES.iter().position(|r| r.0 == it.rarity).unwrap_or(7);
            (i.to_string(), RARITIES[i].1.into())
        }
        "champ" => {
            let n = st.cat.champs.get(&it.champ).cloned().unwrap_or_default();
            (crate::text::fold(&n), n)
        }
        "line" => match it.lines.first().and_then(|l| st.cat.lines.get(l)) {
            Some(n) => (crate::text::fold(n), n.clone()),
            None => ("~".into(), tr!("Sans gamme", "No set").into()),
        },
        _ => (String::new(), String::new()),
    }
}

pub fn filtered(st: &St) -> Vec<usize> {
    let q = crate::text::fold(&st.q);
    let mut idx: Vec<usize> = st
        .items()
        .iter()
        .enumerate()
        .filter(|(_, it)| match st.own {
            0 => st.bought(it.id).is_some(),
            1 => st.bought(it.id).is_none(),
            _ => true,
        })
        .filter(|(_, it)| st.wards || st.rarity.is_empty() || it.rarity == st.rarity)
        .filter(|(_, it)| st.wards || st.champ == 0 || it.champ == st.champ)
        .filter(|(_, it)| st.wards || st.line == 0 || it.lines.contains(&st.line))
        .filter(|(_, it)| q.is_empty() || crate::text::fold(&it.name).contains(&q))
        .map(|(i, _)| i)
        .collect();
    let items = st.items();
    let champ = |i: usize| st.cat.champs.get(&items[i].champ).map(|n| crate::text::fold(n)).unwrap_or_default();
    match st.sort.as_str() {
        "name" => idx.sort_by_key(|&i| crate::text::fold(&items[i].name)),
        "rarity" => idx.sort_by_key(|&i| (RARITIES.iter().position(|r| r.0 == items[i].rarity).unwrap_or(7), champ(i))),
        _ => idx.sort_by_key(|&i| (std::cmp::Reverse(st.bought(items[i].id).unwrap_or(0)), champ(i), items[i].id)),
    }
    idx
}

fn card(st: &St, i: usize, pos: usize, wide: bool) -> CollCard {
    let it = &st.items()[i];
    let (_, color) = rarity(&it.rarity);
    let bought = st.bought(it.id).unwrap_or(0);
    let sub = if bought > 0 {
        day(bought, wide || st.group != "year")
    } else if st.wards {
        it.sub.clone()
    } else {
        st.cat.champs.get(&it.champ).cloned().unwrap_or_default()
    };
    CollCard { title: ss(&it.name), sub: ss(sub), pic: ss(if wide { &it.wide } else { &it.pic }), gem: color, gem_on: !st.wards && it.rarity != "kNoRarity", idx: pos as i32, owned: bought > 0 }
}

pub fn view(st: &mut St) -> CollData {
    let base = filtered(st);
    let mut shown = base.clone();
    shown.sort_by_cached_key(|&i| group_key(st, &st.items()[i]).0);
    let total = st.items().len();
    let have = st.items().iter().filter(|it| st.bought(it.id).is_some()).count();
    let what = if st.wards { tr!("apparences de balise", "ward skins") } else { "skins" };
    let mut counts = vec![];
    if !st.wards {
        for (k, label, c) in RARITIES.iter() {
            let n = st.cat.skins.iter().filter(|it| it.rarity == *k && st.owned.contains_key(&it.id)).count();
            if n > 0 {
                counts.push(CollCount { label: ss(label), n: ss(n.to_string()), color: Color::from_argb_encoded(0xff000000 | c) });
            }
        }
    }
    let browsing = st.q.is_empty() && st.rarity.is_empty() && st.champ == 0 && st.line == 0;
    let recent: Vec<CollCard> = if st.own == 0 && st.sort == "date" && browsing && !st.wards { base.iter().take(4).map(|&i| card(st, i, shown.iter().position(|&x| x == i).unwrap_or(0), true)).collect() } else { vec![] };
    let mut groups: BTreeMap<String, (String, Vec<CollCard>)> = BTreeMap::new();
    for (p, &i) in shown.iter().enumerate().take(CAP) {
        let (k, title) = group_key(st, &st.items()[i]);
        let c = card(st, i, p, false);
        groups.entry(k).or_insert_with(|| (title, vec![])).1.push(c);
    }
    let mut counts_by: HashMap<String, usize> = HashMap::new();
    for &i in &shown {
        *counts_by.entry(group_key(st, &st.items()[i]).0).or_default() += 1;
    }
    let groups: Vec<CollGroup> = groups.into_iter().map(|(k, (title, items))| CollGroup { title: ss(title), count: ss(counts_by.get(&k).copied().unwrap_or(0).to_string()), items: ms(items) }).collect();
    let mut champs: Vec<(i64, String)> = st.cat.champs.iter().map(|(i, n)| (*i, n.clone())).collect();
    champs.sort_by_key(|c| crate::text::fold(&c.1));
    let mut lines: Vec<(i64, String)> = st.cat.lines.iter().map(|(i, n)| (*i, n.clone())).collect();
    lines.sort_by_key(|c| crate::text::fold(&c.1));
    let label = |opts: &[(String, String)], cur: &str, none: &str| opts.iter().find(|o| o.0 == cur).map(|o| o.1.clone()).unwrap_or_else(|| none.to_string());
    let groups_opts: Vec<(String, String)> = [("year", tr!("Année d'achat", "Purchase year")), ("rarity", tr!("Rareté", "Rarity")), ("champ", "Champion"), ("line", tr!("Gamme", "Set")), ("none", tr!("Sans groupe", "No group"))].iter().filter(|g| !st.wards || ["year", "none"].contains(&g.0)).map(|(k, l)| (k.to_string(), l.to_string())).collect();
    let sort_opts: Vec<(String, String)> = [("date", tr!("Date d'achat", "Purchase date")), ("name", tr!("Nom", "Name")), ("rarity", tr!("Rareté", "Rarity"))].iter().filter(|g| !st.wards || g.0 != "rarity").map(|(k, l)| (k.to_string(), l.to_string())).collect();
    let open = st.open.and_then(|p| shown.get(p).map(|&i| (p, i)));
    let detail = open.map(|(p, i)| card(st, i, p, true)).unwrap_or_default();
    let d_item = open.map(|(_, i)| st.items()[i].clone()).unwrap_or_default();
    let (r_label, r_color) = rarity(&d_item.rarity);
    let more = if shown.len() > CAP { tf!("{CAP} affichés sur {}. Cherche un nom ou filtre pour voir les autres.", "{CAP} shown out of {}. Search a name or filter to see the others.", crate::text::fr(shown.len() as i64)) } else { String::new() };
    let data = CollData {
        loading: false,
        error: ss(""),
        wards: st.wards,
        head: ss(tf!("{} {what} sur {}", "{} {what} out of {}", crate::text::fr(have as i64), crate::text::fr(total as i64))),
        pct: ss(tf!("{} %", "{}%", if total > 0 { have * 100 / total } else { 0 })),
        counts: ms(counts),
        tabs: ms(vec![opt("coll-tab:skins", format!("Skins {}", st.cat.skins.iter().filter(|s| st.owned.contains_key(&s.id)).count()), !st.wards), opt("coll-tab:wards", tf!("Balises {}", "Wards {}", st.cat.wards.iter().filter(|w| st.owned_wards.contains_key(&w.id)).count()), st.wards)]),
        own: ms(vec![opt("coll-own:0", tr!("Possédés", "Owned"), st.own == 0), opt("coll-own:1", tr!("Manquants", "Missing"), st.own == 1), opt("coll-own:2", tr!("Tout", "All"), st.own == 2)]),
        rarity_opts: ms(std::iter::once(opt("coll-rar:", tr!("Toutes les raretés", "All rarities"), st.rarity.is_empty())).chain(RARITIES.iter().map(|r| opt(format!("coll-rar:{}", r.0), r.1, st.rarity == r.0))).collect()),
        rarity_label: ss(RARITIES.iter().find(|r| r.0 == st.rarity).map(|r| r.1.get()).unwrap_or(tr!("Rareté", "Rarity"))),
        champ_opts: ms(std::iter::once(opt("coll-champ:0", tr!("Tous les champions", "All champions"), st.champ == 0)).chain(champs.iter().map(|(i, n)| opt(format!("coll-champ:{i}"), n, st.champ == *i))).collect()),
        champ_label: ss(st.cat.champs.get(&st.champ).cloned().unwrap_or_else(|| "Champion".into())),
        line_opts: ms(std::iter::once(opt("coll-line:0", tr!("Toutes les gammes", "All sets"), st.line == 0)).chain(lines.iter().map(|(i, n)| opt(format!("coll-line:{i}"), n, st.line == *i))).collect()),
        line_label: ss(st.cat.lines.get(&st.line).cloned().unwrap_or_else(|| tr!("Gamme", "Set").into())),
        group_opts: ms(groups_opts.iter().map(|(k, l)| opt(format!("coll-group:{k}"), l, st.group == *k)).collect()),
        group_label: ss(tf!("Par {}", "By {}", label(&groups_opts, &st.group, tr!("Rien", "Nothing")).to_lowercase())),
        sort_opts: ms(sort_opts.iter().map(|(k, l)| opt(format!("coll-sort:{k}"), l, st.sort == *k)).collect()),
        sort_label: ss(tf!("Tri : {}", "Sort: {}", label(&sort_opts, &st.sort, tr!("Date d'achat", "Purchase date")).to_lowercase())),
        sizes: ms(vec![opt("coll-size:0", tr!("Petit", "Small"), st.size == 0), opt("coll-size:1", tr!("Moyen", "Medium"), st.size == 1), opt("coll-size:2", tr!("Grand", "Large"), st.size == 2)]),
        size: st.size,
        recent: ms(recent),
        flat: st.group == "none",
        groups: ms(groups),
        more: ss(more),
        empty: shown.is_empty(),
        detail: open.is_some(),
        d: detail,
        d_rarity: ss(if st.wards { "" } else { r_label }),
        d_color: r_color,
        d_champ: ss(st.cat.champs.get(&d_item.champ).cloned().unwrap_or_default()),
        d_line: ss(d_item.lines.iter().filter_map(|l| st.cat.lines.get(l)).cloned().collect::<Vec<_>>().join(", ")),
        d_bought: ss(st.bought(d_item.id).map(|b| day(b, true)).unwrap_or_else(|| tr!("Pas encore", "Not yet").into())),
        d_text: ss(&d_item.sub),
        d_price: ss(match st.shop.get(&d_item.id) {
            _ if st.wards => String::new(),
            Some((rp, _)) if *rp > 0 => format!("{} RP", crate::text::fr(*rp)),
            Some(_) => tr!("Hors boutique", "Not in shop").into(),
            None if st.shop.is_empty() => String::new(),
            None => tr!("Hors boutique", "Not in shop").into(),
        }),
        d_release: ss(st.shop.get(&d_item.id).map(|x| day(x.1, true)).unwrap_or_default()),
        d_chromas: ms(d_item.chromas.iter().map(|(id, name, pic)| CollChroma { name: ss(name), pic: ss(pic), owned: st.owned.contains_key(id) }).collect()),
        d_pos: ss(open.map(|(p, _)| tf!("{} sur {}", "{} of {}", p + 1, shown.len())).unwrap_or_default()),
    };
    st.shown = shown;
    data
}

pub fn action(a: &mut App, key: &str) -> bool {
    if !key.starts_with("coll-") {
        return false;
    }
    if key == "coll-retry" {
        open(a);
        return true;
    }
    let mut g = ST.lock().unwrap();
    let Some(st) = g.as_mut() else { return true };
    let (k, v) = key.split_once(':').unwrap_or((key, ""));
    match k {
        "coll-tab" => {
            st.wards = v == "wards";
            if st.wards && !["year", "none"].contains(&st.group.as_str()) {
                st.group = "year".into();
            }
            if st.wards && st.sort == "rarity" {
                st.sort = "date".into();
            }
        }
        "coll-own" => st.own = v.parse().unwrap_or(0),
        "coll-q" => st.q = v.into(),
        "coll-rar" => st.rarity = v.into(),
        "coll-champ" => st.champ = v.parse().unwrap_or(0),
        "coll-line" => st.line = v.parse().unwrap_or(0),
        "coll-group" => st.group = v.into(),
        "coll-sort" => st.sort = v.into(),
        "coll-size" => st.size = v.parse().unwrap_or(1),
        "coll-open" => st.open = v.parse().ok(),
        "coll-close" => st.open = None,
        "coll-step" => {
            let n = st.shown.len().max(1) as i64;
            st.open = st.open.map(|p| (p as i64 + v.parse::<i64>().unwrap_or(1)).rem_euclid(n) as usize);
        }
        _ => return false,
    }
    if !matches!(k, "coll-open" | "coll-close" | "coll-step") {
        st.open = None;
    }
    let data = view(st);
    a.data().set_coll(data);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    fn skins(v: Value) -> Vec<Item> {
        parse_skins(rows(v.to_string().as_bytes()).unwrap())
    }

    #[test]
    fn light_reading_takes_maps_lists_and_nulls() {
        let s = skins(json!({"1001": {"id": 1001, "isBase": false, "name": " A ", "description": null, "skinLines": null, "inconnu": {"x": [1]}}}));
        assert_eq!((s[0].name.as_str(), s[0].rarity.as_str(), s[0].sub.as_str(), s[0].lines.len()), ("A", "kNoRarity", "", 0));
        assert_eq!(rows::<Line>(br#"[{"id": 3, "name": "x"}]"#).unwrap()[0].id, Some(3));
        assert!(rows::<Line>(b"null").is_err());
    }

    #[test]
    fn skins_owned_and_grouped() {
        let cat = Catalog {
            skins: skins(json!({
                "1000": {"id": 1000, "isBase": true, "name": "Annie"},
                "1001": {"id": 1001, "isBase": false, "name": "Annie gothique", "rarity": "kEpic", "skinLines": [{"id": 3}]},
                "1002": {"id": 1002, "isBase": false, "name": "Annie Classic", "rarity": "kNoRarity", "skinLines": null},
                "2001": {"id": 2001, "isBase": false, "name": "Olaf brisé", "rarity": "kLegendary", "skinLines": null}
            })),
            champs: [(1, "Annie".to_string()), (2, "Olaf".to_string())].into_iter().collect(),
            ..Default::default()
        };
        assert_eq!(cat.skins.len(), 2);
        let mut st = St::new(std::sync::Arc::new(cat));
        st.owned = owned(&json!([{"itemId": 1001, "owned": true, "purchaseDate": "20251103T120000.000Z"}, {"itemId": 2001, "owned": true, "purchaseDate": "20260728T140000.000Z"}]));
        let v = view(&mut st);
        assert_eq!(v.head.as_str(), "2 skins sur 2");
        assert_eq!(v.groups.row_count(), 2);
        assert_eq!(v.groups.row_data(0).unwrap().title.as_str(), "2026");
        assert_eq!(v.recent.row_data(0).unwrap().title.as_str(), "Olaf brisé");
        assert_eq!(v.recent.row_data(0).unwrap().sub.as_str(), "28 juil. 2026");
        st.own = 1;
        assert!(view(&mut st).empty);
        st.own = 2;
        st.rarity = "kEpic".into();
        assert_eq!(filtered(&st).len(), 1);
        assert_eq!(day(20261130, false), "30 nov.");
    }

    #[test]
    fn shop_prices_dates_and_chromas() {
        let s = shop(&json!([
            {"itemId": 1001, "prices": [{"currency": "IP", "cost": 9}, {"currency": "RP", "cost": 1350}], "releaseDate": 1588118400000i64},
            {"itemId": 1002, "prices": [], "releaseDate": "2019-11-20T00:00:00Z"},
            {"itemId": 1003, "releaseDate": 0}
        ]));
        assert_eq!(s[&1001], (1350, 20200429));
        assert_eq!(s[&1002], (0, 20191120));
        assert_eq!(s[&1003], (0, 0));
        let sk = skins(json!({"1001": {"id": 1001, "isBase": false, "name": "A", "chromas": [{"id": 1005, "name": "Rubis", "chromaPath": "/lol-game-data/assets/v1/Chromas/1005.png"}]}}));
        assert_eq!(sk[0].chromas[0].1, "Rubis");
        assert!(sk[0].chromas[0].2.ends_with("v1/chromas/1005.png"));
    }
}
