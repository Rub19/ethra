use crate::lang::Tr;
use crate::net::{json_url, valo};
use crate::store::{self, data_dir};
use crate::text::{fold, fr, friendly_error, now_ms};
use crate::valo_api::queue_label;
use crate::{ms, on_ui, opt, spawn, ss, App, Opt, VcCoin, VcData, VcItem, VcLine, VcRack};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const VP: &str = "85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741";
const RP: &str = "e59aa87c-4cbf-517a-5983-6e81511be9b7";
const KC: &str = "85ca954a-41f2-ce94-9b45-8ca3dd39a00d";
const SKIN: &str = "e7c63390-eda7-46e0-bb7a-a6abdacd2433";
const CHROMA: &str = "3ad1b2b2-acdb-4524-852f-954a76ddae0a";
const CARD: &str = "3f296c07-64c3-494c-923b-fe692a4fa1bd";
const TITLE: &str = "de7caa6b-adf7-4588-bbd1-143831e786c6";
const SPRAY: &str = "d5f120f8-ff8c-4aac-92ea-f2b5acbe9475";
const BUDDY: &str = "dd3bf334-87f3-40bd-b043-682a57a8dc3a";
const FLEX: &str = "03a572de-4234-31ed-d344-ababa488f981";
const AGENT: &str = "01bb38e1-da47-4e6a-9b3d-945fe4655707";
const WISH: &str = "rw-vwish";
const STEP: usize = 60;
const PLAIN: u32 = 0x9d95a3;
const PAGES: [&str; 8] = ["v-boutique", "v-equipement", "v-groupe", "v-missions", "v-passe", "v-objectifs", "v-profil", "v-maitrise"];
const TIMED: [&str; 3] = ["v-boutique", "v-missions", "v-passe"];
const QUEUES: [&str; 10] = ["competitive", "unrated", "swiftplay", "spikerush", "deathmatch", "hurm", "ggteam", "onefa", "premier", "newmap"];
const STEPS: [(i64, i64); 6] = [(0, 2000), (2000, 10500), (-1, -1), (-1, -1), (-1, 42300), (42300, 56100)];
const GOAL: &str = "rw-vgoal";
const HONORS: [(&str, Tr); 12] = [
    ("745b27f0-4bc2-13a4-4ee7-77be323155c2", Tr("MVP", "MVP")),
    ("1c926cba-48cb-8aeb-c68d-a1ba2d012784", Tr("Meilleur tueur", "Top fragger")),
    ("4815a8a2-4649-9bfe-afd2-38ae9cc22898", Tr("Magistral", "Masterful")),
    ("1b13755f-4d5a-2c9e-6a39-bea7e6c53e7f", Tr("Éliminations", "Kills")),
    ("6dc31cfd-41da-895f-9246-a8b63558cdb8", Tr("Dégâts", "Damage")),
    ("2c8b6129-4384-230d-c7e5-cda12019533c", Tr("Tirs à la tête", "Headshots")),
    ("bfe96c47-44d0-e473-585d-749146d2d05e", Tr("Premiers sangs", "First bloods")),
    ("244cf4ab-4c27-cc59-3323-c985858d6ddb", Tr("Aces", "Aces")),
    ("0497d585-42ad-61a7-42bc-189571f40e2c", Tr("Clutchs", "Clutches")),
    ("3bc0563a-4fe9-a15c-0078-23a3408d64b5", Tr("Échanges", "Trades")),
    ("e43f9acb-448c-4aa1-1591-6db72c0b8dae", Tr("Assistances", "Assists")),
    ("352a3ac8-4b2c-db6a-1f36-c0a67b428e65", Tr("Poses de spike", "Spike plants")),
];
const PORTRAITS: [(i64, i64); 4] = [(1, 2000), (4, 30300), (7, 71900), (10, 132400)];
const REWARDS: [(i64, &[(Tr, i64)]); 6] = [
    (5, &[(Tr("Graffiti", "Graffiti"), 4000), (Tr("Titre de joueur", "Player title"), 2500), (Tr("Carte de joueur", "Player card"), 4500), (Tr("Statistique : K/D", "Stat: K/D"), 2500), (Tr("Citation", "Quote"), 5000)]),
    (10, &[(Tr("Statistique : MVP", "Stat: MVP"), 2500), (Tr("Cadre II", "Frame II"), 2500), (Tr("Statistique : tirs à la tête", "Stat: headshots"), 2500), (Tr("Arrière-plan de rôle", "Role background"), 6000), (Tr("Carte de joueur", "Player card"), 4500)]),
    (15, &[(Tr("Skin d'arme de poing", "Sidearm skin"), 8000), (Tr("Citation", "Quote"), 5000), (Tr("Graffiti", "Graffiti"), 4000), (Tr("Statistique : premiers sangs", "Stat: first bloods"), 2500)]),
    (20, &[(Tr("Porte-bonheur", "Gun buddy"), 5500), (Tr("Statistique : winrate", "Stat: win rate"), 2500), (Tr("Titre de joueur", "Player title"), 2500), (Tr("Arrière-plan VALORANT", "VALORANT background"), 6000), (Tr("Cadre III", "Frame III"), 5000)]),
    (25, &[(Tr("Graffiti", "Graffiti"), 4000), (Tr("Statistique : clutchs", "Stat: clutches"), 2500), (Tr("Arrière-plan d'histoire", "Lore background"), 6000), (Tr("Pose d'agent", "Agent pose"), 7500)]),
    (30, &[(Tr("Titre de joueur", "Player title"), 2500), (Tr("Citation", "Quote"), 5000), (Tr("Statistique : aces", "Stat: aces"), 2500), (Tr("Carte de maîtrise animée", "Animated mastery card"), 7500), (Tr("Cadre IV", "Frame IV"), 7500)]),
];
const LAST_STEP: (i64, i64) = (56100, 71900);

#[derive(Clone, Debug, Default)]
struct Thing {
    kind: &'static str,
    name: String,
    pic: String,
}

#[derive(Clone, Debug, Default)]
struct Part {
    id: String,
    name: String,
    pic: String,
}

#[derive(Clone, Debug, Default)]
struct Skin {
    id: String,
    name: String,
    gun: usize,
    color: u32,
    tier: &'static str,
    rank: usize,
    video: bool,
    pic: String,
    levels: Vec<Part>,
    chromas: Vec<Part>,
}

#[derive(Clone, Debug, Default)]
struct Gun {
    id: String,
    name: String,
    pic: String,
    base: String,
    kind: String,
    cost: i64,
}

#[derive(Default)]
pub struct Cat {
    guns: Vec<Gun>,
    skins: Vec<Skin>,
    at: HashMap<String, usize>,
    things: HashMap<String, Thing>,
    buddies: HashMap<String, String>,
    bundles: HashMap<String, (String, String)>,
    missions: HashMap<String, (String, i64, i64, bool)>,
    passes: Vec<Value>,
    agents: HashMap<String, (String, String, String, bool)>,
    acts: Vec<(String, i64, i64)>,
    events: HashMap<String, (i64, i64)>,
}

