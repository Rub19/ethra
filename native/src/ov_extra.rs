use crate::lol::{history, img_champ, img_emblem, ranked, title_tier, tier_index, DD};
use crate::opgg::call;
use crate::{ss, OvPlayer, OvRow};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Pl {
    pub puuid: String,
    pub name: String,
    pub champ: i64,
    pub ally: bool,
    pub me: bool,
    pub tier: String,
    pub rank: String,
    pub wr: String,
    pub sub: String,
    pub hot: bool,
}

pub struct Pos {
    pub x: f32,
    pub y: f32,
}

pub const BOXES: [(&str, &str, f32, f32); 6] = [("alerts", "Alertes", 0.5, 0.075), ("skill", "Compétence", 0.5, 0.74), ("panel", "Panneau", 0.93, 0.3), ("loading", "Chargement", 0.5, 0.88), ("tab", "Tab", 0.5, 0.16), ("aram", "Augments", 0.12, 0.3)];

static PLAYERS: Mutex<Option<(i64, Vec<Pl>)>> = Mutex::new(None);
pub static OPEN: AtomicBool = AtomicBool::new(false);
static AUGS: Mutex<Option<(i64, Vec<(String, i64, f64)>)>> = Mutex::new(None);

pub fn pos(key: &str) -> Pos {
    let saved: HashMap<String, (f32, f32)> = crate::store::load("rw-ov-pos").unwrap_or_default();
    let def = BOXES.iter().find(|b| b.0 == key).map(|b| (b.2, b.3)).unwrap_or((0.5, 0.5));
    let (x, y) = saved.get(key).copied().unwrap_or(def);
    Pos { x, y }
}

