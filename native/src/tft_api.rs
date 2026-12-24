use crate::net::json_url;
use crate::opgg::call;
use crate::store;
use crate::text::now_ms;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

const CD: &str = "https://raw.communitydragon.org/latest/";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Asset {
    pub name: String,
    pub icon: String,
    pub cost: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TftData {
    pub set: String,
    pub units: HashMap<String, Asset>,
    pub items: HashMap<String, Asset>,
    pub traits: HashMap<String, Asset>,
}

fn png(p: &Value) -> String {
    match p.as_str() {
        Some(x) if !x.is_empty() => {
            let low = x.to_lowercase();
            let base = low.strip_suffix(".tex").or(low.strip_suffix(".dds")).map(|b| format!("{b}.png")).unwrap_or_else(|| low.clone());
            format!("{CD}game/{base}")
        }
        _ => String::new(),
    }
}

pub fn parse_tft(j: &Value) -> Option<TftData> {
    let sets = j["sets"].as_object()?;
    let set = sets.keys().max_by_key(|k| k.parse::<i64>().unwrap_or(0))?.clone();
    let s = &sets[&set];
    let mut d = TftData { set, ..Default::default() };
    for c in s["champions"].as_array().into_iter().flatten() {
        let icon = if !c["tileIcon"].is_null() { &c["tileIcon"] } else if !c["squareIcon"].is_null() { &c["squareIcon"] } else { &c["icon"] };
        d.units.insert(c["apiName"].as_str().unwrap_or_default().into(), Asset { name: c["name"].as_str().unwrap_or_default().into(), icon: png(icon), cost: c["cost"].as_i64().unwrap_or(0) });
    }
    for t in s["traits"].as_array().into_iter().flatten() {
        d.traits.insert(t["apiName"].as_str().unwrap_or_default().into(), Asset { name: t["name"].as_str().unwrap_or_default().into(), icon: png(&t["icon"]), cost: 0 });
    }
    for i in j["items"].as_array().into_iter().flatten() {
        let id = i["apiName"].as_str().unwrap_or_default();
        if id.starts_with("DA_") {
            d.items.insert(id.into(), Asset { name: i["name"].as_str().unwrap_or_default().into(), icon: png(&i["icon"]), cost: 0 });
        }
    }
    Some(d)
}

pub fn add_dragon(d: &mut TftData, v: &str, champs: &Value, traits: &Value) {
    let img = |x: &Value, kind: &str| {
        let f = x["image"]["icon"].as_str().or(x["image"]["full"].as_str()).unwrap_or_default();
        format!("https://ddragon.leagueoflegends.com/cdn/{v}/img/{kind}/{f}")
    };
    let mut set = d.set.parse::<i64>().unwrap_or(0);
    for (id, x) in champs["data"].as_object().into_iter().flatten() {
        let n = id.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<i64>().unwrap_or(0);
        set = set.max(n);
        d.units.entry(id.clone()).or_insert_with(|| Asset { name: x["name"].as_str().unwrap_or_default().into(), icon: img(x, "tft-champion"), cost: x["cost"].as_i64().unwrap_or(0) });
    }
    for (id, x) in traits["data"].as_object().into_iter().flatten() {
        d.traits.entry(id.clone()).or_insert_with(|| Asset { name: x["name"].as_str().unwrap_or_default().into(), icon: img(x, "tft-trait"), cost: 0 });
    }
    d.set = set.to_string();
}

#[derive(Serialize, Deserialize)]
struct Cached {
    t: i64,
    data: TftData,
}

pub async fn tft_data() -> Result<Arc<TftData>, String> {
    static CELL: [Mutex<Option<Arc<TftData>>>; 2] = [const { Mutex::const_new(None) }; 2];
    let key = crate::lang::pick("rw-tft2", "rw-tft2-en");
    let mut slot = CELL[crate::lang::en() as usize].lock().await;
    if let Some(d) = slot.as_ref() {
        return Ok(d.clone());
    }
    if let Some(c) = store::load::<Cached>(key) {
        if now_ms() - c.t < 86_400_000 {
            let d = Arc::new(c.data);
            *slot = Some(d.clone());
            return Ok(d);
        }
    }
    let j = json_url(&format!("{CD}cdragon/tft/{}.json", crate::lang::pick("fr_fr", "en_us"))).await?;
    let mut d = parse_tft(&j).ok_or(tr!("données TFT illisibles", "TFT data unreadable"))?;
    let v = crate::lol::ddragon().await?.v.clone();
    let url = |f: &str| format!("https://ddragon.leagueoflegends.com/cdn/{v}/data/{}/{f}.json", crate::lang::riot());
    let (cu, tu) = (url("tft-champion"), url("tft-trait"));
    let (c, t) = tokio::try_join!(json_url(&cu), json_url(&tu))?;
    add_dragon(&mut d, &v, &c, &t);
    store::save(key, &Cached { t: now_ms(), data: d.clone() });
    let d = Arc::new(d);
    *slot = Some(d.clone());
    Ok(d)
}

pub struct TftDecks {
    pub decks: Vec<Value>,
    pub games: i64,
    pub at: String,
}

pub async fn tft_decks() -> Result<TftDecks, String> {
    let r = call("tft_list_meta_decks", json!({})).await?;
    let decks = r["data"].as_array().cloned().unwrap_or_default();
    let games = decks.iter().filter_map(|k| k["stat"]["label"]["compsCount"].as_i64()).sum();
    Ok(TftDecks { decks, games, at: r["metadata"]["gameStatDateTime"].as_str().unwrap_or_default().to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse() {
        let j = json!({"sets": {"9": {}, "15": {"champions": [{"apiName": "A", "name": "Ahri", "cost": 3, "tileIcon": "ASSETS/X.TEX"}], "traits": [{"apiName": "T", "name": "Mage", "icon": "a/b.dds"}]}}, "items": [{"apiName": "DA_1", "name": "Épée", "icon": "i.tex"}, {"apiName": "TFT_2", "name": "Non"}]});
        let d = parse_tft(&j).unwrap();
        assert_eq!(d.set, "15");
        assert_eq!(d.units["A"].icon, format!("{CD}game/assets/x.png"));
        assert_eq!(d.traits["T"].icon, format!("{CD}game/a/b.png"));
        assert_eq!(d.items.len(), 1);
    }

    #[test]
    fn dragon() {
        let mut d = TftData { set: "18".into(), ..Default::default() };
        let c = json!({"data": {"DA_Ashe19": {"name": "Ashe", "cost": 2, "image": {"full": "S.png", "icon": "I.png"}}}});
        let t = json!({"data": {"DA_Jazz19": {"name": "Jazz", "image": {"full": "J.png"}}}});
        add_dragon(&mut d, "16.24.1", &c, &t);
        assert_eq!(d.set, "19");
        assert!(d.units["DA_Ashe19"].icon.ends_with("/16.24.1/img/tft-champion/I.png"));
        assert!(d.traits["DA_Jazz19"].icon.ends_with("/img/tft-trait/J.png"));
    }
}
