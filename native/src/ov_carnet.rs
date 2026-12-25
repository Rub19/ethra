use crate::lol::{img_champ, DD};
use crate::opgg::champ_id;
use crate::store::Settings;
use crate::suivi::{Duel, Goal, FEELS};
use crate::text::{d1, d2, mmss};
use crate::{ss, OvDuel, OvGoal};
use serde_json::Value;
use std::sync::Mutex;

const WARD: i64 = 2055;
const WARM_UP: f64 = 180.0;
const EARLY: f64 = 300.0;
const NOTE_SHOWN: usize = 150;

fn players(g: &Value) -> &[Value] {
    g["allPlayers"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn me(g: &Value) -> Option<&Value> {
    let id = g["activePlayer"]["riotId"].as_str()?;
    players(g).iter().find(|p| p["riotId"] == id)
}

fn time(g: &Value) -> f64 {
    g["gameData"]["gameTime"].as_f64().unwrap_or(0.0)
}

fn rift(g: &Value) -> bool {
    g["gameData"]["mapNumber"].as_i64() == Some(11)
}

fn first_death(g: &Value, me: &Value) -> Option<f64> {
    let mine = |v: &Value| v.is_string() && ["riotIdGameName", "summonerName", "riotId"].iter().any(|k| me[*k] == *v);
    g["events"]["Events"].as_array()?.iter().filter(|e| e["EventName"] == "ChampionKill" && mine(&e["VictimName"])).filter_map(|e| e["EventTime"].as_f64()).reduce(f64::min)
}

#[derive(Default)]
struct Ward {
    t: f64,
    seen: bool,
}

impl Ward {
    fn step(&mut self, g: &Value) -> bool {
        let t = time(g);
        if t < self.t {
            self.seen = false;
        }
        self.t = t;
        self.seen |= me(g).and_then(|m| m["items"].as_array()).into_iter().flatten().any(|i| i["itemID"].as_i64() == Some(WARD));
        self.seen
    }
}

static BOUGHT: Mutex<Ward> = Mutex::new(Ward { t: 0.0, seen: false });

pub fn ward_seen(g: &Value) -> bool {
    BOUGHT.lock().unwrap().step(g)
}

pub fn goal_view(goal: &Goal, g: &Value, ward: bool) -> Option<OvGoal> {
    let me = me(g).filter(|_| rift(g))?;
    let (t, score) = (time(g), |k: &str| me["scores"][k].as_f64().unwrap_or(0.0));
    let pace = |v: f64| (v / goal.target.max(0.01), if t < WARM_UP { 0 } else if v >= goal.target { 1 } else { 2 });
    let minutes = (t / 60.0).max(1.0);
    let (value, (bar, tone)) = match goal.key.as_str() {
        "farm" if me["position"] != "UTILITY" => {
            let v = (score("creepScore") / minutes * 10.0).round() / 10.0;
            (d1(v), pace(v))
        }
        "vision" => {
            let v = (score("wardScore") / minutes * 100.0).round() / 100.0;
            (d2(v), pace(v))
        }
        "morts" => {
            let v = score("deaths");
            (format!("{v:.0}"), (v / goal.target.max(1.0), if v > goal.target { 2 } else { 1 }))
        }
        "tot" => {
            let end = goal.target * 60.0;
            match (score("deaths") > 0.0, first_death(g, me)) {
                (false, _) if t < end => (tf!("encore {}", "{} left", mmss(end - t)), (t / end, 0)),
                (false, _) => (tr!("Tenu", "Met").into(), (1.0, 1)),
                (true, Some(at)) if at >= end => (tr!("Tenu", "Met").into(), (1.0, 1)),
                (true, Some(at)) => (tf!("Mort à {}", "Died at {}", mmss(at)), (at / end, 2)),
                (true, None) if t < end => (tr!("Manqué", "Missed").into(), (t / end, 2)),
                _ => return None,
            }
        }
        "pink" => if ward { (tr!("Achetée", "Bought").into(), (1.0, 1)) } else { (tr!("Pas encore", "Not yet").into(), (0.0, 0)) },
        _ => return None,
    };
    Some(OvGoal { head: ss(tr!("ton objectif", "your goal")), title: ss(goal.title()), value: ss(value), bar: bar.clamp(0.0, 1.0) as f32, tone })
}

pub fn rivals(g: &Value, d: &DD) -> Option<(i64, i64)> {
    let me = me(g).filter(|_| rift(g))?;
    let spot = me["position"].as_str().filter(|p| !p.is_empty())?;
    let foe = players(g).iter().find(|p| p["team"] != me["team"] && p["position"] == spot)?;
    let id = |p: &Value| champ_id(d, p["championName"].as_str().unwrap_or_default());
    Some((id(me), id(foe))).filter(|(a, b)| *a > 0 && *b > 0)
}

pub fn duel_time(cfg: &Settings, t: f64) -> bool {
    let always = cfg.ov_show.get("duel").is_none_or(|w| w == "always");
    cfg.ov_duel && (cfg.ov_duel_long || !always || t < EARLY)
}

pub fn duel_view(duel: &Duel, d: &DD) -> Option<OvDuel> {
    let note = duel.notes.first().map(|n| n.1.as_str()).unwrap_or_default();
    if duel.games == 0 && duel.feel.is_none() && note.is_empty() {
        return None;
    }
    let mut facts = vec![];
    if duel.games > 0 {
        facts.push(tf!("{} V - {} D", "{}W - {}L", duel.wins, duel.games - duel.wins));
        facts.push(tf!("{} morts en moyenne", "{} deaths on average", d1(duel.deaths)));
    }
    facts.extend(duel.feel.and_then(|i| FEELS.get(i)).map(|f| f.to_string()));
    let short = if note.chars().count() > NOTE_SHOWN { format!("{}…", note.chars().take(NOTE_SHOWN - 1).collect::<String>().trim_end()) } else { note.to_string() };
    let foe = d.champs.get(&duel.foe).map(|c| c.name.as_str()).unwrap_or(tr!("ton adversaire", "your opponent"));
    Some(OvDuel { art: ss(img_champ(d, duel.foe)), title: ss(tf!("contre {foe}", "vs {foe}")), facts: ss(facts.join(" · ")), note: ss(short) })
}

pub fn demo_goal() -> Goal {
    crate::suivi::goal_saved().unwrap_or(Goal { key: "morts".into(), at: 0, target: 6.0 })
}

pub fn demo_duel(champ: i64, foe: i64) -> Duel {
    let note = tr!("Exemple de note : garder mon contrôle pour le moment où il avance.", "Sample note: keep my crowd control for when they step up.");
    Duel { champ, foe, games: 7, wins: 4, deaths: 4.0, feel: Some(1), notes: vec![(0, note.into())], ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game(t: f64, position: &str, scores: Value, items: Value, events: Value) -> Value {
        json!({"gameData": {"gameTime": t, "mapNumber": 11}, "events": {"Events": events}, "activePlayer": {"riotId": "Moi#1"}, "allPlayers": [
            {"riotId": "Moi#1", "riotIdGameName": "Moi", "team": "ORDER", "championName": "Ahri", "position": position, "scores": scores, "items": items},
            {"riotId": "Lui#1", "riotIdGameName": "Lui", "team": "CHAOS", "championName": "Yasuo", "position": "MIDDLE", "scores": {}, "items": []}
        ]})
    }

    fn goal(key: &str, target: f64) -> Goal {
        Goal { key: key.into(), at: 0, target }
    }

    fn seen(g: &Goal, v: &Value, ward: bool) -> Option<(String, i32)> {
        goal_view(g, v, ward).map(|x| (x.value.to_string(), x.tone))
    }

    #[test]
    fn pace_goals_wait_three_minutes() {
        let v = |t: f64, cs: i64, spot: &str| game(t, spot, json!({"creepScore": cs, "wardScore": 14.0}), json!([]), json!([]));
        assert_eq!(seen(&goal("farm", 7.0), &v(120.0, 2, "MIDDLE"), false), Some(("1,0".into(), 0)));
        assert_eq!(seen(&goal("farm", 7.0), &v(600.0, 70, "MIDDLE"), false), Some(("7,0".into(), 1)));
        assert_eq!(seen(&goal("farm", 7.0), &v(600.0, 60, "MIDDLE"), false), Some(("6,0".into(), 2)));
        assert_eq!(seen(&goal("farm", 7.0), &v(600.0, 60, "UTILITY"), false), None);
        assert_eq!(seen(&goal("vision", 0.7), &v(1200.0, 0, "UTILITY"), false).unwrap().1, 1);
        let mut aram = v(600.0, 70, "");
        aram["gameData"]["mapNumber"] = json!(12);
        assert_eq!(seen(&goal("farm", 7.0), &aram, false), None);
    }

    #[test]
    fn deaths_goals() {
        let v = |t: f64, deaths: i64, events: Value| game(t, "MIDDLE", json!({"deaths": deaths}), json!([]), events);
        let kill = |who: &str, at: f64| json!([{"EventName": "ChampionKill", "VictimName": who, "EventTime": at}]);
        assert_eq!(seen(&goal("morts", 6.0), &v(900.0, 6, json!([])), false), Some(("6".into(), 1)));
        assert_eq!(seen(&goal("morts", 6.0), &v(900.0, 7, json!([])), false), Some(("7".into(), 2)));
        let early = goal("tot", 6.0);
        assert_eq!(seen(&early, &v(300.0, 0, kill("Lui", 200.0)), false), Some(("encore 1:00".into(), 0)));
        assert_eq!(seen(&early, &v(400.0, 0, json!([])), false), Some(("Tenu".into(), 1)));
        assert_eq!(seen(&early, &v(700.0, 1, kill("Moi", 500.0)), false), Some(("Tenu".into(), 1)));
        assert_eq!(seen(&early, &v(700.0, 2, kill("Moi", 250.0)), false), Some(("Mort à 4:10".into(), 2)));
        assert_eq!(seen(&early, &v(700.0, 1, json!([])), false), None);
    }

    #[test]
    fn a_control_ward_counts_until_the_next_game() {
        let v = |t: f64, items: Value| game(t, "MIDDLE", json!({}), items, json!([]));
        let mut w = Ward::default();
        assert!(!w.step(&v(100.0, json!([{"itemID": 1055}]))));
        assert!(w.step(&v(200.0, json!([{"itemID": 2055}]))));
        assert!(w.step(&v(300.0, json!([]))));
        assert!(!w.step(&v(10.0, json!([]))));
        assert_eq!(seen(&goal("pink", 1.0), &v(300.0, json!([])), true), Some(("Achetée".into(), 1)));
    }

    #[test]
    fn duel_needs_something_to_say() {
        let mut d = DD::default();
        for (id, name) in [(103, "Ahri"), (157, "Yasuo")] {
            d.champs.insert(id, crate::lol::Champ { id: name.into(), name: name.into(), ..Default::default() });
        }
        assert_eq!(rivals(&game(10.0, "MIDDLE", json!({}), json!([]), json!([])), &d), Some((103, 157)));
        assert_eq!(rivals(&game(10.0, "TOP", json!({}), json!([]), json!([])), &d), None);
        assert_eq!(rivals(&game(10.0, "", json!({}), json!([]), json!([])), &d), None);
        let empty = Duel { champ: 103, foe: 157, ..Default::default() };
        assert!(duel_view(&empty, &d).is_none());
        let v = duel_view(&Duel { games: 3, wins: 2, deaths: 4.0, notes: vec![(1, "é".repeat(300))], ..empty.clone() }, &d).unwrap();
        assert_eq!((v.title.as_str(), v.facts.as_str(), v.note.chars().count()), ("contre Yasuo", "2 V - 1 D · 4,0 morts en moyenne", NOTE_SHOWN));
        assert_eq!(duel_view(&Duel { feel: Some(2), ..empty }, &d).unwrap().facts.as_str(), "Difficile");
    }

    #[test]
    fn duel_leaves_after_five_minutes() {
        let on = Settings { ov_duel: true, ..Default::default() };
        assert!(!Settings::default().ov_duel && !Settings::default().ov_target && !Settings::default().ov_fixed);
        assert!(duel_time(&on, 299.0) && !duel_time(&on, 301.0) && !duel_time(&Settings::default(), 10.0));
        assert!(duel_time(&Settings { ov_duel_long: true, ..on.clone() }, 900.0));
        assert!(duel_time(&Settings { ov_show: [("duel".to_string(), "tab".to_string())].into(), ..on }, 900.0));
    }
}
