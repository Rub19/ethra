use crate::text::{ago, d1, d2, fr, pct0};
use crate::{good, ms, ss, stat, GsData, GsGame, GsLine, GsList, GsMode};
use serde_json::Value;

pub const API: &str = "https://ch.tetr.io/api/users";

pub fn valid(name: &str) -> bool {
    (3..=30).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn grade(r: &str) -> String {
    match r {
        "" | "z" => tr!("Pas encore de rang", "No rank yet").into(),
        r => tf!("Rang {}", "Rank {}", r.to_uppercase()),
    }
}

pub fn past(me: &Value, games: &Value) -> Vec<(crate::annee::Past, String)> {
    let id = &me["data"]["_id"];
    games["data"]["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let two = g["results"]["leaderboard"].as_array()?;
            let mine = two.iter().find(|p| &p["id"] == id)?;
            let foe = two.iter().find(|p| &p["id"] != id)?;
            let win = if num(&mine["wins"]) > num(&foe["wins"]) { 1 } else { 2 };
            Some((crate::annee::Past { at: when(&g["ts"]), win, ..Default::default() }, String::new()))
        })
        .collect()
}

pub fn clock(ms: f64) -> String {
    let s = ms / 1000.0;
    crate::lang::dec(if s < 60.0 { format!("{s:.3} s") } else { format!("{}:{:06.3}", (s / 60.0) as i64, s % 60.0) })
}

fn when(v: &Value) -> i64 {
    v.as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map_or(0, |d| d.timestamp_millis())
}

