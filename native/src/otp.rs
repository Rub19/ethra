use crate::history::{Game, Participant};
use crate::lol::{img_item, is_completed, DD};
use crate::match_tabs::{events, icons, mmss, no_timeline, Out};
use crate::meta_tabs::board_key;
use crate::opgg::{call, main_position, opgg_pos, Build};
use crate::page_profile::{col, row, toned, txt};
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::collections::BTreeMap;

const PER_REGION: usize = 4;
const MIN_PLAY: i64 = 100;
const MIN_GAMES: i64 = 10;
const MIN_PLAYERS: usize = 3;
const MAX_AGE_MS: i64 = 45 * 86_400_000;
const STEPS: [i64; 3] = [3865, 3866, 3867];
const FINAL: [i64; 5] = [3869, 3870, 3871, 3876, 3877];

fn ranking<T: Ord>(list: Vec<T>) -> Vec<(T, i64)> {
    let mut count: BTreeMap<T, i64> = BTreeMap::new();
    for x in list {
        *count.entry(x).or_default() += 1;
    }
    let mut out: Vec<(T, i64)> = count.into_iter().collect();
    out.sort_by_key(|x| Reverse(x.1));
    out
}

fn is_boots(d: &DD, id: i64) -> bool {
    d.items.get(&id).is_some_and(|x| x.total > 300 && x.tags.iter().any(|t| t == "Boots"))
}

fn before_upgrade(d: &DD, id: i64) -> i64 {
    if !is_boots(d, id) {
        return id;
    }
    d.items.get(&id).and_then(|x| x.from.iter().copied().find(|f| is_boots(d, *f))).unwrap_or(id)
}

pub fn collect(d: &DD, champ: i64, pos: &str, since: i64, list: &[(String, Value)]) -> Option<Build> {
    let int = |v: &Value| v.as_i64().unwrap_or(0);
    let want = pos.to_uppercase();
    let (mut games, mut wins) = (0, 0);
    let (mut players, mut runes, mut spells, mut items) = (vec![], vec![], vec![], vec![]);
    for (name, v) in list {
        let known = games;
        for g in v["data"]["game_history"].as_array().into_iter().flatten() {
            let p = &g["participants"][0];
            let at = g["created_at"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.timestamp_millis()).unwrap_or(0);
            let ranked = matches!(g["game_type"].as_str(), Some("SOLORANKED" | "FLEXRANKED"));
            let ended = matches!(p["stats"]["result"].as_str(), Some("WIN" | "LOSE"));
            if at < since || !ranked || !ended || int(&p["champion_id"]) != champ || p["position"].as_str() != Some(want.as_str()) {
                continue;
            }
            games += 1;
            wins += i64::from(p["stats"]["result"] == "WIN");
            let r = &p["rune"];
            runes.push((int(&r["primary_page_id"]), int(&r["primary_rune_id"]), int(&r["secondary_page_id"])));
            let mut pair: Vec<i64> = p["spells"].as_array().into_iter().flatten().map(int).collect();
            pair.sort();
            if pair.len() == 2 {
                spells.push(pair);
            }
            let mut bag: Vec<i64> = p["items"].as_array().into_iter().flatten().chain([&p["role_bound_item"]]).map(|x| before_upgrade(d, int(x))).filter(|id| is_boots(d, *id) || is_completed(d, *id) || FINAL.contains(id)).collect();
            bag.sort();
            bag.dedup();
            items.extend(bag);
        }
        if games > known {
            players.push(name.clone());
        }
    }
    if games < MIN_GAMES || players.len() < MIN_PLAYERS {
        return None;
    }
    let (primary, keystone, sub) = ranking(runes).first()?.0;
    let mut shod = false;
    let core = ranking(items).into_iter().filter(|x| x.1 * 5 >= games).map(|x| x.0).filter(|id| !is_boots(d, *id) || !std::mem::replace(&mut shod, true)).take(8).collect();
    Some(Build {
        source: "otp",
        games,
        wins,
        primary,
        sub,
        perks: vec![keystone],
        spells: ranking(spells).into_iter().next().map(|x| x.0).unwrap_or_default(),
        core,
        position: pos.to_string(),
        players,
        ..Default::default()
    })
}