#[derive(Default)]
pub struct CompteState {
    cat: Option<Arc<Cat>>,
    me: String,
    who: String,
    err: String,
    login: bool,
    ready: bool,
    asked: bool,
    busy: bool,
    at: i64,
    front: Value,
    wallet: Value,
    loadout: Value,
    undo: Value,
    owned: HashMap<&'static str, HashSet<String>>,
    charms: Vec<(String, String, String)>,
    pick: String,
    skin: String,
    q: String,
    wq: String,
    shown: usize,
    party: Value,
    names: HashMap<String, (String, String)>,
    ranks: HashMap<String, i64>,
    friends: Vec<Friend>,
    invite: String,
    code: String,
    contracts: Value,
    xp: Value,
    daily: Value,
    mastery: Value,
    honors: Value,
    rank: Value,
    tick: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Friend {
    name: String,
    tag: String,
    state: String,
    online: bool,
    free: bool,
    card: String,
    tier: i64,
    map: String,
    party: i64,
}

fn t(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn low(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_lowercase()
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn int(v: &Value) -> i64 {
    v.as_i64().or(v.as_f64().map(|f| f as i64)).unwrap_or(0)
}

fn when(v: &Value) -> i64 {
    v.as_str().and_then(|x| chrono::DateTime::parse_from_rfc3339(x).ok()).map(|x| x.timestamp_millis()).unwrap_or(0)
}

fn tint(c: u32) -> slint::Color {
    slint::Color::from_argb_encoded(0xff000000 | c)
}

pub fn left(sec: i64) -> String {
    let s = sec.max(0);
    match (s / 86400, s % 86400 / 3600, s % 3600 / 60) {
        (0, 0, m) => tf!("encore {} min", "{} min left", m.max(1)),
        (0, h, m) => tf!("encore {h} h {m:02}", "{h}h {m:02}m left"),
        (d, h, _) => tf!("encore {d} j {h} h", "{d}d {h}h left"),
    }
}

fn enc(x: &str) -> String {
    x.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn parse_cat(j: &HashMap<&str, Value>) -> Cat {
    let mut c = Cat::default();
    let nil = Value::Null;
    let of = |k: &str| j.get(k).unwrap_or(&nil);
    for w in list(of("weapons")) {
        let gun = c.guns.len();
        c.guns.push(Gun { id: low(&w["uuid"]), name: t(&w["displayName"]), pic: t(&w["displayIcon"]), base: low(&w["defaultSkinUuid"]), kind: t(&w["category"]).rsplit("::").next().unwrap_or_default().into(), cost: w["shopData"]["cost"].as_i64().unwrap_or(0) });
        for k in list(&w["skins"]) {
            let rare = crate::valo_meta::rarity(&low(&k["contentTierUuid"]));
            let part = |x: &Value, pic: &str| Part { id: low(&x["uuid"]), name: t(&x["displayName"]).split('\n').next_back().unwrap_or_default().trim_matches(['(', ')']).to_string(), pic: x[pic].as_str().or(x["displayIcon"].as_str()).unwrap_or_default().into() };
            let base = low(&k["uuid"]) == c.guns[gun].base;
            let icon = if base { &w["displayIcon"] } else { &k["displayIcon"] };
            let pic = icon.as_str().or(k["chromas"][0]["fullRender"].as_str()).or(k["levels"][0]["displayIcon"].as_str()).or(w["displayIcon"].as_str()).unwrap_or_default();
            let s = Skin {
                id: low(&k["uuid"]),
                name: t(&k["displayName"]),
                gun,
                color: rare.map(|r| r.1).unwrap_or(PLAIN),
                tier: rare.map(|r| r.0).unwrap_or(""),
                rank: rare.map(|r| r.2).unwrap_or(0),
                video: crate::video::has(k),
                pic: pic.into(),
                levels: list(&k["levels"]).map(|x| part(x, "displayIcon")).collect(),
                chromas: list(&k["chromas"]).map(|x| if base { Part { pic: pic.into(), ..part(x, "fullRender") } } else { part(x, "fullRender") }).collect(),
            };
            let n = c.skins.len();
            for id in std::iter::once(&s.id).chain(s.levels.iter().map(|x| &x.id)).chain(s.chromas.iter().map(|x| &x.id)) {
                c.at.insert(id.clone(), n);
            }
            c.skins.push(s);
        }
    }
    for (key, kind, pic) in [("playercards", tr!("Carte", "Player card"), "wideArt"), ("sprays", "Graffiti", "fullTransparentIcon"), ("flex", "Flex", "displayIcon"), ("playertitles", tr!("Titre", "Title"), "")] {
        for x in list(of(key)) {
            let name = x["titleText"].as_str().or(x["displayName"].as_str()).unwrap_or_default().to_string();
            c.things.insert(low(&x["uuid"]), Thing { kind, name, pic: x[pic].as_str().or(x["displayIcon"].as_str()).unwrap_or_default().into() });
        }
    }
    for x in list(of("buddies")) {
        for l in list(&x["levels"]) {
            c.buddies.insert(low(&l["uuid"]), low(&x["uuid"]));
            c.things.insert(low(&l["uuid"]), Thing { kind: tr!("Porte-bonheur", "Gun buddy"), name: t(&x["displayName"]), pic: t(&x["displayIcon"]) });
        }
    }
    for x in list(of("bundles")) {
        c.bundles.insert(low(&x["uuid"]), (t(&x["displayName"]), t(&x["displayIcon"])));
    }
    for x in list(of("missions")) {
        c.missions.insert(low(&x["uuid"]), (t(&x["title"]), int(&x["xpGrant"]), int(&x["progressToComplete"]), t(&x["type"]).ends_with("Weekly")));
    }
    for x in list(of("agents")) {
        c.agents.insert(low(&x["uuid"]), (t(&x["displayName"]), t(&x["displayIcon"]), t(&x["backgroundGradientColors"][0]).chars().take(6).collect(), x["isBaseContent"] == true));
    }
    c.passes = list(of("contracts")).filter(|x| x["content"]["relationType"] == "Season" || x["content"]["relationType"] == "Event").cloned().collect();
    c.events = list(of("events")).map(|x| (low(&x["uuid"]), (when(&x["startTime"]), when(&x["endTime"])))).collect();
    c.acts = list(of("seasons")).filter(|x| x["parentUuid"].is_string()).map(|x| (low(&x["uuid"]), when(&x["startTime"]), when(&x["endTime"]))).collect();
    c
}

async fn catalog() -> Result<Arc<Cat>, String> {
    static CELL: [tokio::sync::OnceCell<Arc<Cat>>; 2] = [const { tokio::sync::OnceCell::const_new() }; 2];
    CELL[crate::lang::en() as usize].get_or_try_init(|| async {
        let get = |k: &'static str| async move {
            let more = if k == "agents" { "&isPlayableCharacter=true" } else { "" };
            let r = json_url(&format!("https://valorant-api.com/v1/{k}?language={}{more}", crate::lang::valorant())).await;
            (k, r.map(|j| j["data"].clone()).unwrap_or(Value::Null))
        };
        let (a, b, c, d, e) = tokio::join!(get("weapons"), get("playercards"), get("sprays"), get("flex"), get("playertitles"));
        let (f, g, h, i, k) = tokio::join!(get("buddies"), get("bundles"), get("missions"), get("agents"), get("contracts"));
        let (s, v) = tokio::join!(get("seasons"), get("events"));
        let j = HashMap::from([a, b, c, d, e, f, g, h, i, k, s, v]);
        if j["weapons"].is_null() {
            return Err(tr!("catalogue VALORANT indisponible", "VALORANT catalog unavailable").to_string());
        }
        Ok(Arc::new(tokio::task::spawn_blocking(move || parse_cat(&j)).await.map_err(|e| e.to_string())?))
    })
    .await
    .cloned()
}

async fn pd(path: String) -> Value {
    valo("pd", "GET", &path, None).await.unwrap_or(Value::Null)
}

fn ids_of(v: &Value) -> HashSet<String> {
    let l = v["Entitlements"].as_array().or(v["EntitlementsByTypes"][0]["Entitlements"].as_array());
    l.into_iter().flatten().map(|x| low(&x["ItemID"])).collect()
}

pub fn open(a: &mut App) {
    let page = a.page();
    let c = &mut a.compte;
    c.busy = false;
    c.ready = false;
    c.asked = false;
    c.err.clear();
    c.party = Value::Null;
    c.pick.clear();
    c.skin.clear();
    c.q.clear();
    c.wq.clear();
    c.shown = STEP;
    a.data().set_vc_q(ss(""));
    a.data().set_vc(VcData { loading: true, ..Default::default() });
    a.data().set_vc_pages(ms([("v-boutique", tr!("Boutique", "Shop")), ("v-equipement", tr!("Équipement", "Loadout")), ("v-groupe", tr!("Groupe", "Party")), ("v-missions", "Missions"), ("v-passe", tr!("Passe", "Battle pass")), ("v-objectifs", tr!("Objectifs", "Objectives"))].iter().map(|(k, l)| opt(format!("go:{k}"), l, page == *k)).collect()));
    load(a, page);
    crate::page_valo::vdata_ready(a, render);
}

fn load(a: &App, page: String) {
    let gen = a.gen;
    spawn(async move {
        let (cat, who) = tokio::join!(catalog(), valo("session", "GET", "", None));
        let me = who.as_ref().map(|v| t(&v["puuid"])).unwrap_or_default();
        let live = who.is_ok() && !me.is_empty() && valo("pd", "GET", &format!("/store/v1/wallet/{me}"), None).await.map(|w| (w, true)).unwrap_or((Value::Null, false)).1;
        let cat = match cat {
            Ok(c) => c,
            Err(e) => {
                return on_ui(move |a| {
                    if a.gen == gen {
                        a.compte.ready = true;
                        a.compte.err = friendly_error(&e);
                        render(a);
                    }
                })
            }
        };
        if !live {
            return on_ui(move |a| {
                if a.gen == gen {
                    a.compte.cat = Some(cat);
                    a.compte.login = true;
                    a.compte.ready = true;
                    render(a);
                }
            });
        }
        let got = fetch(&page, &me).await;
        let names = if page == "v-groupe" { party_names(&got["party"]).await } else { Default::default() };
        let account = crate::riot_web::account().filter(|x| x.puuid == me).map(|x| format!("{}#{}", x.name, x.tag)).unwrap_or_default();
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            let c = &mut a.compte;
            c.cat = Some(cat);
            c.login = false;
            c.ready = true;
            c.me = me;
            c.who = account;
            c.at = now_ms();
            take(c, got, names);
            if page == "v-boutique" && c.front.is_null() {
                c.err = tr!("La boutique ne répond pas. Riot est peut-être en maintenance.", "The shop isn't responding. Riot may be under maintenance.").into();
            }
            if TIMED[1..].contains(&page.as_str()) && c.contracts.is_null() {
                c.err = tr!("Riot ne répond pas. Réessaie dans un moment.", "Riot isn't responding. Try again in a moment.").into();
            }
            if page == "v-boutique" {
                remember(c);
                if c.wallet.is_object() {
                    track(c, json!({VP: c.wallet["Balances"][VP], RP: c.wallet["Balances"][RP], KC: c.wallet["Balances"][KC]}));
                }
            }
            if page == "v-profil" && c.xp["Progress"].is_object() {
                track(c, json!({"level": c.xp["Progress"]["Level"]}));
            }
            render(a);
            if page == "v-groupe" {
                follow(gen);
            }
            if TIMED.contains(&page.as_str()) && a.compte.err.is_empty() {
                beat(gen);
            }
        });
    });
}

fn ends(c: &CompteState, page: &str) -> i64 {
    let v = if page == "v-boutique" { &c.front["SkinsPanelLayout"]["SingleItemOffersRemainingDurationInSeconds"] } else { &c.daily["DailyRewards"]["RemainingLifetimeSeconds"] };
    if v.is_number() { c.at + int(v) * 1000 } else { i64::MAX }
}

fn beat(gen: u64) {
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        on_ui(move |a| {
            let page = a.page();
            if a.gen != gen || !TIMED.contains(&page.as_str()) {
                return;
            }
            let now = now_ms();
            if now >= ends(&a.compte, &page) && now - a.compte.at > 300_000 {
                a.reload();
            } else {
                render(a);
                beat(gen);
            }
        });
    });
}

type Names = (HashMap<String, (String, String)>, HashMap<String, i64>);

async fn fetch(page: &str, me: &str) -> Value {
    let own = |k: &'static str| pd(format!("/store/v1/entitlements/{me}/{k}"));
    match page {
        "v-boutique" => {
            let shop = async { valo("pd", "POST", &format!("/store/v3/storefront/{me}"), Some(json!({}))).await.unwrap_or(Value::Null) };
            let (front, wallet, skins) = tokio::join!(shop, pd(format!("/store/v1/wallet/{me}")), own(SKIN));
            json!({"front": front, "wallet": wallet, SKIN: skins})
        }
        "v-equipement" => {
            let (l, s, c, k, ti, sp, b) = tokio::join!(pd(format!("/personalization/v3/players/{me}/playerloadout")), own(SKIN), own(CHROMA), own(CARD), own(TITLE), own(SPRAY), own(BUDDY));
            let f = own(FLEX).await;
            json!({"loadout": l, SKIN: s, CHROMA: c, CARD: k, TITLE: ti, SPRAY: sp, BUDDY: b, FLEX: f})
        }
        "v-groupe" => {
            let (party, friends) = tokio::join!(party(me), friends());
            json!({"party": party, "friends": friends})
        }
        "v-missions" | "v-passe" => {
            let (c, d) = tokio::join!(pd(format!("/contracts/v1/contracts/{me}")), pd(format!("/daily-ticket/v1/{me}")));
            json!({"contracts": c, "daily": d})
        }
        _ => {
            let (c, x, d, m, ag) = tokio::join!(pd(format!("/contracts/v1/contracts/{me}")), pd(format!("/account-xp/v1/players/{me}")), pd(format!("/daily-ticket/v1/{me}")), pd(format!("/bloomline/v0/players/{me}")), own(AGENT));
            let mine = me.to_string();
            let (h, r, u) = tokio::join!(pd(format!("/accolades/v1/players/{me}")), crate::valo_api::v_rank(&mine), crate::valo_api::v_rr_updates(&mine));
            let earned: Vec<i64> = u.iter().map(|x| x.1.earned).collect();
            json!({"contracts": c, "xp": x, "daily": d, "mastery": m, AGENT: ag, "honors": h, "rank": {"tier": r.tier, "rr": r.rr.max(0), "earned": earned}})
        }
    }
}

fn take(c: &mut CompteState, mut got: Value, names: Names) {
    for k in [SKIN, CHROMA, CARD, TITLE, SPRAY, BUDDY, FLEX, AGENT] {
        if let Some(v) = got.get(k).filter(|v| !v.is_null()) {
            c.owned.insert(k, ids_of(v));
            if k == BUDDY {
                c.charms = list(&v["Entitlements"]).map(|x| (low(&x["ItemID"]), t(&x["InstanceID"]), t(&x["ItemID"]))).collect();
            }
        }
    }
    let mut set = |k: &str, to: &mut Value| {
        if let Some(v) = got.get_mut(k) {
            *to = v.take();
        }
    };
    set("front", &mut c.front);
    set("wallet", &mut c.wallet);
    set("loadout", &mut c.loadout);
    set("party", &mut c.party);
    set("contracts", &mut c.contracts);
    set("xp", &mut c.xp);
    set("daily", &mut c.daily);
    set("mastery", &mut c.mastery);
    set("honors", &mut c.honors);
    set("rank", &mut c.rank);
    let mut f = Value::Null;
    set("friends", &mut f);
    if !f.is_null() {
        c.friends = parse_friends(&f["list"], &f["seen"]);
    }
    c.names.extend(names.0);
    c.ranks.extend(names.1);
}

async fn party(me: &str) -> Value {
    let Ok(p) = valo("glz", "GET", &format!("/parties/v1/players/{me}"), None).await else { return Value::Null };
    valo("glz", "GET", &format!("/parties/v1/parties/{}", t(&p["CurrentPartyID"])), None).await.unwrap_or(Value::Null)
}

async fn friends() -> Value {
    let (l, p) = tokio::join!(valo("local", "GET", "/chat/v4/friends", None), valo("local", "GET", "/chat/v4/presences", None));
    json!({"list": l.map(|v| v["friends"].clone()).unwrap_or(json!([])), "seen": p.map(|v| v["presences"].clone()).unwrap_or(json!([]))})
}

