use crate::net::{json_url, valo};
use crate::store;
use crate::text::now_ms;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::OnceCell;

#[derive(Clone, Debug, Default)]
pub struct Agent {
    pub name: String,
    pub icon: String,
    pub portrait: String,
    pub role: String,
    pub role_icon: String,
    pub text: String,
    pub back: String,
    pub tint: String,
    pub abilities: Vec<(String, String, String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct MapInfo {
    pub url: String,
    pub name: String,
    pub icon: String,
    pub splash: String,
    pub mini: String,
    pub sites: String,
    pub coef: [f64; 4],
    pub callouts: Vec<(f64, f64, String)>,
}

impl MapInfo {
    pub fn place(&self, x: f64, y: f64) -> (f64, f64) {
        let [xm, xa, ym, ya] = self.coef;
        (y * xm + xa, x * ym + ya)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Arm {
    pub id: String,
    pub name: String,
    pub pic: String,
    pub kind: String,
    pub cost: i64,
    pub rate: f64,
    pub mag: i64,
    pub reload: f64,
    pub ranges: Vec<(i64, i64, f64, f64, f64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub pic: String,
    pub weapon: String,
    pub tier: String,
    pub levels: Vec<String>,
    pub chromas: Vec<(String, String, String)>,
    pub video: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Tier {
    pub name: String,
    pub icon: String,
    pub color: String,
    pub up: String,
    pub down: String,
}

#[derive(Clone, Debug, Default)]
pub struct VD {
    pub acts: Vec<(String, String, String)>,
    pub agents: HashMap<String, Agent>,
    pub maps: HashMap<String, (String, String, String)>,
    pub tiers: HashMap<i64, Tier>,
    pub weapons: HashMap<String, (String, String)>,
    pub places: HashMap<String, MapInfo>,
    pub arms: Vec<Arm>,
    pub skins: Vec<Skin>,
    pub plain: HashMap<String, String>,
}

fn s(x: &Value) -> String {
    x.as_str().unwrap_or_default().to_string()
}

fn title(t: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for c in t.to_lowercase().chars() {
        if start {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        start = c.is_whitespace();
    }
    out
}

pub fn parse_vd(a: &Value, m: &Value, t: &Value, w: &Value) -> VD {
    let mut d = VD::default();
    for x in a.as_array().into_iter().flatten() {
        let abilities = x["abilities"].as_array().into_iter().flatten().map(|b| (slot_key(b["slot"].as_str().unwrap_or_default()).to_string(), s(&b["displayName"]), s(&b["description"]), s(&b["displayIcon"]))).collect();
        d.agents.insert(
            s(&x["uuid"]).to_lowercase(),
            Agent {
                name: s(&x["displayName"]),
                icon: s(&x["displayIcon"]),
                portrait: s(&x["fullPortrait"]),
                role: s(&x["role"]["displayName"]),
                role_icon: s(&x["role"]["displayIcon"]),
                text: s(&x["description"]),
                back: s(&x["background"]),
                tint: x["backgroundGradientColors"][0].as_str().unwrap_or_default().chars().take(6).collect(),
                abilities,
            },
        );
    }
    for x in m.as_array().into_iter().flatten() {
        d.maps.insert(s(&x["mapUrl"]), (s(&x["displayName"]), s(&x["listViewIcon"]), s(&x["splash"])));
        if let Some(sites) = x["tacticalDescription"].as_str() {
            let f = |k: &str| x[k].as_f64().unwrap_or(0.0);
            let mut info = MapInfo { url: s(&x["mapUrl"]), name: s(&x["displayName"]), icon: s(&x["listViewIcon"]), splash: s(&x["splash"]), mini: s(&x["displayIcon"]), sites: sites.into(), coef: [f("xMultiplier"), f("xScalarToAdd"), f("yMultiplier"), f("yScalarToAdd")], callouts: vec![] };
            info.callouts = x["callouts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    let (px, py) = info.place(c["location"]["x"].as_f64().unwrap_or(0.0), c["location"]["y"].as_f64().unwrap_or(0.0));
                    let zone = c["superRegionName"].as_str().filter(|z| z.chars().count() == 1).map(|z| format!("{z} ")).unwrap_or_default();
                    (px, py, format!("{zone}{}", s(&c["regionName"])))
                })
                .fold(vec![], |mut kept: Vec<(f64, f64, String)>, c| {
                    if !kept.iter().any(|k| (k.0 - c.0).abs() < 0.12 && (k.1 - c.1).abs() < 0.03) {
                        kept.push(c);
                    }
                    kept
                });
            d.places.insert(s(&x["uuid"]).to_lowercase(), info);
        }
    }
    let last = t.as_array().and_then(|l| l.last()).cloned().unwrap_or(Value::Null);
    for x in last["tiers"].as_array().into_iter().flatten() {
        let color = s(&x["color"]);
        let icon = x["smallIcon"].as_str().or(x["largeIcon"].as_str()).unwrap_or_default().to_string();
        d.tiers.insert(x["tier"].as_i64().unwrap_or(0), Tier { name: title(&s(&x["tierName"])), icon, color: color.chars().take(6).collect(), up: s(&x["rankTriangleUpIcon"]), down: s(&x["rankTriangleDownIcon"]) });
    }
    for x in w.as_array().into_iter().flatten() {
        let icon = x["killStreamIcon"].as_str().or(x["displayIcon"].as_str()).unwrap_or_default().to_string();
        let id = s(&x["uuid"]).to_lowercase();
        d.weapons.insert(id.clone(), (s(&x["displayName"]), icon));
        let st = &x["weaponStats"];
        let hit = |r: &Value, k: &str| r[k].as_f64().unwrap_or(0.0) * st["shotgunPelletCount"].as_f64().unwrap_or(1.0).max(1.0);
        d.arms.push(Arm {
            id: id.clone(),
            name: s(&x["displayName"]),
            pic: s(&x["displayIcon"]),
            kind: x["shopData"]["categoryText"].as_str().unwrap_or(tr!("Mêlée", "Melee")).to_string(),
            cost: x["shopData"]["cost"].as_i64().unwrap_or(0),
            rate: st["fireRate"].as_f64().unwrap_or(0.0),
            mag: st["magazineSize"].as_i64().unwrap_or(0),
            reload: st["reloadTimeSeconds"].as_f64().unwrap_or(0.0),
            ranges: st["damageRanges"].as_array().into_iter().flatten().map(|r| (r["rangeStartMeters"].as_f64().unwrap_or(0.0) as i64, r["rangeEndMeters"].as_f64().unwrap_or(0.0) as i64, hit(r, "headDamage"), hit(r, "bodyDamage"), hit(r, "legDamage"))).collect(),
        });
        for k in x["skins"].as_array().into_iter().flatten() {
            if !k["contentTierUuid"].is_string() {
                d.plain.insert(s(&k["uuid"]).to_lowercase(), s(&k["displayName"]));
                continue;
            }
            let chromas = k["chromas"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    let name = c["displayName"].as_str().unwrap_or_default().split('\n').next_back().unwrap_or_default().trim_matches(['(', ')']).to_string();
                    (s(&c["uuid"]).to_lowercase(), name, c["fullRender"].as_str().or(c["displayIcon"].as_str()).unwrap_or_default().to_string())
                })
                .collect();
            let levels: Vec<String> = k["levels"].as_array().into_iter().flatten().map(|l| s(&l["uuid"]).to_lowercase()).collect();
            let pic = k["chromas"][0]["fullRender"].as_str().or(k["displayIcon"].as_str()).or(k["levels"][0]["displayIcon"].as_str()).unwrap_or_default().to_string();
            d.skins.push(Skin { id: s(&k["uuid"]).to_lowercase(), name: s(&k["displayName"]), pic, weapon: id.clone(), tier: s(&k["contentTierUuid"]).to_lowercase(), levels, chromas, video: crate::video::has(k) });
        }
    }
    d
}

fn slot_key(slot: &str) -> &'static str {
    match slot {
        "Grenade" => "C",
        "Ability1" => "A",
        "Ability2" => "E",
        "Ultimate" => "X",
        _ => tr!("Passif", "Passive"),
    }
}

pub async fn v_owned(puuid: &str) -> Result<HashSet<String>, String> {
    let r = valo("pd", "GET", &format!("/store/v1/entitlements/{puuid}/e7c63390-eda7-46e0-bb7a-a6abdacd2433"), None).await?;
    let list = r["Entitlements"].as_array().or(r["EntitlementsByTypes"][0]["Entitlements"].as_array()).ok_or(tr!("collection illisible", "collection unreadable"))?;
    Ok(list.iter().map(|x| s(&x["ItemID"]).to_lowercase()).collect())
}

pub async fn vdata() -> Result<Arc<VD>, String> {
    static CELL: [OnceCell<Arc<VD>>; 2] = [const { OnceCell::const_new() }; 2];
    CELL[crate::lang::en() as usize].get_or_try_init(|| async {
        let get = |p: &'static str| async move { json_url(&format!("https://valorant-api.com/v1/{p}language={}", crate::lang::valorant())).await.map(|j| j["data"].clone()) };
        let (a, m, t, w, acts) = tokio::join!(get("agents?isPlayableCharacter=true&"), get("maps?"), get("competitivetiers?"), get("weapons?"), get("seasons?"));
        let mut d = parse_vd(&a?, &m?, &t?, &w.unwrap_or(Value::Null));
        d.acts = parse_acts(&acts.unwrap_or(Value::Null));
        Ok::<_, String>(Arc::new(d))
    })
    .await
    .cloned()
}

pub fn parse_acts(x: &Value) -> Vec<(String, String, String)> {
    let mut out: Vec<_> = x.as_array().into_iter().flatten().filter_map(|a| Some((s(&a["uuid"]), a["title"].as_str()?.replace('\u{a0}', " ").replace(" // ACTE ", " acte ").replace(" // ACT ", tr!(" acte ", " act ")), s(&a["startTime"])))).collect();
    out.sort_by(|a, b| b.2.cmp(&a.2));
    out
}

pub fn queue_label(q: &str) -> String {
    match q {
        "competitive" => tr!("Compétition", "Competitive"),
        "unrated" => tr!("Non classé", "Unrated"),
        "swiftplay" => tr!("Vélocité", "Swiftplay"),
        "spikerush" => "Spike Rush",
        "deathmatch" => tr!("Combat à mort", "Deathmatch"),
        "hurm" => tr!("Combat à mort en équipe", "Team Deathmatch"),
        "ggteam" => tr!("Escalade", "Escalation"),
        "onefa" => tr!("Réplication", "Replication"),
        "premier" => "Premier",
        "newmap" => tr!("Nouvelle carte", "New map"),
        "" => tr!("Personnalisée", "Custom"),
        x => return x.to_string(),
    }
    .to_string()
}

async fn current_act() -> Result<String, String> {
    static CELL: OnceCell<String> = OnceCell::const_new();
    CELL.get_or_try_init(|| async {
        let c = valo("shared", "GET", "/content-service/v3/content", None).await?;
        Ok::<_, String>(c["Seasons"].as_array().into_iter().flatten().find(|x| x["Type"] == "act" && x["IsActive"] == true).map(|x| s(&x["ID"])).unwrap_or_default())
    })
    .await
    .cloned()
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VRank {
    pub tier: i64,
    pub rr: i64,
    pub wins: i64,
    pub games: i64,
    pub peak: i64,
}

#[derive(Clone, Debug, Default)]
pub struct VAct {
    pub rank: VRank,
    pub best: Vec<i64>,
}

pub fn parse_act_ranks(r: &Value) -> HashMap<String, VAct> {
    let seasons = r["QueueSkills"]["competitive"]["SeasonalInfoBySeasonID"].as_object();
    seasons
        .into_iter()
        .flatten()
        .map(|(id, x)| {
            let mut best: Vec<i64> = x["WinsByTier"].as_object().into_iter().flatten().flat_map(|(t, n)| std::iter::repeat_n(t.parse().unwrap_or(0), n.as_u64().unwrap_or(0).min(9) as usize)).collect();
            best.sort_by_key(|t| std::cmp::Reverse(*t));
            best.truncate(9);
            (id.clone(), VAct { rank: parse_rank(r, id), best })
        })
        .collect()
}

static ACTS: OnceLock<Mutex<HashMap<String, (String, HashMap<String, VAct>)>>> = OnceLock::new();

pub fn act_ranks(puuid: &str) -> (String, HashMap<String, VAct>) {
    ACTS.get_or_init(Default::default).lock().unwrap().get(puuid).cloned().unwrap_or_default()
}

pub fn parse_rank(r: &Value, act: &str) -> VRank {
    let seasons = &r["QueueSkills"]["competitive"]["SeasonalInfoBySeasonID"];
    let cur = &seasons[act];
    let mut peak = 0;
    for x in seasons.as_object().into_iter().flatten().map(|(_, x)| x) {
        for k in x["WinsByTier"].as_object().into_iter().flatten().map(|(k, _)| k) {
            peak = peak.max(k.parse::<i64>().unwrap_or(0));
        }
    }
    let int = |k: &str| cur[k].as_i64().unwrap_or(0);
    VRank { tier: int("CompetitiveTier"), rr: int("RankedRating"), wins: int("NumberOfWinsWithPlacements"), games: int("NumberOfGames"), peak }
}

static RANKS: OnceLock<Mutex<HashMap<String, VRank>>> = OnceLock::new();

pub async fn v_rank(puuid: &str) -> VRank {
    try_rank(puuid).await.unwrap_or_default()
}

pub async fn try_rank(puuid: &str) -> Option<VRank> {
    let cache = RANKS.get_or_init(Default::default);
    if let Some(r) = cache.lock().unwrap().get(puuid) {
        return Some(*r);
    }
    let path = format!("/mmr/v1/players/{puuid}");
    let (r, a) = tokio::join!(valo("pd", "GET", &path, None), current_act());
    let out = match (r, a) {
        (Ok(r), Ok(a)) => {
            ACTS.get_or_init(Default::default).lock().unwrap().insert(puuid.to_string(), (a.clone(), parse_act_ranks(&r)));
            parse_rank(&r, &a)
        }
        _ => return None,
    };
    cache.lock().unwrap().insert(puuid.to_string(), out);
    Some(out)
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VName {
    #[serde(rename = "Subject")]
    pub subject: String,
    #[serde(rename = "GameName")]
    pub game_name: String,
    #[serde(rename = "TagLine")]
    pub tag_line: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Seen {
    pub puuid: String,
    pub name: String,
    pub tag: String,
    pub t: i64,
}

pub fn seen_players() -> Vec<Seen> {
    store::load("rw-vseen").unwrap_or_default()
}

fn remember(list: &[VName]) {
    let fresh: Vec<Seen> = list.iter().filter(|n| !n.game_name.is_empty()).map(|n| Seen { puuid: n.subject.clone(), name: n.game_name.clone(), tag: n.tag_line.clone(), t: now_ms() }).collect();
    if fresh.is_empty() {
        return;
    }
    let ids: HashSet<&str> = fresh.iter().map(|x| x.puuid.as_str()).collect();
    let mut all: Vec<Seen> = fresh.clone();
    all.extend(seen_players().into_iter().filter(|x| !ids.contains(x.puuid.as_str())));
    all.truncate(400);
    store::save("rw-vseen", &all);
}

pub async fn v_names(puuids: &[String]) -> Result<Vec<VName>, String> {
    let r = valo("pd", "PUT", "/name-service/v2/players", Some(json!(puuids))).await?;
    let list: Vec<VName> = serde_json::from_value(r).map_err(|e| e.to_string())?;
    remember(&list);
    Ok(list)
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VStatsRaw {
    pub score: i64,
    #[serde(rename = "roundsPlayed")]
    pub rounds_played: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VPlayer {
    pub subject: String,
    #[serde(rename = "partyId")]
    pub party_id: String,
    pub game_name: String,
    pub tag_line: String,
    pub team_id: String,
    pub character_id: String,
    pub competitive_tier: i64,
    pub account_level: i64,
    pub stats: Option<VStatsRaw>,
    pub scores: Value,
}

impl VPlayer {
    pub fn note(&self, key: &str) -> Option<i64> {
        self.scores[key].as_f64().map(|x| x.round() as i64)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VInfo {
    #[serde(rename = "matchId")]
    pub match_id: String,
    #[serde(rename = "mapId")]
    pub map_id: String,
    #[serde(rename = "gameLengthMillis")]
    pub game_length_millis: Option<i64>,
    #[serde(rename = "gameStartMillis")]
    pub game_start_millis: i64,
    #[serde(rename = "queueID")]
    pub queue_id: String,
    #[serde(rename = "seasonId")]
    pub season_id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VTeam {
    pub team_id: String,
    pub won: bool,
    pub rounds_won: i64,
    pub rounds_played: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VFinish {
    pub damage_type: String,
    pub damage_item: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VSpot {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VKill {
    pub killer: String,
    pub victim: String,
    pub round_time: i64,
    pub victim_location: Option<VSpot>,
    pub assistants: Option<Vec<String>>,
    pub finishing_damage: Option<VFinish>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VDamage {
    pub damage: i64,
    pub headshots: i64,
    pub bodyshots: i64,
    pub legshots: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VEcon {
    pub subject: String,
    pub loadout_value: i64,
    pub spent: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VPlayerRound {
    pub subject: String,
    pub score: f64,
    pub kills: Option<Vec<VKill>>,
    pub damage: Option<Vec<VDamage>>,
    pub economy: Option<VEcon>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VRound {
    pub round_num: i64,
    pub winning_team: String,
    pub round_result: String,
    pub plant_round_time: Option<i64>,
    pub bomb_planter: Option<String>,
    pub plant_site: Option<String>,
    pub defuse_round_time: Option<i64>,
    pub bomb_defuser: Option<String>,
    pub player_stats: Vec<VPlayerRound>,
    pub player_economies: Option<Vec<VEcon>>,
}

impl VRound {
    pub fn played(&self) -> bool {
        self.round_result != "Surrendered"
    }
}

pub fn half_of(queue: &str) -> Option<usize> {
    match queue {
        "deathmatch" | "hurm" | "ggteam" => None,
        "swiftplay" | "onefa" => Some(4),
        "spikerush" => Some(3),
        _ => Some(12),
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct VLite {
    pub who: String,
    pub adr: f64,
    pub hits: [i64; 3],
    pub fk: i64,
    pub fd: i64,
    pub kast: f64,
    pub mk: [i64; 6],
    pub dmg: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VMatch {
    pub match_info: VInfo,
    pub players: Vec<VPlayer>,
    pub teams: Option<Vec<VTeam>>,
    pub round_results: Option<Vec<VRound>>,
    pub lite: Option<VLite>,
    #[serde(skip)]
    calc: OnceLock<HashMap<String, VStat>>,
}

impl VMatch {
    pub fn stats(&self) -> &HashMap<String, VStat> {
        self.calc.get_or_init(|| v_stats(self))
    }
}

pub async fn v_history(puuid: &str, count: usize, queue: &str, start: usize) -> Result<Vec<String>, String> {
    let q = if queue.is_empty() { String::new() } else { format!("&queue={queue}") };
    let r = valo("pd", "GET", &format!("/match-history/v1/history/{puuid}?startIndex={start}&endIndex={}{q}", start + count), None).await?;
    Ok(r["History"].as_array().into_iter().flatten().map(|x| s(&x["MatchID"])).collect())
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VRR {
    pub earned: i64,
    pub tier_before: i64,
    pub tier_after: i64,
    pub placement: bool,
    pub total: i64,
    pub at: i64,
}

pub fn rr_total(tier: i64, rr: i64) -> i64 {
    tier.min(24) * 100 + rr
}

static UPDATES: OnceLock<Mutex<HashMap<String, Vec<(String, VRR)>>>> = OnceLock::new();

static RECENT: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();

pub fn forget() {
    if let Some(c) = RECENT.get() {
        c.lock().unwrap().clear();
    }
    if let Some(c) = RANKS.get() {
        c.lock().unwrap().clear();
    }
    if let Some(c) = UPDATES.get() {
        c.lock().unwrap().clear();
    }
}

pub async fn v_rr_updates(puuid: &str) -> Vec<(String, VRR)> {
    let cache = UPDATES.get_or_init(Default::default);
    if let Some(r) = cache.lock().unwrap().get(puuid) {
        return r.clone();
    }
    let Ok(r) = valo("pd", "GET", &format!("/mmr/v1/players/{puuid}/competitiveupdates?startIndex=0&endIndex=20&queue=competitive"), None).await else { return vec![] };
    let out: Vec<(String, VRR)> = r["Matches"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let i = |k: &str| x[k].as_i64().unwrap_or(0);
            (s(&x["MatchID"]), VRR { earned: i("RankedRatingEarned"), tier_before: i("TierBeforeUpdate"), tier_after: i("TierAfterUpdate"), placement: x["IsPlacementMatch"] == true, total: rr_total(i("TierAfterUpdate"), i("RankedRatingAfterUpdate")), at: i("MatchStartTime") })
        })
        .collect();
    cache.lock().unwrap().insert(puuid.to_string(), out.clone());
    out
}

pub async fn v_recent(puuid: &str, ranked: bool) -> Vec<String> {
    if ranked {
        let list: Vec<String> = v_rr_updates(puuid).await.into_iter().map(|x| x.0).collect();
        if !list.is_empty() {
            return list;
        }
    }
    let cache = RECENT.get_or_init(Default::default);
    if let Some(r) = cache.lock().unwrap().get(puuid) {
        return r.clone();
    }
    let Ok(list) = v_history(puuid, 10, "", 0).await else { return vec![] };
    cache.lock().unwrap().insert(puuid.to_string(), list.clone());
    list
}

const MATCHES: usize = 60;

type Matches = VecDeque<(String, Arc<VMatch>)>;

fn known(c: &Matches, id: &str) -> Option<Arc<VMatch>> {
    c.iter().find(|x| x.0 == id).map(|x| x.1.clone())
}

fn keep(c: &mut Matches, id: &str, m: Arc<VMatch>) {
    c.retain(|x| x.0 != id);
    c.push_back((id.to_string(), m));
    while c.len() > MATCHES {
        c.pop_front();
    }
}

pub async fn v_match(id: &str) -> Result<Arc<VMatch>, String> {
    static CACHE: Mutex<Matches> = Mutex::new(VecDeque::new());
    static CHAIN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    if let Some(m) = known(&CACHE.lock().unwrap(), id) {
        return Ok(m);
    }
    if let Some(m) = crate::net::known_json(&format!("valo:pd:/match-details/v1/matches/{id}:")).and_then(|v| serde_json::from_value::<VMatch>(v).ok()).filter(|m| m.lite.is_none()) {
        let m = Arc::new(m);
        keep(&mut CACHE.lock().unwrap(), id, m.clone());
        return Ok(m);
    }
    let _turn = CHAIN.lock().await;
    if let Some(m) = known(&CACHE.lock().unwrap(), id) {
        return Ok(m);
    }
    let mut tries = 3;
    loop {
        match valo("pd", "GET", &format!("/match-details/v1/matches/{id}"), None).await {
            Ok(v) => {
                let m = Arc::new(serde_json::from_value::<VMatch>(v).map_err(|e| e.to_string())?);
                if m.lite.is_none() {
                    keep(&mut CACHE.lock().unwrap(), id, m.clone());
                }
                return Ok(m);
            }
            Err(e) => {
                let limited = e.contains("429") || e.contains("Too Many") || e.to_lowercase().contains("rate");
                if tries > 0 && limited {
                    tokio::time::sleep(std::time::Duration::from_millis((4 - tries) * 2500)).await;
                    tries -= 1;
                } else {
                    return Err(e);
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct VStat {
    pub acs: f64,
    pub adr: f64,
    pub hs: f64,
    pub fk: i64,
    pub fd: i64,
    pub kd: f64,
    pub kast: f64,
    pub mk: [i64; 6],
    pub dmg: i64,
    pub spent: i64,
    pub hits: [i64; 3],
}

#[derive(Default)]
struct Acc {
    dmg: i64,
    spent: i64,
    hits: [i64; 3],
    fk: i64,
    fd: i64,
    kast: i64,
    mk: [i64; 6],
}

fn round_kills(r: &VRound) -> Vec<&VKill> {
    r.player_stats.iter().flat_map(|p| p.kills.iter().flatten()).collect()
}

fn useful(kills: &[&VKill], who: &str) -> bool {
    let death = kills.iter().find(|k| k.victim == who);
    let Some(d) = death else { return true };
    kills.iter().any(|k| (k.killer == who && k.victim != who) || k.assistants.iter().flatten().any(|a| a == who) || (k.victim == d.killer && k.round_time >= d.round_time && k.round_time - d.round_time <= 5000))
}

pub fn v_sides(m: &VMatch, team: &str) -> [(i64, i64); 2] {
    let mut out = [(0, 0); 2];
    if !matches!(m.match_info.queue_id.as_str(), "competitive" | "unrated" | "premier") {
        return out;
    }
    for r in m.round_results.iter().flatten().filter(|r| r.round_num < 24 && r.played()) {
        let attack = (team == "Red") == (r.round_num < 12);
        let side = &mut out[if attack { 0 } else { 1 }];
        side.1 += 1;
        side.0 += (r.winning_team == team) as i64;
    }
    out
}

pub fn v_duels(m: &VMatch, who: &str) -> HashMap<String, (i64, i64)> {
    let mut out: HashMap<String, (i64, i64)> = HashMap::new();
    for k in m.round_results.iter().flatten().flat_map(round_kills) {
        if k.killer == who && k.victim != who {
            out.entry(k.victim.clone()).or_default().0 += 1;
        } else if k.victim == who && k.killer != who {
            out.entry(k.killer.clone()).or_default().1 += 1;
        }
    }
    out
}

pub fn v_stats(m: &VMatch) -> HashMap<String, VStat> {
    let mut acc: HashMap<String, Acc> = HashMap::new();
    let by_round = half_of(&m.match_info.queue_id).is_some();
    let played = m.round_results.iter().flatten().filter(|r| r.played()).count().max(1) as f64;
    for r in m.round_results.iter().flatten().filter(|r| r.played()) {
        let kills = round_kills(r);
        for p in m.players.iter().filter(|p| useful(&kills, &p.subject)) {
            acc.entry(p.subject.clone()).or_default().kast += 1;
        }
        if let Some(first) = kills.iter().min_by_key(|k| k.round_time) {
            acc.entry(first.killer.clone()).or_default().fk += 1;
            acc.entry(first.victim.clone()).or_default().fd += 1;
        }
        let mut per: HashMap<&str, i64> = HashMap::new();
        for k in &kills {
            *per.entry(k.killer.as_str()).or_default() += 1;
        }
        for (who, c) in per {
            if c >= 3 && by_round {
                acc.entry(who.to_string()).or_default().mk[c.min(5) as usize] += 1;
            }
        }
        for p in &r.player_stats {
            acc.entry(p.subject.clone()).or_default().spent += p.economy.as_ref().map(|e| e.spent).unwrap_or(0);
            for d in p.damage.iter().flatten() {
                let a = acc.entry(p.subject.clone()).or_default();
                a.dmg += d.damage;
                for (h, n) in a.hits.iter_mut().zip([d.headshots, d.bodyshots, d.legshots]) {
                    *h += n;
                }
            }
        }
    }
    let mut out = HashMap::new();
    for p in &m.players {
        let a = acc.remove(&p.subject).unwrap_or_default();
        let st = p.stats.clone().unwrap_or_default();
        let rounds = st.rounds_played.max(1) as f64;
        out.insert(
            p.subject.clone(),
            VStat {
                acs: st.score as f64 / rounds,
                adr: a.dmg as f64 / rounds,
                hs: a.hits[0] as f64 / a.hits.iter().sum::<i64>().max(1) as f64,
                dmg: a.dmg,
                spent: a.spent,
                hits: a.hits,
                fk: a.fk,
                fd: a.fd,
                mk: a.mk,
                kast: a.kast as f64 / played,
                kd: st.kills as f64 / st.deaths.max(1) as f64,
            },
        );
    }
    if let Some(l) = &m.lite {
        if let Some(s) = out.get_mut(&l.who) {
            *s = VStat { acs: s.acs, kd: s.kd, adr: l.adr, hs: l.hits[0] as f64 / l.hits.iter().sum::<i64>().max(1) as f64, hits: l.hits, fk: l.fk, fd: l.fd, kast: l.kast, mk: l.mk, dmg: l.dmg, spent: 0 };
        }
    }
    out
}

pub fn v_team_won(m: &VMatch, team: &str) -> bool {
    m.teams.iter().flatten().find(|t| t.team_id == team).is_some_and(|t| t.won)
}

pub fn v_draw(m: &VMatch) -> bool {
    m.match_info.queue_id != "deathmatch" && m.teams.as_ref().is_some_and(|t| t.iter().all(|x| !x.won))
}

pub fn v_rounds_won(m: &VMatch, team: &str) -> i64 {
    let won = m.teams.iter().flatten().find(|t| t.team_id == team).map(|t| t.rounds_won).unwrap_or(0);
    let given = m.round_results.iter().flatten().filter(|r| !r.played() && r.winning_team == team).count() as i64;
    (won - given).max(0)
}

pub fn v_score(m: &VMatch, team: &str) -> String {
    if m.match_info.queue_id == "deathmatch" {
        return String::new();
    }
    let list = m.teams.as_deref().unwrap_or(&[]);
    match (list.iter().find(|t| t.team_id == team), list.iter().find(|t| t.team_id != team)) {
        (Some(a), Some(b)) => format!("{} - {}", a.rounds_won, b.rounds_won),
        _ => String::new(),
    }
}

pub fn decode(b64: &str) -> Option<Value> {
    let raw = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    serde_json::from_slice(&raw).ok()
}

pub async fn v_parties(pres: &Value, puuids: &[String], self_id: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let in_match: HashSet<&str> = puuids.iter().map(String::as_str).collect();
    for p in pres["presences"].as_array().into_iter().flatten() {
        let (puuid, private) = (s(&p["puuid"]), s(&p["private"]));
        if p["product"] != "valorant" || !in_match.contains(puuid.as_str()) || private.is_empty() {
            continue;
        }
        if let Some(j) = decode(&private) {
            let id = j["partyPresenceData"]["partyId"].as_str().or(j["partyId"].as_str());
            if let Some(id) = id.filter(|x| !x.is_empty()) {
                out.insert(puuid, id.to_string());
            }
        }
    }
    if let Ok(mine) = valo("glz", "GET", &format!("/parties/v1/players/{self_id}"), None).await {
        let party_id = s(&mine["CurrentPartyID"]);
        if !party_id.is_empty() {
            if let Ok(party) = valo("glz", "GET", &format!("/parties/v1/parties/{party_id}"), None).await {
                for m in party["Members"].as_array().into_iter().flatten() {
                    let sub = s(&m["Subject"]);
                    if in_match.contains(sub.as_str()) {
                        out.insert(sub, party_id.clone());
                    }
                }
            }
        }
    }
    out
}

fn unsure(known: &HashMap<String, String>, me: &str, a: &str, b: &str) -> bool {
    let (mine, x, y) = (known.get(me), known.get(a), known.get(b));
    !(x.is_some() && y.is_some()) && (mine.is_none() || (x != mine && y != mine))
}

pub fn shared_matches(lists: &[(String, String, Vec<String>)], known: &HashMap<String, String>, me: &str) -> Vec<String> {
    let mut pairs: Vec<Vec<&String>> = vec![];
    for (i, a) in lists.iter().enumerate() {
        for b in lists[i + 1..].iter().filter(|b| b.1 == a.1 && unsure(known, me, &a.0, &b.0)) {
            pairs.push(a.2.iter().filter(|x| b.2.contains(x)).collect());
        }
    }
    pairs.sort_by_key(|p| std::cmp::Reverse(p.len()));
    let mut out: Vec<String> = vec![];
    for n in 0..2 {
        for id in pairs.iter().filter_map(|p| p.get(n)) {
            if !out.contains(id) {
                out.push(id.to_string());
            }
        }
    }
    out
}

pub fn probable_groups(list: &[(String, String)], seen: &[Arc<VMatch>], known: &HashMap<String, String>, me: &str) -> HashMap<String, String> {
    let mut group = known.clone();
    for (i, (a, team)) in list.iter().enumerate() {
        for (b, _) in list[i + 1..].iter().filter(|b| b.1 == *team && unsure(known, me, &a, &b.0)) {
            let (mut party, mut side) = (0, 0);
            for m in seen {
                let of = |who: &str| m.players.iter().find(|p| p.subject == who);
                let (Some(x), Some(y)) = (of(a), of(b)) else { continue };
                match x.party_id.is_empty() || y.party_id.is_empty() {
                    true => side += (x.team_id == y.team_id) as i64,
                    false => party += (x.party_id == y.party_id) as i64,
                }
            }
            if party == 0 && side < 2 {
                continue;
            }
            let sure = |g: &String| known.values().any(|x| x == g);
            let x = group.get(a).cloned().unwrap_or_else(|| format!("probable:{a}"));
            let y = group.get(b).cloned().unwrap_or_else(|| x.clone());
            if x != y && sure(&x) && sure(&y) {
                continue;
            }
            let (keep, drop) = if sure(&y) { (y, x) } else { (x, y) };
            for g in group.values_mut().filter(|g| **g == drop) {
                *g = keep.clone();
            }
            group.insert(a.clone(), keep.clone());
            group.insert(b.clone(), keep);
        }
    }
    group.retain(|k, _| !known.contains_key(k));
    group
}

fn encoded(x: &str) -> String {
    x.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub async fn v_invite(me: &str, name: &str, tag: &str) -> Result<(), String> {
    let party = s(&valo("glz", "GET", &format!("/parties/v1/players/{me}"), None).await?["CurrentPartyID"]);
    if party.is_empty() {
        return Err(tr!("Aucun groupe ouvert dans VALORANT.", "No party open in VALORANT.").into());
    }
    valo("glz", "POST", &format!("/parties/v1/parties/{party}/invites/name/{}/tag/{}", encoded(name), encoded(tag)), None).await.map(|_| ())
}

pub async fn v_befriend(name: &str, tag: &str) -> Result<(), String> {
    valo("local", "POST", "/chat/v4/friendrequests", Some(json!({"game_name": name, "game_tag": tag}))).await.map(|_| ())
}

pub fn start_side(queue: &str, team: &str) -> Option<bool> {
    half_of(queue)?;
    match team {
        "Red" => Some(true),
        "Blue" => Some(false),
        _ => None,
    }
}

pub fn note_score(seen: &mut (i64, i64), log: &mut Vec<i32>, now: (i64, i64)) -> bool {
    if now == *seen || now.0 < 0 || now.1 < 0 {
        return false;
    }
    if now.0 < seen.0 || now.1 < seen.1 {
        log.clear();
        *seen = (0, 0);
    }
    let (won, lost) = (now.0 - seen.0, now.1 - seen.1);
    let mark = match (won, lost) {
        (_, 0) => 1,
        (0, _) => -1,
        _ => 0,
    };
    log.extend(std::iter::repeat_n(mark, (won + lost).min(200) as usize));
    *seen = now;
    true
}

pub fn live_halves(log: &[i32], half: usize, attack: Option<bool>) -> Vec<(String, String, Vec<i32>)> {
    let tally = |m: &[i32]| match m.is_empty() || m.contains(&0) {
        true => String::new(),
        false => format!("{} – {}", m.iter().filter(|x| **x > 0).count(), m.iter().filter(|x| **x < 0).count()),
    };
    let mut out = vec![];
    for (i, name) in [tr!("1re mi-temps", "1st half"), tr!("2e mi-temps", "2nd half")].iter().enumerate() {
        let mut marks: Vec<i32> = log.iter().skip(i * half).take(half).copied().collect();
        let score = tally(&marks);
        marks.resize(half, 2);
        let label = attack.map(|a| tf!("{name}, en {}", "{name}, on {}", if a != (i == 1) { tr!("attaque", "attack") } else { tr!("défense", "defense") })).unwrap_or_else(|| name.to_string());
        out.push((label, score, marks));
    }
    if log.len() > half * 2 {
        let marks = log[half * 2..].to_vec();
        out.push((tr!("Prolongations", "Overtime").into(), tally(&marks), marks));
    }
    out
}

pub type Things = HashMap<String, (String, String)>;

pub fn parse_things(cards: &Value, titles: &Value, sprays: &Value, flex: &Value, buddies: &Value) -> Things {
    let mut out = Things::new();
    for (list, pic) in [(cards, "largeArt"), (titles, ""), (sprays, "fullTransparentIcon"), (flex, "displayIcon")] {
        for x in list.as_array().into_iter().flatten() {
            let name = x["titleText"].as_str().or(x["displayName"].as_str()).unwrap_or_default().to_string();
            out.insert(s(&x["uuid"]).to_lowercase(), (name, x[pic].as_str().or(x["displayIcon"].as_str()).unwrap_or_default().to_string()));
        }
    }
    for x in buddies.as_array().into_iter().flatten() {
        for l in x["levels"].as_array().into_iter().flatten() {
            out.insert(s(&l["uuid"]).to_lowercase(), (s(&x["displayName"]), s(&x["displayIcon"])));
        }
    }
    out
}

pub async fn v_things() -> Result<Arc<Things>, String> {
    static CELL: [OnceCell<Arc<Things>>; 2] = [const { OnceCell::const_new() }; 2];
    CELL[crate::lang::en() as usize].get_or_try_init(|| async {
        let get = |p: &'static str| async move { json_url(&format!("https://valorant-api.com/v1/{p}?language={}", crate::lang::valorant())).await.map(|j| j["data"].clone()) };
        let (c, t, g, f, b) = tokio::join!(get("playercards"), get("playertitles"), get("sprays"), get("flex"), get("buddies"));
        Ok::<_, String>(Arc::new(parse_things(&c?, &t?, &g?, &f?, &b?)))
    })
    .await
    .cloned()
}

pub fn match_parties(players: &[VPlayer], me: &str) -> crate::history::Marks {
    party_marks(&players.iter().map(|p| (p.subject.as_str(), p.party_id.as_str(), p.team_id.as_str())).collect::<Vec<_>>(), me)
}

pub fn party_marks(list: &[(&str, &str, &str)], me: &str) -> crate::history::Marks {
    let home = list.iter().find(|p| p.0 == me).or(list.first()).map(|p| p.2).unwrap_or_default();
    let mut groups: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    for (id, party, team) in list.iter().filter(|p| !p.1.is_empty()) {
        match groups.iter_mut().find(|g| g.0 == *party && g.1 == *team) {
            Some(g) => g.2.push(id),
            None => groups.push((party, team, vec![id])),
        }
    }
    let mut out = HashMap::new();
    for ally in [true, false] {
        let found = groups.iter().filter(|g| g.2.len() >= 2 && (g.1 == home) == ally).enumerate().flat_map(|(n, g)| g.2.iter().map(move |id| (id.to_string(), (n, g.2.len())))).collect();
        out.extend(crate::history::party_marks(&found, me, ally));
    }
    out
}

pub fn phase_of(presences: &Value, puuid: &str) -> (bool, String) {
    let p = presences["presences"].as_array().into_iter().flatten().find(|x| x["puuid"] == puuid && x["product"] == "valorant");
    let Some(p) = p else { return (false, "MENUS".into()) };
    let private = s(&p["private"]);
    if private.is_empty() {
        return (true, "MENUS".into());
    }
    let phase = decode(&private).map(|j| j["matchPresenceData"]["sessionLoopState"].as_str().or(j["sessionLoopState"].as_str()).unwrap_or("MENUS").to_string());
    (true, phase.unwrap_or_else(|| "MENUS".into()))
}

pub fn round_score(presences: &Value, puuid: &str) -> Option<(i64, i64)> {
    let p = presences["presences"].as_array()?.iter().find(|x| x["puuid"] == puuid && x["product"] == "valorant")?;
    let j = decode(p["private"].as_str()?)?;
    let g = &j["partyPresenceData"];
    let of = |k: &str| g[k].as_i64().or(j[k].as_i64());
    Some((of("partyOwnerMatchScoreAllyTeam")?, of("partyOwnerMatchScoreEnemyTeam")?))
}

pub fn mk_label(mk: &[i64; 6]) -> Vec<String> {
    [(5, "ACE"), (4, "4K"), (3, "3K")]
        .iter()
        .filter(|(n, _)| mk[*n] > 0)
        .map(|(n, l)| if mk[*n] > 1 { format!("{l} ×{}", mk[*n]) } else { l.to_string() })
        .collect()
}

pub fn v_weapon_kills(m: &VMatch, puuid: &str) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    for r in m.round_results.iter().flatten() {
        for p in &r.player_stats {
            for k in p.kills.iter().flatten() {
                if k.killer != puuid {
                    continue;
                }
                let key = match &k.finishing_damage {
                    Some(f) if f.damage_type == "Weapon" => f.damage_item.to_lowercase(),
                    Some(f) if f.damage_type == "Melee" => "melee".to_string(),
                    _ => "ability".to_string(),
                };
                *out.entry(key).or_default() += 1;
            }
        }
    }
    out
}

pub fn v_economy(m: &VMatch, team: &str) -> Vec<(i64, &'static str)> {
    let members: HashSet<&str> = m.players.iter().filter(|p| p.team_id == team).map(|p| p.subject.as_str()).collect();
    let half = half_of(&m.match_info.queue_id);
    m.round_results
        .iter()
        .flatten()
        .map(|r| {
            let v: i64 = match &r.player_economies {
                Some(e) => e.iter().filter(|x| members.contains(x.subject.as_str())).map(|x| x.loadout_value).sum(),
                None => r.player_stats.iter().filter(|p| members.contains(p.subject.as_str())).map(|p| p.economy.as_ref().map(|e| e.loadout_value).unwrap_or(0)).sum(),
            };
            let kind = if r.round_num == 0 || Some(r.round_num as usize) == half {
                tr!("Pistolet", "Pistol")
            } else if v < 5000 {
                tr!("Éco", "Eco")
            } else if v < 10000 {
                tr!("Semi-éco", "Semi-eco")
            } else if v < 20000 {
                "Semi"
            } else {
                "Full"
            };
            (v, kind)
        })
        .collect()
}

pub fn hex_color(h: &str) -> slint::Color {
    slint::Color::from_argb_encoded(0xff000000 | u32::from_str_radix(h, 16).unwrap_or(0xeef0f7))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oldest_matches_leave_first() {
        let mut c = Matches::new();
        for i in 0..MATCHES + 2 {
            keep(&mut c, &i.to_string(), Default::default());
        }
        keep(&mut c, "5", Default::default());
        assert_eq!(c.len(), MATCHES);
        assert!(known(&c, "0").is_none() && known(&c, "1").is_none() && known(&c, "2").is_some() && known(&c, "5").is_some());
    }

    #[test]
    fn match_party_ids_become_labels_per_team() {
        let p = |id: &str, party: &str, team: &str| VPlayer { subject: id.into(), party_id: party.into(), team_id: team.into(), ..Default::default() };
        let players = vec![p("a", "x", "Blue"), p("b", "x", "Blue"), p("c", "y", "Blue"), p("d", "z", "Red"), p("e", "z", "Red"), p("f", "z", "Red"), p("g", "w", "Red")];
        let found = match_parties(&players, "b");
        assert_eq!(found["a"].0, "Duo");
        assert_eq!(found["d"].0, "Trio");
        assert_ne!(found["a"].1, found["d"].1);
        assert!(!found.contains_key("c") && !found.contains_key("g"));
    }

    #[test]
    fn old_matches_reveal_probable_groups() {
        let list = |x: &[&str]| x.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let lists = vec![("me".to_string(), "Blue".to_string(), list(&["1", "2"])), ("ami".into(), "Blue".into(), list(&["1", "2"])), ("c".into(), "Blue".into(), list(&["3", "4", "5"])), ("d".into(), "Blue".into(), list(&["3", "4"])), ("e".into(), "Red".into(), list(&["3", "6"])), ("f".into(), "Red".into(), list(&["6"]))];
        let known = HashMap::from([("me".to_string(), "g".to_string()), ("ami".to_string(), "g".to_string())]);
        assert_eq!(shared_matches(&lists, &known, "me"), list(&["3", "6", "4"]));
        let p = |id: &str, party: &str, team: &str| VPlayer { subject: id.into(), party_id: party.into(), team_id: team.into(), ..Default::default() };
        let seen = vec![Arc::new(VMatch { players: vec![p("me", "x", "Blue"), p("c", "x", "Blue"), p("d", "x", "Blue")], ..Default::default() }), Arc::new(VMatch { players: vec![p("e", "y", "Red"), p("f", "z", "Red")], ..Default::default() })];
        let teams: Vec<(String, String)> = lists.iter().map(|x| (x.0.clone(), x.1.clone())).collect();
        let found = probable_groups(&teams, &seen, &known, "me");
        assert_eq!(found.len(), 2);
        assert_eq!(found["c"], found["d"]);
        assert_ne!(found["c"], "g");
    }

    #[test]
    fn score_changes_become_rounds() {
        let (mut seen, mut log) = ((0, 0), vec![]);
        assert!(note_score(&mut seen, &mut log, (1, 0)) && note_score(&mut seen, &mut log, (1, 1)) && !note_score(&mut seen, &mut log, (1, 1)));
        assert_eq!(log, vec![1, -1]);
        note_score(&mut seen, &mut log, (2, 2));
        assert_eq!(log, vec![1, -1, 0, 0]);
        note_score(&mut seen, &mut log, (0, 1));
        assert_eq!((seen, log), ((0, 1), vec![-1]));
    }

    #[test]
    fn live_halves_swap_sides() {
        let h = live_halves(&[1, 1, -1, 1, -1], 4, start_side("swiftplay", "Blue"));
        assert_eq!((h[0].0.as_str(), h[0].1.as_str(), h[1].0.as_str(), h[1].1.as_str()), ("1re mi-temps, en défense", "3 – 1", "2e mi-temps, en attaque", "0 – 1"));
        assert_eq!(h[1].2, vec![-1, 2, 2, 2]);
        assert_eq!(live_halves(&[0; 9], 4, None)[2], ("Prolongations".to_string(), String::new(), vec![0]));
        assert_eq!((start_side("competitive", "Red"), start_side("deathmatch", "Red"), start_side("hurm", "Blue")), (Some(true), None, None));
    }

    #[test]
    fn cards_and_charms_have_names() {
        let t = parse_things(&json!([{"uuid": "A", "displayName": "Carte", "largeArt": "g"}]), &json!([{"uuid": "B", "displayName": "x", "titleText": "Titre"}]), &json!([]), &json!([]), &json!([{"displayName": "Ours", "displayIcon": "o", "levels": [{"uuid": "C"}]}]));
        assert_eq!((t["a"].1.as_str(), t["b"].0.as_str(), t["c"].0.as_str()), ("g", "Titre", "Ours"));
        assert_eq!(encoded("Été #1"), "%C3%89t%C3%A9%20%231");
    }

    fn sample() -> VMatch {
        serde_json::from_value(json!({
            "matchInfo": {"matchId": "m", "mapId": "/m", "queueID": "competitive", "gameStartMillis": 5},
            "players": [
                {"subject": "a", "teamId": "Blue", "characterId": "X", "stats": {"score": 400, "roundsPlayed": 2, "kills": 4, "deaths": 1, "assists": 0}},
                {"subject": "b", "teamId": "Red", "characterId": "Y", "stats": {"score": 100, "roundsPlayed": 2, "kills": 1, "deaths": 4, "assists": 0}}
            ],
            "teams": [{"teamId": "Blue", "won": true, "roundsWon": 2, "roundsPlayed": 2}, {"teamId": "Red", "won": false, "roundsWon": 0, "roundsPlayed": 2}],
            "roundResults": [
                {"roundNum": 0, "winningTeam": "Blue", "roundResult": "Eliminated", "playerStats": [
                    {"subject": "a", "kills": [
                        {"killer": "a", "victim": "b", "roundTime": 5, "finishingDamage": {"damageType": "Weapon", "damageItem": "ABC"}},
                        {"killer": "a", "victim": "c", "roundTime": 6, "finishingDamage": {"damageType": "Melee", "damageItem": ""}},
                        {"killer": "a", "victim": "d", "roundTime": 7, "finishingDamage": {"damageType": "Ability", "damageItem": "x"}}
                    ], "damage": [{"damage": 200, "headshots": 1, "bodyshots": 3, "legshots": 0}], "economy": {"loadoutValue": 800}},
                    {"subject": "b", "kills": [], "damage": [], "economy": {"loadoutValue": 900}}
                ]},
                {"roundNum": 1, "winningTeam": "Blue", "roundResult": "Eliminated", "playerEconomies": [{"subject": "a", "loadoutValue": 25000}], "playerStats": []}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn stats() {
        let m = sample();
        let st = v_stats(&m);
        assert_eq!(st["a"].acs, 200.0);
        assert_eq!(st["a"].adr, 100.0);
        assert_eq!(st["a"].hs, 0.25);
        assert_eq!(st["a"].fk, 1);
        assert_eq!(st["b"].fd, 1);
        assert_eq!(st["a"].mk[3], 1);
        assert_eq!(st["a"].kd, 4.0);
        assert_eq!(mk_label(&st["a"].mk), vec!["3K"]);
        assert!(v_team_won(&m, "Blue"));
        assert_eq!(v_score(&m, "Red"), "0 - 2");
    }

    #[test]
    fn surrendered_rounds_do_not_count() {
        let kill = json!({"killer": "a", "victim": "b", "roundTime": 5});
        let given = |n: i64| json!({"roundNum": n, "winningTeam": "Blue", "roundResult": "Surrendered", "playerStats": [{"subject": "a"}, {"subject": "b"}]});
        let m: VMatch = serde_json::from_value(json!({
            "matchInfo": {"queueID": "unrated"},
            "players": [{"subject": "a", "teamId": "Blue"}, {"subject": "b", "teamId": "Red"}],
            "teams": [{"teamId": "Blue", "won": true, "roundsWon": 3, "roundsPlayed": 3}, {"teamId": "Red", "won": false, "roundsWon": 0, "roundsPlayed": 3}],
            "roundResults": [{"roundNum": 0, "winningTeam": "Blue", "roundResult": "Eliminated", "playerStats": [{"subject": "a", "kills": [kill]}]}, given(1), given(2)]
        }))
        .unwrap();
        let st = v_stats(&m);
        assert_eq!((st["a"].kast, st["b"].kast), (1.0, 0.0));
        assert_eq!(v_sides(&m, "Blue"), [(0, 0), (1, 1)]);
        assert_eq!((v_rounds_won(&m, "Blue"), v_rounds_won(&m, "Red")), (1, 0));
        assert_eq!(v_score(&m, "Blue"), "3 - 0");
    }

    #[test]
    fn modes_have_their_own_halves() {
        assert_eq!(["competitive", "swiftplay", "spikerush", "deathmatch", "hurm"].map(half_of), [Some(12), Some(4), Some(3), None, None]);
        let mut m = sample();
        m.match_info.queue_id = "swiftplay".into();
        m.round_results.as_mut().unwrap()[1].round_num = 4;
        assert_eq!(v_economy(&m, "Blue")[1].1, "Pistolet");
        m.match_info.queue_id = "deathmatch".into();
        assert_eq!(v_stats(&m)["a"].mk, [0; 6]);
        assert_eq!(v_score(&m, "Blue"), "");
    }

    #[test]
    fn draws_have_no_winner() {
        let mut m = sample();
        assert!(!v_draw(&m));
        m.teams.as_mut().unwrap()[0].won = false;
        assert!(v_draw(&m));
        m.match_info.queue_id = "deathmatch".into();
        assert!(!v_draw(&m));
    }

    #[test]
    fn economy_weapons() {
        let m = sample();
        let e = v_economy(&m, "Blue");
        assert_eq!(e, vec![(800, "Pistolet"), (25000, "Full")]);
        let w = v_weapon_kills(&m, "a");
        assert_eq!((w["abc"], w["melee"], w["ability"]), (1, 1, 1));
    }

    #[test]
    fn kast_sides_duels_and_places() {
        let kill = |a: &str, b: &str, t: i64| json!({"killer": a, "victim": b, "roundTime": t, "assistants": ["d"], "victimLocation": {"x": 10, "y": 20}});
        let m: VMatch = serde_json::from_value(json!({
            "matchInfo": {"queueID": "competitive"},
            "players": [{"subject": "a", "teamId": "Red"}, {"subject": "b", "teamId": "Blue"}, {"subject": "c", "teamId": "Red"}, {"subject": "d", "teamId": "Blue"}],
            "roundResults": [
                {"roundNum": 0, "winningTeam": "Red", "playerStats": [{"subject": "b", "kills": [kill("b", "c", 1000)]}, {"subject": "a", "kills": [kill("a", "b", 9000)]}]},
                {"roundNum": 12, "winningTeam": "Red", "playerStats": [{"subject": "b", "kills": [kill("b", "c", 1000)]}, {"subject": "a", "kills": [kill("a", "b", 3000)]}]}
            ]
        }))
        .unwrap();
        let st = m.stats();
        assert_eq!((st["a"].kast, st["c"].kast), (1.0, 0.5));
        assert_eq!(v_sides(&m, "Red"), [(1, 1), (1, 1)]);
        assert_eq!(v_sides(&m, "Blue"), [(0, 1), (0, 1)]);
        assert_eq!(v_duels(&m, "b")["a"], (0, 2));
        assert_eq!(v_duels(&m, "b")["c"], (2, 0));
        assert_eq!(MapInfo { coef: [0.01, 0.5, -0.01, 0.2], ..Default::default() }.place(10.0, 20.0), (0.7, 0.1));
        assert_eq!((rr_total(15, 44), rr_total(26, 480)), (1544, 2880));
    }

    #[test]
    fn presence() {
        let b64 = base64::engine::general_purpose::STANDARD.encode(r#"{"matchPresenceData":{"sessionLoopState":"PREGAME"}}"#);
        let v = json!({"presences": [{"puuid": "x", "product": "valorant", "private": b64}, {"puuid": "y", "product": "league_of_legends", "private": ""}]});
        assert_eq!(phase_of(&v, "x"), (true, "PREGAME".to_string()));
        assert_eq!(phase_of(&v, "y"), (false, "MENUS".to_string()));
    }

    #[test]
    fn rank() {
        let r = json!({"QueueSkills": {"competitive": {"SeasonalInfoBySeasonID": {"act": {"CompetitiveTier": 15, "RankedRating": 40, "NumberOfWinsWithPlacements": 3, "NumberOfGames": 6, "WinsByTier": {"12": 1, "15": 2}}, "old": {"WinsByTier": {"18": 1}}}}}});
        let x = parse_rank(&r, "act");
        assert_eq!((x.tier, x.rr, x.wins, x.games, x.peak), (15, 40, 3, 6, 18));
        assert_eq!(title("GOLD 1"), "Gold 1");
    }
}