pub async fn build(d: &DD, champ: i64, position: &str) -> Option<Build> {
    let key = board_key(&d.champs.get(&champ)?.id);
    let pos = match opgg_pos(position).unwrap_or(position) {
        "" | "NONE" => main_position(d, champ).await.ok()?,
        p => p.to_string(),
    };
    let board = |region: &str| call("lol_list_champion_leaderboard", json!({"region": region, "champion": key, "desired_output_fields": ["leaderboard[].summoner.{game_name,tagline}", "leaderboard[].most_champion_stat.{play,win}"]}));
    let (kr, euw) = tokio::join!(board("KR"), board("EUW"));
    let mut set = tokio::task::JoinSet::new();
    for (region, v) in [("KR", kr), ("EUW", euw)] {
        let v = v.unwrap_or_default();
        let play = |x: &Value| x["most_champion_stat"]["play"].as_i64().unwrap_or(0);
        let mut rows: Vec<&Value> = v["leaderboard"].as_array().into_iter().flatten().filter(|x| play(x) >= MIN_PLAY).collect();
        rows.sort_by_key(|x| Reverse(play(x)));
        for x in rows.into_iter().take(PER_REGION) {
            let name = x["summoner"]["game_name"].as_str().unwrap_or_default().to_string();
            let args = json!({"game_name": name, "tag_line": x["summoner"]["tagline"], "region": region, "limit": 20, "desired_output_fields": ["data.game_history[].{created_at,game_type}", "data.game_history[].participants[].{champion_id,position,items,rune,spells,role_bound_item}", "data.game_history[].participants[].stats.{result}"]});
            set.spawn(async move { (name, call("lol_list_summoner_matches", args).await.unwrap_or_default()) });
        }
    }
    let mut list = set.join_all().await;
    list.sort_by(|a, b| a.0.cmp(&b.0));
    collect(d, champ, &pos, crate::text::now_ms() - MAX_AGE_MS, &list)
}

fn item_name(d: &DD, id: i64) -> String {
    d.items.get(&id).map(|x| x.name.clone()).unwrap_or_default()
}

pub fn quest(items: &[i64], d: &DD) -> Option<String> {
    let at = STEPS.iter().rposition(|id| items.contains(id))?;
    let now = item_name(d, STEPS[at]);
    Some(match STEPS.get(at + 1) {
        Some(next) => tf!("{now}, puis {}", "{now}, then {}", item_name(d, *next)),
        None => tf!("{now} : amélioration gratuite", "{now}: free upgrade"),
    })
}

fn steps(all: &[&Value], pid: i64) -> [Option<i64>; 4] {
    let mut out = [None; 4];
    for e in all.iter().filter(|e| e["participantId"].as_i64() == Some(pid)) {
        let id = e["itemId"].as_i64().unwrap_or(0);
        let step = STEPS.iter().position(|x| *x == id).or(FINAL.contains(&id).then_some(3));
        let reached = match e["type"].as_str() {
            Some("ITEM_PURCHASED") => step,
            Some("ITEM_DESTROYED") => step.map(|i| i + 1).filter(|i| *i < 4),
            _ => None,
        };
        if let Some(i) = reached {
            out[i] = e["timestamp"].as_i64();
        }
    }
    out
}