fn parse_friends(l: &Value, seen: &Value) -> Vec<Friend> {
    let mut out: Vec<Friend> = list(l)
        .map(|f| {
            let mut x = Friend { name: t(&f["game_name"]), tag: t(&f["game_tag"]), state: tr!("Pas dans VALORANT", "Not in VALORANT").into(), ..Default::default() };
            let Some(p) = list(seen).find(|p| p["puuid"] == f["puuid"] && p["product"] == "valorant") else { return x };
            let j = crate::valo_api::decode(p["private"].as_str().unwrap_or_default()).unwrap_or(Value::Null);
            let (m, g, w) = (&j["matchPresenceData"], &j["partyPresenceData"], &j["playerPresenceData"]);
            let phase = m["sessionLoopState"].as_str().or(j["sessionLoopState"].as_str()).unwrap_or("MENUS");
            x.online = true;
            x.free = phase == "MENUS";
            x.card = low(&w["playerCardId"]);
            x.tier = int(&w["competitiveTier"]);
            x.party = int(&g["partySize"]);
            x.map = if x.free { String::new() } else { t(&m["matchMap"]) };
            let queue = queue_label(m["queueId"].as_str().unwrap_or_default());
            x.state = match phase {
                "INGAME" => format!("{queue}, {} – {}", int(&g["partyOwnerMatchScoreAllyTeam"]), int(&g["partyOwnerMatchScoreEnemyTeam"])),
                "PREGAME" => tf!("{queue}, sélection des agents", "{queue}, agent select"),
                _ if g["partyState"] == "MATCHMAKING" => tr!("Cherche une partie", "Looking for a game").into(),
                _ => tr!("Dans les menus", "In the menus").into(),
            };
            x
        })
        .filter(|f| !f.name.is_empty())
        .collect();
    out.sort_by_key(|f| (!f.online, !f.free, fold(&f.name)));
    out
}

async fn party_names(p: &Value) -> Names {
    let ids: Vec<String> = list(&p["Members"]).map(|m| t(&m["Subject"])).collect();
    if ids.is_empty() {
        return Default::default();
    }
    let names = crate::valo_api::v_names(&ids).await.unwrap_or_default().into_iter().map(|n| (n.subject.clone(), (n.game_name.clone(), n.tag_line.clone()))).collect();
    let mut ranks = HashMap::new();
    for id in ids {
        ranks.insert(id.clone(), crate::valo_api::v_rank(&id).await.tier);
    }
    (names, ranks)
}

fn follow(gen: u64) {
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        on_ui(move |a| {
            if a.gen != gen || a.page() != "v-groupe" {
                return;
            }
            a.compte.tick += 1;
            let (me, all) = (a.compte.me.clone(), a.compte.tick % 5 == 0);
            spawn(async move {
                let p = party(&me).await;
                let names = party_names(&p).await;
                let f = if all { friends().await } else { Value::Null };
                on_ui(move |a| {
                    if a.gen == gen {
                        take(&mut a.compte, json!({"party": p, "friends": f}), names);
                        render(a);
                        follow(gen);
                    }
                });
            });
        });
    });
}

fn wishes() -> Vec<String> {
    store::load(WISH).unwrap_or_default()
}

fn days_file() -> std::path::PathBuf {
    data_dir().join("valo-boutiques.json")
}

fn looks_file() -> std::path::PathBuf {
    data_dir().join("valo-tenues.json")
}

fn read(p: std::path::PathBuf) -> Value {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!([]))
}

fn offer_ids(front: &Value) -> Vec<String> {
    list(&front["SkinsPanelLayout"]["SingleItemOffers"]).map(low).collect()
}

pub fn add_day(days: &Value, me: &str, end: i64, skins: &[String]) -> Value {
    let day = (end + 1_800_000) / 3_600_000;
    let mut all: Vec<Value> = list(days).filter(|d| d["me"] != me || int(&d["day"]) != day).cloned().collect();
    all.insert(0, json!({"me": me, "day": day, "skins": skins}));
    all.truncate(400);
    json!(all)
}

fn track_file() -> std::path::PathBuf {
    data_dir().join("valo-suivi.json")
}

pub fn note_day(all: &Value, me: &str, day: i64, with: &Value) -> Value {
    let mut l: Vec<Value> = list(all).cloned().collect();
    match l.iter_mut().find(|x| x["me"] == me && int(&x["day"]) == day) {
        Some(x) => with.as_object().into_iter().flatten().for_each(|(k, v)| x[k.as_str()] = v.clone()),
        None => {
            let mut x = json!({"me": me, "day": day});
            with.as_object().into_iter().flatten().for_each(|(k, v)| x[k.as_str()] = v.clone());
            l.push(x);
        }
    }
    let from = l.len().saturating_sub(2000);
    json!(l[from..])
}

fn track(c: &CompteState, with: Value) {
    crate::net::write_json(&track_file(), &note_day(&read(track_file()), &c.me, now_ms() / 86_400_000, &with));
}

fn since(all: &Value, me: &str, key: &str) -> String {
    let l: Vec<(i64, i64)> = list(all).filter(|x| x["me"] == me && x[key].is_number()).map(|x| (int(&x["day"]), int(&x[key]))).collect();
    match (l.iter().rev().take(30).next_back(), l.last()) {
        (Some(a), Some(b)) if a.0 < b.0 && a.1 != b.1 => tf!("{} depuis le {}", "{} since {}", crate::text::signed(b.1 - a.1), crate::text::date_short(a.0 * 86_400_000)),
        _ => String::new(),
    }
}

pub fn pace(need: i64, earned: &[i64]) -> String {
    let mean = earned.iter().sum::<i64>() as f64 / earned.len().max(1) as f64;
    match () {
        _ if need <= 0 => tr!("Objectif atteint, bravo.", "Goal reached, well done.").into(),
        _ if earned.is_empty() => tf!("Il te manque {need} RR. Joue une partie classée pour voir ton rythme.", "You need {need} more RR. Play a ranked game to see your pace."),
        _ if mean <= 0.0 => tf!("Il te manque {need} RR. Sur tes {} dernières parties classées, tu perds des RR.", "You need {need} more RR. Over your last {} ranked games, you are losing RR.", earned.len()),
        _ => tf!("Il te manque {need} RR. À ton rythme ({} RR par partie), compte environ {} parties.", "You need {need} more RR. At your pace ({} RR per game), expect about {} games.", crate::text::d1(mean), (need as f64 / mean).ceil()),
    }
}

fn remember(c: &CompteState) {
    let skins = offer_ids(&c.front);
    if skins.is_empty() {
        return;
    }
    let end = c.at + int(&c.front["SkinsPanelLayout"]["SingleItemOffersRemainingDurationInSeconds"]) * 1000;
    crate::net::write_json(&days_file(), &add_day(&read(days_file()), &c.me, end, &skins));
}

fn film(s: &Skin) -> String {
    if s.video { format!("skin-video:{}", s.id) } else { String::new() }
}

fn skin_item(c: &CompteState, cat: &Cat, id: &str, price: i64, act: String) -> Option<VcItem> {
    let s = &cat.skins[*cat.at.get(id)?];
    let own = c.owned.get(SKIN).is_some_and(|o| s.levels.iter().any(|l| o.contains(&l.id)));
    let video = film(s);
    Some(VcItem {
        act: ss(if act.is_empty() { video.clone() } else { act }),
        video: ss(video),
        pic: ss(&s.pic),
        name: ss(&s.name),
        sub: ss(if own { tr!("Déjà à toi", "Already yours") } else { s.tier }),
        price: ss(if price > 0 { fr(price) } else { String::new() }),
        color: tint(s.color),
        star: ss(format!("vc-wish:{}", s.id)),
        starred: wishes().contains(&s.id),
        ..Default::default()
    })
}

fn thing_item(c: &CompteState, cat: &Cat, kind: &str, id: &str, price: i64) -> Option<VcItem> {
    if kind == SKIN {
        return skin_item(c, cat, id, price, String::new());
    }
    let x = cat.things.get(id)?;
    let wide = matches!(x.kind, "Carte" | "Player card");
    Some(VcItem { pic: ss(&x.pic), name: ss(&x.name), sub: ss(x.kind), price: ss(if price > 0 { fr(price) } else { String::new() }), color: tint(PLAIN), wide, ..Default::default() })
}

fn cost(v: &Value) -> i64 {
    v.as_object().and_then(|m| m.values().next()).map(int).unwrap_or(0)
}

fn shop(c: &CompteState, cat: &Cat, out: &mut VcData) {
    let gone = (now_ms() - c.at) / 1000;
    let f = &c.front;
    let past = read(track_file());
    let coin = |id: &str, name: &str| VcCoin {
        trend: ss(since(&past, &c.me, id)), icon: ss(format!("https://media.valorant-api.com/currencies/{id}/displayicon.png")), name: ss(name), value: ss(fr(int(&c.wallet["Balances"][id]))) };
    out.wallet = ms(vec![coin(VP, "VP"), coin(RP, "Radianite"), coin(KC, "Kingdom Credits")]);
    let mut packs = vec![];
    for b in list(&f["FeaturedBundle"]["Bundles"]) {
        let (name, pic) = cat.bundles.get(&low(&b["DataAssetID"])).cloned().unwrap_or((tr!("Pack", "Bundle").into(), String::new()));
        let sum = |k: &str| list(&b["Items"]).map(|i| int(&i[k])).sum::<i64>();
        let now = b["TotalDiscountedCost"][VP].as_i64().unwrap_or_else(|| sum("DiscountedPrice"));
        let full = b["TotalBaseCost"][VP].as_i64().unwrap_or_else(|| sum("BasePrice"));
        let id = t(&b["ID"]);
        let open = c.pick == id || (c.pick.is_empty() && packs.is_empty());
        let items = list(&b["Items"])
            .filter_map(|i| {
                let (base, now) = (int(&i["BasePrice"]), int(&i["DiscountedPrice"]));
                let mut x = thing_item(c, cat, &low(&i["Item"]["ItemTypeID"]), &low(&i["Item"]["ItemID"]), now)?;
                x.old = ss(if now > 0 && base > now { fr(base) } else { String::new() });
                Some(x)
            })
            .collect();
        packs.push(VcLine {
            act: ss(format!("vc-pack:{}", if open { "-" } else { id.as_str() })),
            art: ss(pic),
            name: ss(name),
            sub: ss(left(int(&b["DurationRemainingInSeconds"]) - gone)),
            value: ss(fr(now)),
            tag: ss(if full > now { fr(full) } else { String::new() }),
            part: if open { 1.0 } else { 0.0 },
            items: ms(items),
            ..Default::default()
        });
    }
    out.packs = ms(packs);
    let price = |id: &str| list(&f["SkinsPanelLayout"]["SingleItemStoreOffers"]).find(|o| low(&o["OfferID"]) == id).map(|o| cost(&o["Cost"])).unwrap_or(0);
    let offers = offer_ids(f);
    out.daily = ms(offers.iter().filter_map(|id| skin_item(c, cat, id, price(id), String::new())).collect());
    out.daily_left = ss(left(int(&f["SkinsPanelLayout"]["SingleItemOffersRemainingDurationInSeconds"]) - gone));
    let night: Vec<VcItem> = list(&f["BonusStore"]["BonusStoreOffers"])
        .filter_map(|o| {
            let mut i = skin_item(c, cat, &low(&o["Offer"]["Rewards"][0]["ItemID"]), cost(&o["DiscountCosts"]), String::new())?;
            i.old = ss(fr(cost(&o["Offer"]["Cost"])));
            i.off = ss(tf!("-{} %", "-{}%", int(&o["DiscountPercent"])));
            Some(i)
        })
        .collect();
    out.night_left = ss(left(int(&f["BonusStore"]["BonusStoreRemainingDurationInSeconds"]) - gone));
    out.night = ms(night);
    out.extras = ms(list(&f["AccessoryStore"]["AccessoryStoreOffers"]).filter_map(|o| thing_item(c, cat, &low(&o["Offer"]["Rewards"][0]["ItemTypeID"]), &low(&o["Offer"]["Rewards"][0]["ItemID"]), cost(&o["Offer"]["Cost"]))).collect());
    out.extras_left = ss(left(int(&f["AccessoryStore"]["AccessoryStoreRemainingDurationInSeconds"]) - gone));
    let wish = wishes();
    let today: HashSet<usize> = offers.iter().filter_map(|x| cat.at.get(x).copied()).collect();
    out.note = ss(match wish.iter().filter_map(|w| cat.at.get(w)).filter(|n| today.contains(n)).map(|n| cat.skins[*n].name.clone()).collect::<Vec<_>>() {
        l if l.is_empty() => String::new(),
        l => tf!("Dans ta boutique aujourd'hui : {}.", "In your shop today: {}.", l.join(", ")),
    });
    let days = read(days_file());
    out.wish = ms(wish
        .iter()
        .filter_map(|w| {
            let mut i = skin_item(c, cat, w, 0, String::new())?;
            let n = cat.at.get(w);
            let seen: Vec<i64> = list(&days).filter(|d| d["me"] == c.me.as_str() && list(&d["skins"]).any(|s| s.as_str().is_some_and(|s| cat.at.get(s) == n))).map(|d| int(&d["day"])).collect();
            if let (Some(last), true) = (seen.iter().max(), i.sub != tr!("Déjà à toi", "Already yours")) {
                let ago = (now_ms() / 3_600_000 - last).div_euclid(24) + 1;
                i.sub = ss(tf!("{}, {} fois", "{}, {} times", if ago <= 0 { tr!("Aujourd'hui", "Today").into() } else { tf!("Vu il y a {ago} j", "Seen {ago}d ago") }, seen.len()));
            }
            Some(i)
        })
        .collect());
    let q = fold(c.wq.trim());
    out.picks = ms(if q.chars().count() < 2 { vec![] } else { cat.skins.iter().filter(|s| !s.tier.is_empty() && fold(&s.name).contains(&q)).take(12).filter_map(|s| skin_item(c, cat, &s.id, 0, String::new())).collect() });
    out.lines = ms(list(&days)
        .filter(|d| d["me"] == c.me.as_str())
        .skip(1)
        .take(30)
        .map(|d| VcLine { name: ss(crate::text::date_long(int(&d["day"]) * 3_600_000 - 86_400_000)), items: ms(list(&d["skins"]).filter_map(|s| skin_item(c, cat, s.as_str()?, 0, String::new())).collect()), ..Default::default() })
        .collect());
}