pub fn stats(out: &mut GsData, get: &dyn Fn(&str) -> std::sync::Arc<Value>) {
    let user = get("joueur");
    let user = &user["data"];
    let Some(name) = user["username"].as_str() else { return };
    out.name = ss(name.to_uppercase());
    if let (Some(id), Some(rev)) = (user["_id"].as_str(), user["avatar_revision"].as_i64().filter(|r| *r > 0)) {
        out.avatar = ss(format!("https://tetr.io/user-content/avatars/{id}.jpg?rv={rev}"));
    }
    out.note = ss(tr!("Données publiques de TETRA CHANNEL.", "Public data from TETRA CHANNEL."));
    let league = get("ligue");
    let l = &league["data"];
    let (played, won) = (num(&l["gamesplayed"]), num(&l["gameswon"]));
    let hours = num(&user["gametime"]) / 3600.0;
    out.sub = ss(if hours >= 1.0 { tf!("{} parties classées, {} heures de jeu", "{} ranked games, {} hours played", fr(played as i64), fr(hours as i64)) } else { tf!("{} parties classées", "{} ranked games", fr(played as i64)) });
    if played > 0.0 {
        let rank = l["rank"].as_str().unwrap_or_default();
        out.rank = ss(grade(rank));
        let place = l["standing"].as_i64().filter(|p| *p > 0);
        out.rank_sub = ss(place.map(|p| tf!("N° {} mondial", "No. {} worldwide", fr(p))).unwrap_or_default());
        out.big = if num(&l["tr"]) > 0.0 { stat(fr(num(&l["tr"]) as i64), "TR", 0) } else { stat(pct0(won / played), tr!("de victoires", "win rate"), good(won * 2.0 >= played)) };
        out.stats = ms(vec![
            stat(pct0(won / played), tr!("Victoires", "Wins"), good(won * 2.0 >= played)),
            stat(d1(num(&l["apm"])), tr!("Attaque par minute", "Attack per minute"), 0),
            stat(d2(num(&l["pps"])), tr!("Pièces par seconde", "Pieces per second"), 0),
            stat(d1(num(&l["vs"])), tr!("Score de duel", "Versus score"), 0),
        ]);
    } else {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie classée", "No ranked games")), ss(tr!("Joue en Tetra League pour voir ton rang ici.", "Play Tetra League to see your rank here.")));
    }
    let modes: Vec<GsMode> = [("sprint", tr!("40 lignes", "40 Lines")), ("blitz", "Blitz"), ("zenith", "Quick Play")]
        .into_iter()
        .filter_map(|(k, title)| {
            let v = get(k);
            let rec = &v["data"]["record"];
            let r = &rec["results"];
            let (value, label) = match k {
                "sprint" => (clock(num(&r["stats"]["finaltime"])), tr!("meilleur temps", "best time")),
                "blitz" => (fr(num(&r["stats"]["score"]) as i64), tr!("meilleur score", "best score")),
                _ => (format!("{} m", fr(num(&r["stats"]["zenith"]["altitude"]) as i64)), tr!("altitude de la semaine", "altitude this week")),
            };
            let place = v["data"]["rank"].as_i64().filter(|p| *p > 0);
            rec.is_object().then(|| GsMode { title: ss(title), sub: ss(place.map(|p| tf!("N° {} mondial", "No. {} worldwide", fr(p))).unwrap_or_else(|| ago(when(&rec["ts"])))), value: ss(value), label: ss(label), stats: ms(vec![stat(d2(num(&r["aggregatestats"]["pps"])), tr!("pièces par seconde", "pieces per second"), 0)]), ..Default::default() })
        })
        .collect();
    out.modes = ms(modes);
    let recent = get("parties");
    let id = user["_id"].as_str().unwrap_or_default();
    let games: Vec<(bool, GsGame)> = recent["data"]["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let two = g["results"]["leaderboard"].as_array()?;
            let me = two.iter().find(|p| p["id"] == id)?;
            let foe = two.iter().find(|p| p["id"] != id)?;
            let (a, b) = (num(&me["wins"]), num(&foe["wins"]));
            let win = a > b;
            Some((win, GsGame {
                title: ss(tf!("Contre {}", "Against {}", foe["username"].as_str().unwrap_or("?").to_uppercase())),
                sub: ss(ago(when(&g["ts"]))),
                kda: ss(tf!("{} att./min", "{} APM", d1(num(&me["stats"]["apm"])))),
                kd: ss(tf!("{} pièces/s", "{} PPS", d2(num(&me["stats"]["pps"])))),
                score: ss(format!("{a} - {b}")),
                result: good(win),
                result_text: ss(if win { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }),
                ..Default::default()
            }))
        })
        .collect();
    out.strip = ms(games.iter().map(|g| g.0).collect());
    out.games = ms(games.into_iter().map(|g| g.1).collect());
    let mut past: Vec<(i64, GsLine)> = l["past"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, s)| {
            let n = num(&s["gamesplayed"]);
            Some((k.parse().ok()?, GsLine { title: ss(tf!("Saison {k}", "Season {k}")), sub: ss(tf!("{} parties", "{} games", fr(n as i64))), value: ss(grade(s["rank"].as_str().unwrap_or_default())), note: ss(format!("{} TR", fr(num(&s["tr"]) as i64))), ..Default::default() }))
        })
        .collect();
    past.sort_by_key(|x| std::cmp::Reverse(x.0));
    if !past.is_empty() {
        out.right = ms(vec![GsList { title: ss(tr!("Saisons passées", "Past seasons")), note: ss(""), lines: ms(past.into_iter().map(|x| x.1).collect()) }]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;
    use std::sync::Arc;

    #[test]
    fn a_player_page_is_built() {
        let side = |id: &str, wins: i64| json!({"id": id, "username": id, "wins": wins, "stats": {"apm": 50.0, "pps": 2.0}});
        let get = |k: &str| {
            Arc::new(match k {
                "joueur" => json!({"data": {"_id": "a", "username": "moi", "gametime": 7300.0}}),
                "ligue" => json!({"data": {"gamesplayed": 10, "gameswon": 6, "tr": 12000.4, "rank": "s+", "standing": 42, "apm": 40.0, "pps": 1.5, "vs": 80.0, "past": {"1": {"gamesplayed": 5, "rank": "a", "tr": 9000}, "2": {"gamesplayed": 8, "rank": "z", "tr": -1}}}}),
                "sprint" => json!({"data": {"rank": 7, "record": {"ts": "2026-01-01T00:00:00.000Z", "results": {"aggregatestats": {"pps": 2.0}, "stats": {"finaltime": 83621.6}}}}}),
                "parties" => json!({"data": {"entries": [{"ts": "2026-01-01T00:00:00.000Z", "results": {"leaderboard": [side("a", 7), side("b", 4)]}}, {"ts": "x", "results": {"leaderboard": [side("b", 7), side("a", 5)]}}, {"results": {}}]}}),
                _ => Value::Null,
            })
        };
        let mut out = GsData::default();
        stats(&mut out, &get);
        assert_eq!((out.rank.as_str(), out.modes.row_count(), out.games.row_count()), ("Rang S+", 1, 2));
        assert_eq!(out.modes.row_data(0).unwrap().value, "1:23,622");
        assert_eq!(out.strip.iter().collect::<Vec<_>>(), [true, false]);
        assert_eq!(out.right.row_data(0).unwrap().lines.row_data(0).unwrap().title, "Saison 2");
        assert_eq!(past(&get("joueur"), &get("parties")).iter().map(|p| p.0.win).collect::<Vec<_>>(), [1, 2]);
        stats(&mut GsData::default(), &|_: &str| Arc::new(Value::Null));
        assert!(valid("garbo_1") && !valid("a/b") && !valid("x"));
    }
}