pub fn report(g: &Game, p: &Participant, frames: &[Value], d: &DD) -> Out {
    let mut out = Out { cols: vec![col(tr!("Étape", "Step"), 0.0), col("", 60.0), col(tr!("Toi", "You"), 120.0), col(tr!("Support adverse", "Enemy support"), 150.0), col(tr!("Écart", "Gap"), 120.0)], ..Default::default() };
    if frames.is_empty() {
        out.note = no_timeline();
        return out;
    }
    let all = events(frames);
    let mine = steps(&all, p.participant_id);
    if mine.iter().all(Option::is_none) {
        out.note = tr!("Tu n'as pas joué avec l'objet de support dans cette partie.", "You didn't play with the support item in this game.").into();
        return out;
    }
    let found = |s: &[Option<i64>; 4]| s.iter().flatten().count();
    let foe = g.participants.iter().filter(|x| x.team_id != p.team_id).map(|x| steps(&all, x.participant_id)).max_by_key(found).unwrap_or_default();
    let time = |t: Option<i64>| t.map(mmss).unwrap_or_else(|| "—".into());
    for i in 0..4 {
        let (label, icon) = match STEPS.get(i) {
            Some(id) => (item_name(d, *id), img_item(d, *id)),
            None => (tr!("Amélioration finale", "Final upgrade").into(), String::new()),
        };
        let gap = match (mine[i], foe[i]) {
            (Some(a), Some(b)) if a / 1000 == b / 1000 => toned(tr!("Égal", "Tie"), 4),
            (Some(a), Some(b)) => toned(format!("{} {}", mmss((a - b).abs()), if a < b { tr!("avant", "earlier") } else { tr!("après", "later") }), if a < b { 1 } else { 2 }),
            _ => toned("—", 4),
        };
        out.rows.push(row(vec![txt(label), icons(vec![icon]), txt(time(mine[i])), txt(time(foe[i])), gap], ""));
    }
    if let (Some(a), Some(b)) = (mine[2], foe[2]) {
        if a + 60_000 <= b {
            out.good.push(tf!("Quête de support finie {} avant le support adverse.", "Support quest finished {} before the enemy support.", mmss(b - a)));
        } else if b + 60_000 <= a {
            out.work.push(tf!("Quête de support finie {} après le support adverse.", "Support quest finished {} after the enemy support.", mmss(a - b)));
        }
    }
    out.note = tr!("Heure de chaque étape de l'objet de support. Un tiret : étape pas atteinte, ou absente de la chronologie.", "Time of each step of the support item. A dash: step not reached, or missing from the timeline.").into();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lol::Item;

    fn dd() -> DD {
        let mut d = DD::default();
        let mut add = |id: i64, name: &str, total: i64, tags: &[&str], from: &[i64], into: bool| {
            d.items.insert(id, Item { name: name.into(), total, tags: tags.iter().map(|t| t.to_string()).collect(), from: from.to_vec(), into, ..Default::default() });
        };
        add(3006, "Jambières", 1100, &["Boots"], &[1001], true);
        add(3172, "Jambières améliorées", 1100, &["Boots"], &[3006], false);
        add(3031, "Lame", 3400, &[], &[], false);
        add(3865, "Atlas", 400, &[], &[], false);
        add(3866, "Boussole", 400, &[], &[], false);
        add(3867, "Trésor", 400, &[], &[], true);
        d
    }

    #[test]
    fn specialists_need_a_real_sample() {
        let game = |champ: i64, result: &str, at: &str| json!({"created_at": at, "game_type": "SOLORANKED", "participants": [{"champion_id": champ, "position": "ADC", "items": [3031, 1001], "role_bound_item": 3172, "rune": {"primary_page_id": 8000, "primary_rune_id": 8008, "secondary_page_id": 8300}, "spells": [7, 4], "stats": {"result": result}}]});
        let new = "2026-12-20T10:00:00+09:00";
        let one = json!({"data": {"game_history": [game(222, "WIN", new), game(222, "WIN", new), game(222, "LOSE", new), game(222, "LOSE", new), game(222, "UNKNOWN", new), game(12, "WIN", new), game(222, "WIN", "2025-01-01T10:00:00+09:00")]}});
        let list: Vec<(String, Value)> = ["A", "B", "C"].iter().map(|n| (n.to_string(), one.clone())).collect();
        let since = 1_780_000_000_000;
        let b = collect(&dd(), 222, "adc", since, &list).unwrap();
        assert_eq!((b.games, b.wins, b.players.len()), (12, 6, 3));
        assert_eq!((b.core, b.spells, b.perks), (vec![3006, 3031], vec![4, 7], vec![8008]));
        assert!(collect(&dd(), 222, "adc", since, &list[..2]).is_none());
        assert!(collect(&dd(), 222, "mid", since, &list).is_none());
    }

    #[test]
    fn support_quest() {
        let d = dd();
        assert_eq!(quest(&[3865, 1001], &d).unwrap(), "Atlas, puis Boussole");
        assert_eq!(quest(&[3867], &d).unwrap(), "Trésor : amélioration gratuite");
        assert!(quest(&[3876], &d).is_none());
        let e = |kind: &str, id: i64, t: i64| json!({"type": kind, "itemId": id, "timestamp": t, "participantId": 5});
        let l = [e("ITEM_PURCHASED", 3865, 5), e("ITEM_DESTROYED", 3865, 400), e("ITEM_DESTROYED", 3866, 800), e("ITEM_PURCHASED", 3876, 900), e("ITEM_DESTROYED", 3867, 900)];
        assert_eq!(steps(&l.iter().collect::<Vec<_>>(), 5), [Some(5), Some(400), Some(800), Some(900)]);
        assert_eq!(steps(&l.iter().collect::<Vec<_>>(), 6), [None; 4]);
    }
}