fn worn<'a>(c: &'a CompteState, gun: &str) -> &'a Value {
    list(&c.loadout["Guns"]).find(|g| low(&g["ID"]) == gun).unwrap_or(&Value::Null)
}

fn has(c: &CompteState, k: &str, id: &str) -> bool {
    c.owned.get(k).is_some_and(|o| o.contains(id))
}

fn mine<'a>(c: &'a CompteState, cat: &'a Cat, gun: usize) -> impl Iterator<Item = &'a Skin> {
    cat.skins.iter().filter(move |s| s.gun == gun && !s.levels.is_empty() && !s.chromas.is_empty() && (s.id == cat.guns[gun].base || s.levels.iter().any(|l| has(c, SKIN, &l.id))))
}

fn best_level<'a>(c: &CompteState, s: &'a Skin) -> &'a Part {
    s.levels.iter().rev().find(|l| has(c, SKIN, &l.id)).unwrap_or(&s.levels[0])
}

type Rack = (&'static str, Vec<usize>);

fn racks(guns: &[Gun]) -> Vec<Vec<Rack>> {
    const COLS: [&[(&str, Tr)]; 4] = [&[("Sidearm", Tr("Armes de poing", "Sidearms"))], &[("SMG", Tr("Mitraillettes", "SMGs")), ("Shotgun", Tr("Fusils à pompe", "Shotguns")), ("Melee", Tr("Mêlée", "Melee"))], &[("Rifle", Tr("Fusils", "Rifles"))], &[("Sniper", Tr("Fusils de précision", "Sniper rifles")), ("Heavy", Tr("Mitrailleuses", "Machine guns"))]];
    let known = |k: &str| COLS.iter().any(|c| c.iter().any(|x| x.0 == k));
    let mut out: Vec<Vec<Rack>> = COLS
        .iter()
        .map(|c| {
            c.iter()
                .map(|(kind, title)| {
                    let mut l: Vec<usize> = (0..guns.len()).filter(|i| guns[*i].kind == *kind).collect();
                    l.sort_by(|a, b| (guns[*a].cost, &guns[*a].name).cmp(&(guns[*b].cost, &guns[*b].name)));
                    (title.get(), l)
                })
                .collect()
        })
        .collect();
    out[3].push((tr!("Autres", "Others"), (0..guns.len()).filter(|i| !known(&guns[*i].kind)).collect()));
    out.iter_mut().for_each(|c| c.retain(|r| !r.1.is_empty()));
    out
}

fn dress(c: &CompteState, cat: &Cat, out: &mut VcData) {
    let who = &c.loadout["Identity"];
    let card = cat.things.get(&low(&who["PlayerCardID"]));
    out.card = ss(card.map(|_| format!("https://media.valorant-api.com/playercards/{}/largeart.png", low(&who["PlayerCardID"]))).unwrap_or_default());
    out.card_name = ss(card.map(|x| x.name.as_str()).unwrap_or(tr!("Carte de joueur", "Player card")));
    out.title = ss(cat.things.get(&low(&who["PlayerTitleID"])).map(|x| x.name.clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| tr!("Sans titre", "No title").into()));
    let gun = |g: &Gun| {
            let w = worn(c, &g.id);
            let s = &cat.skins[*cat.at.get(&low(&w["SkinID"])).or_else(|| cat.at.get(&g.base))?];
            let ch = s.chromas.iter().find(|x| x.id == low(&w["ChromaID"]));
            let pic = ch.map(|x| &x.pic).filter(|x| !x.is_empty()).unwrap_or(if s.pic.is_empty() { &g.pic } else { &s.pic });
            Some(VcItem { video: ss(film(s)), act: ss(format!("vc-gun:{}", g.id)), pic: ss(pic), name: ss(&g.name), sub: ss(if s.id == g.base { tr!("Apparence de base", "Standard look") } else { &s.name }), badge: ss(cat.things.get(&low(&w["CharmLevelID"])).map(|x| x.pic.as_str()).unwrap_or_default()), color: tint(s.color), on: c.pick == g.id, ..Default::default() })
    };
    out.racks = ms(racks(&cat.guns).into_iter().map(|col| ms(col.into_iter().map(|(title, l)| VcRack { title: ss(title), items: ms(l.iter().filter_map(|i| gun(&cat.guns[*i])).collect()) }).collect())).collect());
    out.wheel = ms(list(&c.loadout["ActiveExpressions"])
        .enumerate()
        .map(|(i, x)| {
            let k = cat.things.get(&low(&x["AssetID"]));
            VcItem { act: ss(format!("vc-slot:{i}")), pic: ss(k.map(|k| k.pic.as_str()).unwrap_or_default()), name: ss(k.map(|k| k.name.as_str()).unwrap_or(tr!("Vide", "Empty"))), on: c.pick == format!("slot{i}"), color: tint(PLAIN), ..Default::default() }
        })
        .collect());
    out.undo = !c.undo.is_null();
    out.presets = ms(list(&read(looks_file())).filter(|p| p["me"] == c.me.as_str()).map(|p| opt(t(&p["id"]), t(&p["name"]), false)).collect());
    let q = fold(c.q.trim());
    let hit = |n: &str| q.is_empty() || fold(n).contains(&q);
    let mut all: Vec<VcItem> = vec![];
    let picked = |kind: &str, act: &str, now: &str| -> Vec<VcItem> {
        let mut l: Vec<VcItem> = c
            .owned
            .get(kind)
            .into_iter()
            .flatten()
            .filter_map(|id| cat.things.get(id).map(|x| (id, x)))
            .filter(|(_, x)| !x.name.is_empty() && hit(&x.name))
            .map(|(id, x)| VcItem { act: ss(format!("{act}:{id}")), pic: ss(&x.pic), name: ss(&x.name), sub: ss(x.kind), on: id == now, wide: matches!(x.kind, "Carte" | "Player card"), color: tint(PLAIN), ..Default::default() })
            .collect();
        l.sort_by(|a, b| (!a.on, a.name.as_str()).cmp(&(!b.on, b.name.as_str())));
        l
    };
    if let Some(n) = cat.guns.iter().position(|g| g.id == c.pick) {
        let w = worn(c, &c.pick);
        out.pick_title = ss(&cat.guns[n].name);
        out.tabs = ms(if cat.guns[n].pic.is_empty() || cat.guns[n].name == tr!("Mêlée", "Melee") { vec![] } else { vec![opt("vc-tab:", "Skins", c.skin != "buddy"), opt("vc-tab:buddy", tr!("Porte-bonheur", "Gun buddy"), c.skin == "buddy")] });
        if c.skin == "buddy" {
            all = picked(BUDDY, "vc-buddy", &low(&w["CharmLevelID"]));
        } else {
            let now = low(&w["SkinID"]);
            let mut l: Vec<&Skin> = mine(c, cat, n).filter(|s| hit(&s.name)).collect();
            l.sort_by_key(|s| (s.id != now, std::cmp::Reverse(s.rank), s.name.clone()));
            all = l.iter().map(|s| VcItem { video: ss(film(s)), act: ss(format!("vc-wear:{}", s.id)), pic: ss(&s.pic), name: ss(if s.id == cat.guns[n].base { tr!("Apparence de base", "Standard look") } else { &s.name }), sub: ss(s.tier), color: tint(s.color), on: s.id == now, ..Default::default() }).collect();
            if let Some(s) = cat.at.get(&now).map(|i| &cat.skins[*i]) {
                let level = low(&w["SkinLevelID"]);
                let chroma = low(&w["ChromaID"]);
                out.levels = ms(if s.levels.len() < 2 { vec![] } else { s.levels.iter().enumerate().map(|(i, l)| Opt { sub: ss(if has(c, SKIN, &l.id) { "" } else { "non" }), ..opt(format!("vc-level:{}", l.id), tf!("Niveau {}", "Level {}", i + 1), l.id == level) }).collect() });
                out.chromas = ms(if s.chromas.len() < 2 { vec![] } else { s.chromas.iter().enumerate().map(|(i, x)| VcItem { act: ss(format!("vc-chroma:{}", x.id)), pic: ss(&x.pic), name: ss(if i == 0 { tr!("D'origine", "Default") } else { x.name.as_str() }), sub: ss(if i == 0 || has(c, CHROMA, &x.id) { "" } else { tr!("Pas à toi", "Not yours") }), on: x.id == chroma, color: tint(s.color), ..Default::default() }).collect() });
            }
        }
    } else if c.pick == "card" {
        out.pick_title = ss(tr!("Carte de joueur", "Player card"));
        all = picked(CARD, "vc-card", &low(&who["PlayerCardID"]));
    } else if c.pick == "title" {
        out.pick_title = ss(tr!("Titre", "Title"));
        all = picked(TITLE, "vc-title", &low(&who["PlayerTitleID"]));
    } else if let Some(i) = c.pick.strip_prefix("slot").and_then(|x| x.parse::<usize>().ok()) {
        out.pick_title = ss(tf!("Roue, emplacement {}", "Wheel, slot {}", i + 1));
        let now = low(&c.loadout["ActiveExpressions"][i]["AssetID"]);
        all = picked(SPRAY, "vc-spray", &now);
        all.extend(picked(FLEX, "vc-flex", &now));
    }
    out.more = ss(if all.len() > c.shown { tf!("Afficher plus ({} restants)", "Show more ({} left)", all.len() - c.shown) } else { String::new() });
    all.truncate(c.shown);
    out.picks = ms(all);
}

fn group(a: &App, c: &CompteState, out: &mut VcData) {
    let p = &c.party;
    out.has_party = !p.is_null();
    let mine = list(&p["Members"]).find(|m| m["Subject"] == c.me.as_str());
    out.leader = mine.is_some_and(|m| m["IsOwner"] == true);
    out.ready = mine.is_some_and(|m| m["IsReady"] == true);
    out.open = p["Accessibility"] == "OPEN";
    out.searching = p["State"] == "MATCHMAKING";
    let wait = list(&p["Members"]).filter(|m| m["IsReady"] != true).count();
    let from = when(&p["QueueEntryTime"]);
    let (state, text) = party_state(out.searching, wait, out.leader, if from > 0 { (now_ms() - from) / 1000 } else { 0 });
    out.party_state = ss(state);
    out.party_text = ss(text);
    out.code = ss(p["InviteCode"].as_str().unwrap_or_default());
    let q = t(&p["MatchmakingData"]["QueueID"]);
    out.queue = ss(queue_label(&q));
    let can: Vec<String> = list(&p["EligibleQueues"]).map(t).collect();
    out.queues = ms(QUEUES.iter().filter(|x| can.is_empty() || can.iter().any(|y| y == *x)).map(|x| opt(format!("vc-queue:{x}"), queue_label(x), q == **x)).collect());
    let tiers = a.valo.d.as_ref().map(|d| d.tiers.clone()).unwrap_or_default();
    let maps = a.valo.d.as_ref().map(|d| d.maps.clone()).unwrap_or_default();
    out.members = ms(list(&p["Members"])
        .map(|m| {
            let id = t(&m["Subject"]);
            let n = c.names.get(&id).filter(|n| !n.0.is_empty());
            let tier = c.ranks.get(&id).and_then(|r| tiers.get(r).filter(|_| *r > 2));
            VcItem {
                act: ss(if n.is_some() { format!("go:v-profil/{id}") } else { String::new() }),
                pic: ss(format!("https://media.valorant-api.com/playercards/{}/largeart.png", low(&m["PlayerIdentity"]["PlayerCardID"]))),
                name: ss(n.map(|n| n.0.as_str()).unwrap_or(tr!("Joueur masqué", "Hidden player"))),
                price: ss(n.map(|n| format!("#{}", n.1)).unwrap_or_default()),
                sub: ss(tier.map(|t| t.name.as_str()).unwrap_or(tr!("Sans rang", "Unranked"))),
                off: ss(if m["IsOwner"] == true { tr!("Chef", "Leader") } else { "" }),
                badge: ss(tier.map(|t| t.icon.as_str()).unwrap_or_default()),
                on: m["IsReady"] == true,
                color: tint(PLAIN),
                ..Default::default()
            }
        })
        .collect());
    let q = fold(c.q.trim());
    let there: HashSet<String> = c.names.iter().filter(|(k, _)| list(&p["Members"]).any(|m| m["Subject"] == k.as_str())).map(|(_, n)| format!("{}#{}", n.0, n.1)).collect();
    out.friends_on = ss(tf!("{} dans VALORANT, {} en tout", "{} in VALORANT, {} in total", c.friends.iter().filter(|f| f.online).count(), c.friends.len()));
    let live = out.has_party;
    let person = |f: &Friend| {
        let id = format!("{}#{}", f.name, f.tag);
        let here = there.contains(&id);
        VcItem {
            act: ss(if f.online && !here && live { format!("vc-ask:{id}") } else { String::new() }),
            name: ss(&id),
            sub: ss(if here { tr!("Dans ton groupe", "In your party").to_string() } else { [f.state.clone(), maps.get(&f.map).map(|m| m.0.clone()).unwrap_or_default(), if f.party > 1 { tf!("groupe de {}", "party of {}", f.party) } else { String::new() }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") }),
            on: f.free,
            pic: ss(if f.card.is_empty() { String::new() } else { format!("https://media.valorant-api.com/playercards/{}/smallart.png", f.card) }),
            badge: ss(tiers.get(&f.tier).filter(|_| f.tier > 2).map(|t| t.icon.as_str()).unwrap_or_default()),
            color: tint(PLAIN),
            ..Default::default()
        }
    };
    out.asks = ms(c.friends.iter().map(&person).filter(|x| !x.act.is_empty()).take(30).collect());
    out.friends = ms(c.friends.iter().filter(|f| q.is_empty() || fold(&f.name).contains(&q)).take(c.shown).map(&person).collect());
}

pub fn party_state(searching: bool, wait: usize, leader: bool, sec: i64) -> (String, String) {
    let who = if leader { tr!("Tu es le chef du groupe.", "You are the party leader.") } else { tr!("Seul le chef du groupe choisit le mode et lance la partie.", "Only the party leader picks the mode and starts the game.") };
    match (searching, wait) {
        (true, _) if (1..36_000).contains(&sec) => (tr!("Recherche en cours", "Searching").into(), tf!("Depuis {}", "For {}", crate::text::mmss(sec as f64))),
        (true, _) => (tr!("Recherche en cours", "Searching").into(), tr!("Une partie arrive bientôt.", "A game is coming soon.").into()),
        (_, 0) => (tr!("Prêt à jouer", "Ready to play").into(), who.into()),
        (_, 1) => (tr!("En attente de 1 joueur", "Waiting for 1 player").into(), who.into()),
        (_, n) => (tf!("En attente de {n} joueurs", "Waiting for {n} players"), who.into()),
    }
}

pub fn to_next(level: i64, points: i64) -> Option<(i64, i64)> {
    let (from, to) = if level == 6 { LAST_STEP } else { *STEPS.get(usize::try_from(level).ok()?)? };
    (from >= 0 && points >= from).then_some((points - from, to - from))
}

fn share(a: i64, b: i64) -> f32 {
    if b > 0 { (a as f32 / b as f32).clamp(0.0, 1.0) } else { 0.0 }
}

struct Quest {
    name: String,
    xp: i64,
    goal: i64,
    done: i64,
    over: bool,
    week: bool,
    end: i64,
}

fn quests(contracts: &Value, cat: &Cat) -> Vec<Quest> {
    let mut l: Vec<Quest> = list(&contracts["Missions"])
        .filter_map(|m| {
            let (name, xp, goal, week) = cat.missions.get(&low(&m["ID"]))?;
            let over = m["Complete"] == true;
            let done = if over { *goal } else { m["Objectives"].as_object().and_then(|o| o.values().next()).map(int).unwrap_or(0) };
            Some(Quest { name: name.clone(), xp: *xp, goal: *goal, done, over, week: *week, end: when(&m["ExpirationTime"]) })
        })
        .collect();
    l.sort_by_key(|q| (q.week, q.over));
    l
}

fn quest_line(q: &Quest, now: i64) -> VcLine {
    VcLine {
        name: ss(&q.name),
        sub: ss(if q.xp > 0 { format!("{} XP", fr(q.xp)) } else { String::new() }),
        value: ss(if q.over { tr!("Terminée", "Done").into() } else { format!("{} / {}", fr(q.done), fr(q.goal)) }),
        tag: ss(if q.over || q.end <= now { String::new() } else { left((q.end - now) / 1000) }),
        part: share(q.done, q.goal),
        ..Default::default()
    }
}

fn quest_sum(l: &[&Quest]) -> String {
    let over = l.iter().filter(|q| q.over).count();
    let xp: i64 = l.iter().filter(|q| !q.over).map(|q| q.xp.max(0)).sum();
    match (l.len(), over) {
        (0, _) => String::new(),
        (n, o) if n == o => tr!("Tout est terminé", "All done").into(),
        (n, o) => tf!("{o} sur {n} terminée{}, {} XP à gagner", "{o} of {n} done{:.0}, {} XP to earn", crate::lang::s(o as usize), fr(xp)),
    }
}

fn todo(c: &CompteState, cat: &Cat, out: &mut VcData) {
    let now = now_ms();
    let all = quests(&c.contracts, cat);
    let (week, day): (Vec<&Quest>, Vec<&Quest>) = all.iter().partition(|q| q.week);
    out.day = ms(day.iter().map(|q| quest_line(q, now)).collect());
    out.week = ms(week.iter().map(|q| quest_line(q, now)).collect());
    out.day_sum = ss(quest_sum(&day));
    let next = when(&c.contracts["MissionMetadata"]["WeeklyRefillTime"]);
    let more = if next > now { tf!("nouvelles missions {}", "new missions {}", left((next - now) / 1000).replacen("encore", "dans", 1)) } else { String::new() };
    out.week_sum = ss([quest_sum(&week), more].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "));
    let d = &c.daily["DailyRewards"];
    if d.is_object() {
        out.marks = ms(list(&d["Milestones"])
            .enumerate()
            .map(|(i, m)| {
                let n = if m["BonusApplied"] == true { 4 } else { int(&m["Progress"]).clamp(0, 4) };
                VcLine { name: ss(tf!("Point {}", "Checkpoint {}", i + 1)), value: ss(if n == 4 { tr!("Validé", "Done").into() } else { format!("{n} / 4") }), part: share(n, 4), ..Default::default() }
            })
            .collect());
        out.marks_left = ss(left(int(&d["RemainingLifetimeSeconds"]) - (now - c.at) / 1000));
    }
}

fn standing<'a>(c: &CompteState, p: &'a Value) -> (i64, i64, Vec<&'a Value>) {
    let mine = list(&c.contracts["Contracts"]).find(|k| low(&k["ContractDefinitionID"]) == low(&p["uuid"]));
    let steps = list(&p["content"]["chapters"]).flat_map(|x| list(&x["levels"])).collect();
    (mine.map(|m| int(&m["ProgressionLevelReached"])).unwrap_or(0).max(0), mine.map(|m| int(&m["ProgressionTowardsNextLevel"])).unwrap_or(0), steps)
}

fn step_text(steps: &[&Value], at: i64, got: i64) -> String {
    match steps.get(at as usize).map(|s| int(&s["xp"])) {
        None => tr!("Terminé", "Done").into(),
        Some(0) => tr!("Joue une partie pour commencer", "Play a game to start").into(),
        Some(next) => format!("{} / {} XP", fr(got), fr(next)),
    }
}

pub fn pass_plan(xps: &[i64], at: usize, got: i64, days: i64) -> String {
    match (xps.iter().skip(at).sum::<i64>() - got).max(0) {
        _ if at >= xps.len() => tr!("Tu as fini le passe, bravo.", "You finished the pass, well done.").into(),
        0 => String::new(),
        n if days > 0 => tf!("Il reste {} XP pour tout finir, soit environ {} XP par jour.", "{} XP left to finish everything, or about {} XP per day.", fr(n), fr((n + days - 1) / days)),
        n => tf!("Il reste {} XP pour tout finir.", "{} XP left to finish everything.", fr(n)),
    }
}

fn prize(c: &CompteState, cat: &Cat, r: &Value, sub: String) -> Option<VcItem> {
    let id = low(&r["uuid"]);
    let mut x = if r["type"] == "Currency" {
        let name = match id.as_str() {
            RP => "Radianite",
            KC => "Kingdom Credits",
            VP => "VP",
            _ => return None,
        };
        let n = int(&r["amount"]);
        VcItem { pic: ss(format!("https://media.valorant-api.com/currencies/{id}/displayicon.png")), name: ss(if n > 1 { format!("{} {name}", fr(n)) } else { name.into() }), color: tint(PLAIN), ..Default::default() }
    } else if cat.at.contains_key(&id) {
        skin_item(c, cat, &id, 0, String::new())?
    } else {
        thing_item(c, cat, "", &id, 0)?
    };
    x.star = ss("");
    x.sub = ss(sub);
    Some(x)
}

fn pass(c: &CompteState, cat: &Cat, out: &mut VcData) {
    let now = now_ms();
    let act = cat.acts.iter().find(|x| x.1 <= now && now < x.2);
    out.act_left = ss(act.map(|x| left((x.2 - now) / 1000)).unwrap_or_default());
    if let Some((x, p)) = act.and_then(|x| cat.passes.iter().find(|p| low(&p["content"]["relationUuid"]) == x.0).map(|p| (x, p))) {
        let (at, got, steps) = standing(c, p);
        let xps: Vec<i64> = steps.iter().map(|s| int(&s["xp"])).collect();
        let next = xps.get(at as usize).copied().unwrap_or(0);
        out.pass = VcLine {
            name: ss(t(&p["displayName"]).replace(" // ", ", ")),
            value: ss(at.to_string()),
            tag: ss(tf!("sur {}", "of {}", steps.len())),
            sub: ss(step_text(&steps, at, got)),
            part: if at as usize >= steps.len() { 1.0 } else { share(got, next) },
            ..Default::default()
        };
        out.pass_text = ss(pass_plan(&xps, at as usize, got, (x.2 - now + 86_399_999) / 86_400_000));
        let mut soon = steps.iter().enumerate().skip(at as usize).filter_map(|(i, s)| prize(c, cat, &s["reward"], tf!("Niveau {}", "Level {}", i + 1)));
        out.pass_next = soon.next().unwrap_or_default();
        out.extras = ms(soon.take(8).collect());
        let (mut free, mut chapters, mut n) = (vec![], vec![], 0i64);
        for (i, h) in list(&p["content"]["chapters"]).enumerate() {
            let from = n;
            let items: Vec<VcItem> = list(&h["levels"])
                .enumerate()
                .filter_map(|(k, s)| {
                    let lv = from + k as i64 + 1;
                    let mut x = prize(c, cat, &s["reward"], if at >= lv { tf!("Niveau {lv}, atteint", "Level {lv}, reached") } else { tf!("Niveau {lv}", "Level {lv}") })?;
                    x.on = at >= lv;
                    Some(x)
                })
                .collect();
            n += list(&h["levels"]).count() as i64;
            free.extend(list(&h["freeRewards"]).filter_map(|r| {
                let mut x = prize(c, cat, r, if at >= n { tf!("Niveau {n}, atteint", "Level {n}, reached") } else { tf!("Niveau {n}", "Level {n}") })?;
                x.on = at >= n;
                Some(x)
            }));
            chapters.push(VcLine { name: ss(if h["isEpilogue"] == true { tr!("Épilogue", "Epilogue").into() } else { tf!("Chapitre {}", "Chapter {}", i + 1) }), sub: ss(tf!("Niveaux {} à {n}", "Levels {} to {n}", from + 1)), items: ms(items), ..Default::default() });
        }
        out.pass_free = ms(free);
        out.lines = ms(chapters);
    }
    out.heads = ms(cat
        .passes
        .iter()
        .filter_map(|p| {
            let (from, to) = *cat.events.get(&low(&p["content"]["relationUuid"]))?;
            if now < from || now >= to {
                return None;
            }
            let (at, got, steps) = standing(c, p);
            let items = steps.iter().enumerate().filter_map(|(i, s)| {
                let mut x = prize(c, cat, &s["reward"], tf!("Niveau {}", "Level {}", i + 1))?;
                x.on = at > i as i64;
                Some(x)
            });
            Some(VcLine { name: ss(t(&p["displayName"])), sub: ss(step_text(&steps, at, got)), tag: ss(left((to - now) / 1000)), value: ss(format!("{at} / {}", steps.len())), part: share(at, steps.len() as i64), items: ms(items.collect()), ..Default::default() })
        })
        .collect());
}

fn aim(a: &App, c: &CompteState, out: &mut VcData) {
    let tiers = a.valo.d.as_ref().map(|d| d.tiers.clone()).unwrap_or_default();
    let pic = |t: i64| ss(tiers.get(&t).filter(|_| t > 2).map(|x| x.icon.as_str()).unwrap_or_default());
    let (at, rr, goal) = (int(&c.rank["tier"]), int(&c.rank["rr"]), store::load::<i64>(GOAL).unwrap_or(0));
    out.rank_name = ss(tiers.get(&at).filter(|_| at > 2).map(|x| format!("{}, {rr} RR", x.name)).unwrap_or_else(|| tr!("Non classé", "Unranked").into()));
    out.rank_pic = pic(at);
    out.goal_pic = pic(goal);
    out.goal_part = if at > 2 && goal > 2 { share(crate::valo_api::rr_total(at, rr) - 300, goal.min(25) * 100 - 300) } else { 0.0 };
}

fn progress(a: &App, c: &CompteState, cat: &Cat, out: &mut VcData) {
    let tiers = a.valo.d.as_ref().map(|d| d.tiers.clone()).unwrap_or_default();
    let now = now_ms();
    let act = cat.acts.iter().find(|x| x.1 <= now && now < x.2);
    out.act_left = ss(act.map(|x| left((x.2 - now) / 1000)).unwrap_or_default());
    let mut heads = vec![];
    let xp = &c.xp["Progress"];
    if xp.is_object() {
        heads.push(VcLine { name: ss(tr!("Niveau de compte", "Account level")), sub: ss([tf!("{} / 5\u{202f}000 XP", "{} / 5,000 XP", fr(int(&xp["XP"]))), since(&read(track_file()), &c.me, "level")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ")), value: ss(fr(int(&xp["Level"]))), part: share(int(&xp["XP"]), 5000), ..Default::default() });
    }
    if let Some(p) = act.and_then(|x| cat.passes.iter().find(|p| low(&p["content"]["relationUuid"]) == x.0)) {
        let (at, got, steps) = standing(c, p);
        heads.push(VcLine { name: ss(tr!("Passe de combat", "Battle pass")), sub: ss(step_text(&steps, at, got)), value: ss(format!("{at} / {}", steps.len())), part: share(at, steps.len() as i64), ..Default::default() });
        out.extras = ms(steps.iter().enumerate().skip(at as usize).filter_map(|(i, s)| prize(c, cat, &s["reward"], tf!("Niveau {}", "Level {}", i + 1))).take(6).collect());
    }
    let day = list(&c.daily["DailyRewards"]["Milestones"]).map(|m| if m["BonusApplied"] == true { 4 } else { int(&m["Progress"]).min(4) }).sum::<i64>();
    if c.daily["DailyRewards"].is_object() {
        heads.push(VcLine { name: ss(tr!("Récompense du jour", "Daily reward")), sub: ss(left(int(&c.daily["DailyRewards"]["RemainingLifetimeSeconds"]) - (now - c.at) / 1000)), value: ss(format!("{} / 4", day / 4)), part: share(day, 16), ..Default::default() });
    }
    if let Some(o) = c.owned.get(AGENT) {
        let n = cat.agents.iter().filter(|(id, x)| x.3 || o.contains(*id)).count() as i64;
        let all = cat.agents.len() as i64;
        heads.push(VcLine { name: ss(tr!("Agents débloqués", "Agents unlocked")), sub: ss(if n == all { tr!("Tous à toi", "All yours").into() } else { tf!("{} à débloquer", "{} to unlock", all - n) }), value: ss(format!("{n} / {all}")), part: share(n, all), ..Default::default() });
    }
    out.heads = ms(heads);
    let got = act.map(|x| &c.honors["tempS"][x.0.as_str()]["tempA"]).unwrap_or(&Value::Null);
    if got.is_object() {
        out.honors = ms(HONORS
            .iter()
            .map(|(id, name)| {
                let (n, best) = (int(&got[*id]["tempC"]), got[*id]["tempB"].as_f64().unwrap_or(0.0));
                let best = if name.0 == "Tirs à la tête" { crate::text::pct0(best) } else { fr(best.round() as i64) };
                VcItem { name: ss(*name), price: ss(format!("×{n}")), sub: ss(if n > 0 { tf!("Record {best}", "Best {best}") } else { tr!("Pas encore", "Not yet").into() }), on: n > 0, ..Default::default() }
            })
            .collect());
    }
    let goal: i64 = store::load(GOAL).unwrap_or(0);
    let label = |t: i64| tiers.get(&t).map(|x| x.name.clone()).unwrap_or_default();
    out.goal = ss(if goal > 2 { label(goal) } else { tr!("Choisir un rang", "Choose a rank").into() });
    out.goals = ms((3..=27).filter(|t| !label(*t).is_empty()).map(|t| opt(format!("vc-goal:{t}"), label(t), t == goal)).collect());
    let at = int(&c.rank["tier"]);
    let earned: Vec<i64> = list(&c.rank["earned"]).map(int).collect();
    out.goal_text = ss(match (goal > 2, at > 2) {
        (false, _) => tr!("Choisis le rang que tu vises cet acte.", "Choose the rank you are aiming for this act.").into(),
        (_, false) => tr!("Tu n'es pas encore classé cet acte. Termine tes parties de placement.", "You aren't ranked yet this act. Finish your placement games.").into(),
        _ if goal > 24 => tr!("À partir d'Immortel, le rang dépend aussi du classement de ta région.", "From Immortal, the rank also depends on your region's leaderboard.").into(),
        _ => pace(goal * 100 - crate::valo_api::rr_total(at, int(&c.rank["rr"])), &earned),
    });
    out.lines = ms(quests(&c.contracts, cat)
        .iter()
        .map(|q| {
            let l = quest_line(q, now);
            VcLine { sub: if q.week { ss(tf!("Hebdomadaire, {}", "Weekly, {}", l.sub)) } else { l.sub.clone() }, ..l }
        })
        .collect());
    let mut l: Vec<(i64, VcLine)> = vec![];
    let mut rest = vec![];
    for b in list(&c.mastery["Bonsais"]) {
        let Some((name, pic, color, _)) = cat.agents.get(&low(&b["BonsaiID"])) else { continue };
        let f = &b["Flourish"];
        let pts = int(&f["Points"]);
        if pts == 0 {
            rest.push(VcItem { pic: ss(pic), name: ss(name), act: ss(format!("go:v-maitrise/{}", low(&b["BonsaiID"]))), color: tint(PLAIN), ..Default::default() });
            continue;
        }
        let lv = int(&f["ShortLevel"]);
        let next = to_next(lv, pts);
        let part = (lv as f32 + next.map(|(a, b)| a as f32 / b as f32).unwrap_or(0.0)).min(10.0);
        let sub = match next {
            Some((a, b)) => tf!("{} / {} points avant le niveau {}", "{} / {} points before level {}", fr(a), fr(b), lv + 1),
            None => tf!("{} points cet acte", "{} points this act", fr(pts)),
        };
        l.push((pts, VcLine { act: ss(format!("go:v-maitrise/{}", low(&b["BonsaiID"]))), pic: ss(pic), art: ss(format!("https://media.valorant-api.com/agents/{}/fullportrait.png", low(&b["BonsaiID"]))), name: ss(name), sub: ss(sub), value: ss(int(&f["LongLevel"]).to_string()), tag: ss(tf!("Niveau d'acte {lv}", "Act level {lv}")), part, color: tint(u32::from_str_radix(color, 16).unwrap_or(PLAIN)), ..Default::default() }));
    }
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    rest.sort_by(|a: &VcItem, b| a.name.cmp(&b.name));
    out.mastery = ms(l.into_iter().map(|x| x.1).collect());
    out.friends = ms(rest);
}

pub fn rewards(level: i64) -> Vec<VcLine> {
    REWARDS
        .iter()
        .map(|(at, l)| VcLine {
            name: ss(tf!("Maîtrise {at}", "Mastery {at}")),
            tag: ss(if level >= *at { tr!("Débloqué", "Unlocked").into() } else { tf!("Encore {} {}", "{} {} to go", at - level, if at - level > 1 { tr!("niveaux", "levels") } else { tr!("niveau", "level") }) }),
            sub: ss(tf!("{} Kingdom Credits en tout", "{} Kingdom Credits in total", fr(l.iter().map(|x| x.1).sum::<i64>()))),
            part: if level >= *at { 1.0 } else { 0.0 },
            items: ms(l.iter().map(|(n, p)| VcItem { name: ss(*n), price: ss(fr(*p)), on: level >= *at, ..Default::default() }).collect()),
            ..Default::default()
        })
        .collect()
}

fn agent(c: &CompteState, cat: &Cat, id: &str, out: &mut VcData) {
    let me = format!("go:v-maitrise/{id}");
    let Some((name, pic, color, _)) = cat.agents.get(id) else {
        out.error = ss(tr!("Cet agent est introuvable.", "This agent can't be found."));
        return;
    };
    let known = slint::Model::iter(&out.mastery).find(|l| l.act == me.as_str());
    let line = known.unwrap_or_else(|| VcLine { pic: ss(pic), art: ss(format!("https://media.valorant-api.com/agents/{id}/fullportrait.png")), name: ss(name), sub: ss(tr!("Pas encore joué cet acte", "Not played yet this act")), value: ss("0"), tag: ss(tr!("Niveau d'acte 0", "Act level 0")), color: tint(u32::from_str_radix(color, 16).unwrap_or(PLAIN)), ..Default::default() });
    let f = list(&c.mastery["Bonsais"]).find(|b| low(&b["BonsaiID"]) == id).map(|b| b["Flourish"].clone()).unwrap_or(Value::Null);
    let at = int(&f["ShortLevel"]);
    out.extras = ms(PORTRAITS.iter().map(|(lv, pts)| VcItem { pic: ss(pic), name: ss(tf!("Niveau d'acte {lv}", "Act level {lv}")), sub: ss(format!("{} points", fr(*pts))), on: at >= *lv, ..Default::default() }).collect());
    out.lines = ms(rewards(int(&f["LongLevel"])));
    out.mastery = ms(vec![VcLine { act: ss(format!("go:v-agent/{id}")), ..line }]);
}

pub fn render(a: &mut App) {
    let page = a.page();
    if !a.compte.ready || !PAGES.contains(&page.as_str()) {
        return;
    }
    let c = &a.compte;
    let mut out = VcData { error: ss(&c.err), login: c.login, busy: c.busy, who: ss(&c.who), linked: crate::riot_web::account().is_some(), ..Default::default() };
    if let (Some(cat), false, true) = (c.cat.clone(), c.login, c.err.is_empty()) {
        match page.as_str() {
            "v-boutique" => shop(c, &cat, &mut out),
            "v-equipement" => dress(c, &cat, &mut out),
            "v-groupe" => group(a, c, &mut out),
            "v-missions" => todo(c, &cat, &mut out),
            "v-passe" => pass(c, &cat, &mut out),
            "v-objectifs" => {
                progress(a, c, &cat, &mut out);
                aim(a, c, &mut out);
            }
            "v-maitrise" => {
                progress(a, c, &cat, &mut out);
                agent(c, &cat, a.route().split('/').nth(1).unwrap_or_default(), &mut out);
            }
            _ => progress(a, c, &cat, &mut out),
        }
    }
    let guest = page == "v-profil" && (out.login || !out.error.is_empty());
    a.data().set_vc(out);
    if guest && a.valo.tab == "apercu" && !a.compte.asked {
        a.compte.asked = true;
        a.valo.tab = "parties".into();
        crate::page_valo::render_profile(a, false);
    }
}

fn change(a: &mut App, done: &'static str, f: impl FnOnce(&mut Value) + Send + 'static) {
    if a.compte.busy || a.compte.loadout.is_null() {
        return;
    }
    a.compte.busy = true;
    render(a);
    let (gen, me) = (a.gen, a.compte.me.clone());
    spawn(async move {
        let path = format!("/personalization/v3/players/{me}/playerloadout");
        let r = async {
            let old = valo("pd", "GET", &path, None).await?;
            let mut new = old.clone();
            f(&mut new);
            let back = valo("pd", "PUT", &path, Some(new.clone())).await?;
            Ok::<_, String>((old, if back["Guns"].is_array() { back } else { new }))
        }
        .await;
        on_ui(move |a| {
            a.compte.busy = false;
            match r {
                Ok((old, new)) => {
                    a.compte.undo = old;
                    a.compte.loadout = new;
                    a.toast(done);
                }
                Err(e) => a.toast(friendly_error(&e)),
            }
            if a.gen == gen {
                render(a);
            }
        });
    });
}

fn set_gun(v: &mut Value, gun: &str, with: &[(&str, &str)]) {
    for g in v["Guns"].as_array_mut().into_iter().flatten().filter(|g| low(&g["ID"]) == gun) {
        for (k, x) in with {
            g[*k] = json!(x);
        }
    }
}

pub fn copy_look(to: &mut Value, from: &Value) {
    for k in ["Guns", "ActiveExpressions"] {
        if from[k].is_array() {
            to[k] = from[k].clone();
        }
    }
    for k in ["PlayerCardID", "PlayerTitleID"] {
        if from["Identity"][k].is_string() {
            to["Identity"][k] = from["Identity"][k].clone();
        }
    }
}

fn in_party(a: &mut App, method: &'static str, path: String, body: Option<Value>, done: &'static str) {
    if a.compte.busy {
        return;
    }
    a.compte.busy = true;
    render(a);
    let (gen, me) = (a.gen, a.compte.me.clone());
    spawn(async move {
        let r = valo("glz", method, &path, body).await;
        let p = party(&me).await;
        let names = party_names(&p).await;
        on_ui(move |a| {
            a.compte.busy = false;
            match r {
                Ok(_) if !done.is_empty() => a.toast(done),
                Ok(_) => {}
                Err(e) => a.toast(friendly_error(&e)),
            }
            if a.gen == gen {
                take(&mut a.compte, json!({"party": p}), names);
                render(a);
            }
        });
    });
}

fn invite(a: &mut App, id: &str) {
    let party = t(&a.compte.party["ID"]);
    match id.split_once('#').map(|(n, g)| (n.trim(), g.trim())).filter(|(n, g)| !n.is_empty() && !g.is_empty()) {
        Some((n, g)) => in_party(a, "POST", format!("/parties/v1/parties/{party}/invites/name/{}/tag/{}", enc(n), enc(g)), None, tr!("Invitation envoyée", "Invite sent")),
        None => a.toast(tr!("Écris le pseudo complet, par exemple Nom#EUW", "Type the full name, for example Name#EUW")),
    }
}

pub fn action(a: &mut App, key: &str) -> bool {
    if !key.starts_with("vc-") {
        return false;
    }
    let (k, v) = key.split_once(':').unwrap_or((key, ""));
    let v = v.to_string();
    let base = format!("/parties/v1/parties/{}", t(&a.compte.party["ID"]));
    let gun = a.compte.pick.clone();
    match k {
        "vc-login" => {
            a.toast(tr!("Connecte-toi dans la fenêtre de Riot. Kairo ne voit pas ton mot de passe.", "Sign in in the Riot window. Kairo doesn't see your password."));
            spawn(async {
                let r = crate::riot_web::login().await;
                on_ui(move |a| match r {
                    Ok(x) => {
                        crate::public::remember_valo(&x.puuid, &x.name, &x.tag);
                        a.toast(tf!("Connecté : {}#{}", "Signed in: {}#{}", x.name, x.tag));
                        a.reload();
                    }
                    Err(e) if e == "CONNEXION_ANNULEE" => a.toast(tr!("Connexion annulée", "Sign-in canceled")),
                    Err(e) if e == "CONNEXION_EN_COURS" => a.toast(tr!("La fenêtre de connexion est déjà ouverte", "The sign-in window is already open")),
                    Err(e) => a.toast(friendly_error(&e)),
                });
            });
        }
        "vc-logout" => {
            let r = crate::riot_web::logout();
            a.toast(if r.is_ok() { tr!("Compte Riot déconnecté", "Riot account signed out") } else { tr!("Compte déconnecté, mais des fichiers restent. Réessaie.", "Account signed out, but some files remain. Try again.") });
            a.reload();
        }
        "vc-refresh" => a.reload(),
        "vc-pack" => {
            a.compte.pick = v;
            render(a);
        }
        "vc-wish" => {
            let mut l = wishes();
            if l.contains(&v) {
                l.retain(|x| *x != v);
            } else {
                l.insert(0, v);
            }
            store::save(WISH, &l);
            render(a);
        }
        "vc-wq" => {
            a.compte.wq = v;
            render(a);
        }
        "vc-q" => {
            a.compte.q = v;
            a.compte.shown = STEP;
            render(a);
        }
        "vc-more" => {
            a.compte.shown += STEP;
            render(a);
        }
        "vc-gun" | "vc-pick" | "vc-slot" => {
            let to = if k == "vc-slot" { format!("slot{v}") } else { v };
            a.compte.pick = if gun == to { String::new() } else { to };
            a.compte.skin.clear();
            a.compte.q.clear();
            a.compte.shown = STEP;
            a.data().set_vc_q(ss(""));
            render(a);
        }
        "vc-tab" => {
            a.compte.skin = v;
            a.compte.shown = STEP;
            render(a);
        }
        "vc-wear" => {
            let Some(cat) = a.compte.cat.clone() else { return true };
            let Some(s) = cat.at.get(&v).map(|i| cat.skins[*i].clone()) else { return true };
            let level = best_level(&a.compte, &s).id.clone();
            change(a, tr!("Skin équipé", "Skin equipped"), move |l| set_gun(l, &gun, &[("SkinID", &s.id), ("SkinLevelID", &level), ("ChromaID", &s.chromas[0].id)]));
        }
        "vc-level" if has(&a.compte, SKIN, &v) => change(a, tr!("Niveau équipé", "Level equipped"), move |l| set_gun(l, &gun, &[("SkinLevelID", &v)])),
        "vc-level" => a.toast(tr!("Tu n'as pas encore débloqué ce niveau", "You haven't unlocked this level yet")),
        "vc-chroma" => {
            let Some(cat) = a.compte.cat.clone() else { return true };
            let Some(s) = cat.at.get(&v).map(|i| cat.skins[*i].clone()) else { return true };
            if s.chromas[0].id != v && !has(&a.compte, CHROMA, &v) {
                a.toast(tr!("Tu n'as pas encore débloqué cette variante", "You haven't unlocked this variant yet"));
                return true;
            }
            let top = best_level(&a.compte, &s).id.clone();
            let plain = s.chromas[0].id == v;
            change(a, tr!("Variante équipée", "Variant equipped"), move |l| set_gun(l, &gun, &if plain { vec![("ChromaID", v.as_str())] } else { vec![("ChromaID", v.as_str()), ("SkinLevelID", top.as_str())] }));
        }
        "vc-buddy" => {
            let Some(cat) = a.compte.cat.clone() else { return true };
            let used: Vec<String> = list(&a.compte.loadout["Guns"]).filter(|g| low(&g["ID"]) != gun).map(|g| t(&g["CharmInstanceID"])).collect();
            let same: Vec<&(String, String, String)> = a.compte.charms.iter().filter(|x| x.0 == v).collect();
            let Some((_, one, level)) = same.iter().find(|x| !used.contains(&x.1)).or(same.first()).map(|x| (*x).clone()) else { return true };
            let charm = cat.buddies.get(&v).cloned().unwrap_or_default();
            change(a, tr!("Porte-bonheur équipé", "Buddy equipped"), move |l| {
                for g in l["Guns"].as_array_mut().into_iter().flatten().filter(|g| t(&g["CharmInstanceID"]) == one) {
                    for k in ["CharmInstanceID", "CharmID", "CharmLevelID"] {
                        g.as_object_mut().map(|o| o.remove(k));
                    }
                }
                set_gun(l, &gun, &[("CharmInstanceID", &one), ("CharmID", &charm), ("CharmLevelID", &level)]);
            });
        }
        "vc-card" => change(a, tr!("Bannière équipée", "Card equipped"), move |l| l["Identity"]["PlayerCardID"] = json!(v)),
        "vc-title" => change(a, tr!("Titre équipé", "Title equipped"), move |l| l["Identity"]["PlayerTitleID"] = json!(v)),
        "vc-spray" | "vc-flex" => {
            let Some(i) = gun.strip_prefix("slot").and_then(|x| x.parse::<usize>().ok()) else { return true };
            let kind = if k == "vc-spray" { SPRAY } else { FLEX };
            change(a, tr!("Roue mise à jour", "Wheel updated"), move |l| {
                if let Some(x) = l["ActiveExpressions"].get_mut(i) {
                    *x = json!({"TypeID": kind, "AssetID": v});
                }
            });
        }
        "vc-undo" => {
            let old = a.compte.undo.clone();
            change(a, tr!("Équipement précédent remis", "Previous loadout restored"), move |l| copy_look(l, &old));
        }
        "vc-random" => {
            let Some(cat) = a.compte.cat.clone() else { return true };
            let mut seed = now_ms() as u64;
            let mut set = vec![];
            for (n, g) in cat.guns.iter().enumerate() {
                let l: Vec<&Skin> = mine(&a.compte, &cat, n).filter(|s| s.id != g.base).collect();
                if l.is_empty() {
                    continue;
                }
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let s = l[(seed >> 33) as usize % l.len()];
                set.push((g.id.clone(), s.id.clone(), best_level(&a.compte, s).id.clone(), s.chromas[0].id.clone()));
            }
            change(a, tr!("Équipement tiré au hasard", "Loadout randomized"), move |l| set.iter().for_each(|(g, s, lv, c)| set_gun(l, g, &[("SkinID", s), ("SkinLevelID", lv), ("ChromaID", c)])));
        }
        "vc-save" => {
            let all = read(looks_file());
            let mut l: Vec<Value> = list(&all).cloned().collect();
            let n = l.iter().filter(|p| p["me"] == a.compte.me.as_str()).count() + 1;
            l.push(json!({"id": now_ms().to_string(), "me": a.compte.me, "name": tf!("Tenue {n}", "Outfit {n}"), "loadout": a.compte.loadout}));
            crate::net::write_json(&looks_file(), &json!(l));
            a.toast(tf!("Tenue {n} enregistrée", "Outfit {n} saved"));
            render(a);
        }
        "vc-look" => {
            let all = read(looks_file());
            let Some(from) = list(&all).find(|p| p["id"] == v.as_str()).map(|p| p["loadout"].clone()) else { return true };
            change(a, tr!("Tenue équipée", "Outfit equipped"), move |l| copy_look(l, &from));
        }
        "vc-drop" => {
            let l: Vec<Value> = list(&read(looks_file())).filter(|p| p["id"] != v.as_str()).cloned().collect();
            crate::net::write_json(&looks_file(), &json!(l));
            render(a);
        }
        "vc-queue" => in_party(a, "POST", format!("{base}/queue"), Some(json!({"queueId": v})), tr!("Mode changé", "Mode changed")),
        "vc-play" => {
            let on = a.compte.party["State"] == "MATCHMAKING";
            in_party(a, "POST", format!("{base}/matchmaking/{}", if on { "leave" } else { "join" }), None, if on { tr!("Recherche arrêtée", "Search stopped") } else { tr!("Recherche lancée", "Search started") });
        }
        "vc-ready" => {
            let me = a.compte.me.clone();
            let on = list(&a.compte.party["Members"]).any(|m| m["Subject"] == me.as_str() && m["IsReady"] == true);
            in_party(a, "POST", format!("{base}/members/{me}/setReady"), Some(json!({"ready": !on})), "");
        }
        "vc-open" => {
            let to = if a.compte.party["Accessibility"] == "OPEN" { "CLOSED" } else { "OPEN" };
            in_party(a, "POST", format!("{base}/accessibility"), Some(json!({"accessibility": to})), "");
        }
        "vc-code" => {
            let on = !t(&a.compte.party["InviteCode"]).is_empty();
            in_party(a, if on { "DELETE" } else { "POST" }, format!("{base}/invitecode"), None, "");
        }
        "vc-copy" => {
            let code = t(&a.compte.party["InviteCode"]);
            let ok = arboard::Clipboard::new().and_then(|mut c| c.set_text(code)).is_ok();
            a.toast(if ok { tr!("Code copié", "Code copied") } else { tr!("Impossible de copier", "Can't copy") });
        }
        "vc-goal" => {
            store::save(GOAL, &v.parse::<i64>().unwrap_or(0));
            render(a);
        }
        "vc-invite" => a.compte.invite = v,
        "vc-invite-go" => {
            let id = a.compte.invite.clone();
            invite(a, &id);
        }
        "vc-ask" => invite(a, &v),
        "vc-join" => a.compte.code = v,
        "vc-join-go" => {
            let code = a.compte.code.trim().to_uppercase();
            if !code.is_empty() {
                in_party(a, "POST", format!("/parties/v1/players/joinbycode/{}", enc(&code)), None, tr!("Groupe rejoint", "Party joined"));
            }
        }
        _ => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn racks_follow_the_game() {
        let g = |name: &str, kind: &str, cost: i64| Gun { name: name.into(), kind: kind.into(), cost, ..Default::default() };
        let guns = [g("Vandal", "Rifle", 2900), g("Phantom", "Rifle", 2900), g("Bulldog", "Rifle", 2050), g("Mêlée", "Melee", 0), g("Classic", "Sidearm", 0), g("Neuf", "Laser", 1)];
        let r = racks(&guns);
        assert_eq!(r[2], vec![("Fusils", vec![2, 1, 0])]);
        assert_eq!(r[1], vec![("Mêlée", vec![3])]);
        assert_eq!(r[3], vec![("Autres", vec![5])]);
    }

    #[test]
    fn mastery_steps_match_the_game() {
        assert_eq!(to_next(6, 66813), Some((10713, 15800)));
        assert_eq!(to_next(5, 50699), Some((8399, 13800)));
        assert_eq!(to_next(1, 6428), Some((4428, 8500)));
        assert_eq!(to_next(0, 1231), Some((1231, 2000)));
        assert!(to_next(11, 241665).is_none() && to_next(3, 20000).is_none() && to_next(4, 40000).is_none());
    }

    #[test]
    fn looks_only_touch_what_they_should() {
        let mut to = json!({"Incognito": true, "Version": 9, "Guns": [{"ID": "A", "SkinID": "x"}], "Identity": {"PlayerCardID": "c1", "HideAccountLevel": true}});
        copy_look(&mut to, &json!({"Incognito": false, "Version": 1, "Guns": [{"ID": "A", "SkinID": "y"}], "Identity": {"PlayerCardID": "c2", "HideAccountLevel": false}}));
        assert_eq!(to, json!({"Incognito": true, "Version": 9, "Guns": [{"ID": "A", "SkinID": "y"}], "Identity": {"PlayerCardID": "c2", "HideAccountLevel": true}}));
        set_gun(&mut to, "a", &[("SkinID", "z")]);
        assert_eq!(to["Guns"][0]["SkinID"], "z");
    }

    #[test]
    fn shop_days_are_kept_once() {
        let d = add_day(&json!([]), "me", 3_600_000 * 24, &["a".into()]);
        let d = add_day(&d, "me", 3_600_000 * 24 + 60_000, &["a".into()]);
        assert_eq!(d.as_array().unwrap().len(), 1);
        assert_eq!(add_day(&d, "me", 3_600_000 * 48, &["b".into()]).as_array().unwrap().len(), 2);
        assert_eq!((left(90), left(25_000), left(600_000)), ("encore 1 min".into(), "encore 6 h 56".into(), "encore 6 j 22 h".into()));
        assert_eq!(enc("T1 é#"), "T1%20%C3%A9%23");
    }

    #[test]
    fn progress_is_followed_day_by_day() {
        let l = note_day(&json!([]), "me", 10, &json!({"level": 5}));
        let l = note_day(&l, "me", 10, &json!({"vp": 100}));
        assert_eq!(l, json!([{"me": "me", "day": 10, "level": 5, "vp": 100}]));
        let l = note_day(&l, "me", 12, &json!({"level": 8}));
        assert!(since(&l, "me", "level").starts_with("+3 depuis le ") && since(&l, "me", "vp").is_empty() && since(&l, "x", "level").is_empty());
        assert!(pace(100, &[20, 20, -10]).contains("10 parties") && pace(0, &[]).contains("atteint") && pace(50, &[-10]).contains("perds"));
    }

    #[test]
    fn quests_are_split_and_summed() {
        let mut cat = Cat::default();
        cat.missions.insert("d".into(), ("Jour".into(), 2000, 10, false));
        cat.missions.insert("w".into(), ("Semaine".into(), 15000, 100, true));
        let l = quests(&json!({"Missions": [{"ID": "W", "Objectives": {"o": 25}, "Complete": false}, {"ID": "D", "Objectives": {"o": 0}, "Complete": true}, {"ID": "inconnue"}]}), &cat);
        assert_eq!(l.iter().map(|q| (q.name.as_str(), q.done, q.over)).collect::<Vec<_>>(), [("Jour", 10, true), ("Semaine", 25, false)]);
        assert_eq!(quest_line(&l[1], 0).part, 0.25);
        assert_eq!(quest_sum(&[&l[0]]), "Tout est terminé");
        assert!(quest_sum(&l.iter().collect::<Vec<_>>()).starts_with("1 sur 2 terminée, 15"));
    }

    #[test]
    fn pass_and_party_say_where_you_are() {
        assert_eq!(pass_plan(&[0, 200, 300], 1, 50, 3), "Il reste 450 XP pour tout finir, soit environ 150 XP par jour.");
        assert_eq!(pass_plan(&[0, 200], 2, 0, 3), "Tu as fini le passe, bravo.");
        let p = json!({"uuid": "P", "content": {"chapters": [{"levels": [{"xp": 0}, {"xp": 200}]}]}});
        let c = CompteState { contracts: json!({"Contracts": [{"ContractDefinitionID": "p", "ProgressionLevelReached": 1, "ProgressionTowardsNextLevel": 50}]}), ..Default::default() };
        let (at, got, steps) = standing(&c, &p);
        assert_eq!((at, got, step_text(&steps, at, got)), (1, 50, "50 / 200 XP".to_string()));
        assert_eq!(party_state(true, 0, true, 83).0, "Recherche en cours");
        assert_eq!(party_state(false, 2, true, 0).0, "En attente de 2 joueurs");
        assert_eq!(party_state(false, 0, false, 0).0, "Prêt à jouer");
    }

    #[test]
    fn friends_in_the_game_come_first() {
        let l = json!([{"puuid": "a", "game_name": "Zed", "game_tag": "1"}, {"puuid": "b", "game_name": "Ana", "game_tag": "2"}]);
        let f = parse_friends(&l, &json!([{"puuid": "a", "product": "valorant", "private": ""}, {"puuid": "b", "product": "league_of_legends", "private": ""}]));
        assert_eq!(f.iter().map(|x| (x.name.as_str(), x.online)).collect::<Vec<_>>(), [("Zed", true), ("Ana", false)]);
    }
}