pub fn set_pos(key: &str, x: f32, y: f32) {
    let mut saved: HashMap<String, (f32, f32)> = crate::store::load("rw-ov-pos").unwrap_or_default();
    saved.insert(key.to_string(), (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
    crate::store::save("rw-ov-pos", &saved);
}

pub fn reset_pos() {
    crate::store::remove(&["rw-ov-pos".to_string()]);
}

pub fn summary(puuid: &str, champ: i64, games: &[crate::history::Game]) -> (String, String, bool) {
    let mine: Vec<&crate::history::Participant> = games.iter().filter(|g| g.game_duration >= 300).filter_map(|g| g.find(puuid).or_else(|| Some(g.me()))).collect();
    if mine.is_empty() {
        return (String::new(), "Aucune partie récente".into(), false);
    }
    let wins = mine.iter().filter(|p| crate::history::win(p)).count();
    let on = mine.iter().filter(|p| p.champion_id == champ).count();
    let streak = mine.iter().take(3).filter(|p| crate::history::win(p)).count() == 3.min(mine.len()) && mine.len() >= 3;
    let sub = match on {
        0 => "Pas joué récemment".to_string(),
        n if n * 2 >= mine.len() && n >= 8 => format!("One-trick : {n} parties sur {}", mine.len()),
        n => format!("{n} partie{} sur ce champion", if n > 1 { "s" } else { "" }),
    };
    (format!("{} % sur {}", (wins * 100) / mine.len(), mine.len()), sub, streak)
}

pub async fn load_players() -> Option<(i64, Vec<Pl>)> {
    let s = crate::net::get("/lol-gameflow/v1/session").await.ok()?;
    let id = s["gameData"]["gameId"].as_i64().unwrap_or(0);
    if let Some(c) = PLAYERS.lock().unwrap().clone().filter(|c| c.0 == id && id != 0) {
        return Some(c);
    }
    let my = crate::net::get("/lol-summoner/v1/current-summoner").await.ok().and_then(|m| m["puuid"].as_str().map(String::from)).unwrap_or_default();
    let team = |k: &str| s["gameData"][k].as_array().cloned().unwrap_or_default();
    let (one, two) = (team("teamOne"), team("teamTwo"));
    let mine_two = two.iter().any(|p| p["puuid"].as_str() == Some(my.as_str()));
    let mut list: Vec<Pl> = vec![];
    for (arr, ally) in [(&one, !mine_two), (&two, mine_two)] {
        for p in arr.iter() {
            let puuid = p["puuid"].as_str().unwrap_or_default().to_string();
            let name = p["gameName"].as_str().or(p["summonerName"].as_str()).unwrap_or_default().to_string();
            list.push(Pl { me: puuid == my && !puuid.is_empty(), puuid, name, champ: p["championId"].as_i64().unwrap_or(0), ally, ..Default::default() });
        }
    }
    let hs: Vec<_> = list
        .iter()
        .map(|p| {
            let (puuid, champ) = (p.puuid.clone(), p.champ);
            tokio::spawn(async move {
                if puuid.is_empty() {
                    return (String::new(), String::new(), String::new(), String::new(), false);
                }
                let (r, h) = tokio::join!(ranked(&puuid), history(&puuid, 20));
                let q = r.ok().and_then(|m| m.get("RANKED_SOLO_5x5").cloned()).filter(|q| !q.tier.is_empty() && q.tier != "NONE");
                let rank = q.as_ref().map(|q| format!("{} {} {} LP", title_tier(&q.tier), if tier_index(&q.tier) >= 7 { "" } else { q.division.as_str() }, q.league_points).replace("  ", " ")).unwrap_or_else(|| "Non classé".into());
                let (wr, sub, hot) = summary(&puuid, champ, &h.unwrap_or_default());
                (q.map(|q| q.tier).unwrap_or_default(), rank, wr, sub, hot)
            })
        })
        .collect();
    for (p, h) in list.iter_mut().zip(hs) {
        if let Ok((tier, rank, wr, sub, hot)) = h.await {
            p.tier = tier;
            p.rank = rank;
            p.wr = wr;
            p.sub = sub;
            p.hot = hot;
        }
    }
    let out = (id, list);
    *PLAYERS.lock().unwrap() = Some(out.clone());
    Some(out)
}

pub fn to_ov(d: Option<&DD>, list: &[Pl], ally: bool) -> Vec<OvPlayer> {
    list.iter()
        .filter(|p| p.ally == ally)
        .map(|p| OvPlayer {
            name: ss(if p.name.is_empty() { "Joueur" } else { &p.name }),
            champ: ss(d.map(|d| img_champ(d, p.champ)).unwrap_or_default()),
            rank: ss(&p.rank),
            emblem: ss(if p.tier.is_empty() { String::new() } else { img_emblem(&p.tier) }),
            wr: ss(&p.wr),
            sub: ss(&p.sub),
            me: p.me,
            hot: p.hot,
            color: if p.tier.is_empty() { slint::Color::from_rgb_u8(0x9a, 0x91, 0x8a) } else { crate::lol::tier_color(&p.tier) },
        })
        .collect()
}

pub fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out
}

pub fn best_augments(v: &Value) -> Vec<(String, i64, f64)> {
    let mut list: Vec<(String, i64, f64)> = v["data"]["augments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["popular"].as_f64().unwrap_or(0.0) >= 0.05)
        .map(|a| (strip(a["name"].as_str().unwrap_or_default()), a["tier"].as_i64().unwrap_or(9), a["performance"].as_f64().unwrap_or(0.0)))
        .filter(|a| !a.0.is_empty())
        .collect();
    list.sort_by(|a, b| a.1.cmp(&b.1).then(b.2.total_cmp(&a.2)));
    list.truncate(6);
    list
}

pub async fn augments(champ: i64) -> Vec<(String, i64, f64)> {
    if let Some(c) = AUGS.lock().unwrap().clone().filter(|c| c.0 == champ) {
        return c.1;
    }
    let v = call("lol_list_aram_augments", json!({"champion_id": champ, "lang": "fr_FR"})).await.unwrap_or(Value::Null);
    let list = best_augments(&v);
    if list.is_empty() {
        return list;
    }
    *AUGS.lock().unwrap() = Some((champ, list.clone()));
    list
}

pub fn aug_rows(list: &[(String, i64, f64)]) -> Vec<OvRow> {
    list.iter().map(|(n, t, p)| crate::overlay::row("", n, format!("{p:.0}"), if *t <= 3 { 1 } else { 0 }, (*p / 100.0) as f32)).collect()
}

pub fn watch_tab() {
    std::thread::spawn(|| {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_TAB};
        let mut last = false;
        loop {
            let down = unsafe { GetAsyncKeyState(VK_TAB as i32) } as u16 & 0x8000 != 0;
            if down != last {
                last = down;
                let _ = slint::invoke_from_event_loop(move || crate::overlay::set_tab(down));
            }
            std::thread::sleep(std::time::Duration::from_millis(if OPEN.load(Ordering::SeqCst) { 40 } else { 500 }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn augments_order() {
        let v = json!({"data": {"augments": [
            {"name": "Rare", "tier": 5, "performance": 170.0, "popular": 0.0},
            {"name": "Moyen", "tier": 4, "performance": 93.5, "popular": 0.1},
            {"name": "Bon", "tier": 3, "performance": 80.0, "popular": 0.2},
            {"name": "Top", "tier": 3, "performance": 93.4, "popular": 0.16}
        ]}});
        let names: Vec<String> = best_augments(&v).into_iter().map(|a| a.0).collect();
        assert_eq!(names, ["Top", "Bon", "Moyen"]);
    }

    #[test]
    fn tags_and_summary() {
        assert_eq!(strip("<b>À plein</b> gaz"), "À plein gaz");
        let (wr, sub, _) = summary("x", 1, &[]);
        assert_eq!((wr.as_str(), sub.as_str()), ("", "Aucune partie récente"));
    }
}
