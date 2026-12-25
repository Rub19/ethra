use crate::moments::halves;
use crate::page_profile::{col, iconed, row, toned, txt};
use crate::text::pct0;
use crate::valo_api::*;
use crate::{ms, on_ui, spawn, ss, App};
use crate::{VAimData, VAimGame, VAimPart, VMatchData};
use std::collections::HashMap;
use std::sync::Arc;

pub const LAST: usize = 20;
const ENOUGH: usize = 3;

pub fn shares(h: &[i64; 3]) -> Option<[f64; 3]> {
    let all = h.iter().sum::<i64>();
    (all > 0).then(|| h.map(|x| x as f64 / all as f64))
}

pub fn pooled<'a>(list: impl Iterator<Item = &'a [i64; 3]>) -> [i64; 3] {
    list.fold([0; 3], |a, h| [a[0] + h[0], a[1] + h[1], a[2] + h[2]])
}

pub fn gap_tone(part: usize, points: i64) -> i32 {
    match part {
        _ if points.abs() < 2 => 0,
        0 => crate::good(points > 0),
        2 => crate::good(points < 0),
        _ => 0,
    }
}

pub struct Shots {
    pub id: String,
    pub at: i64,
    pub hits: [i64; 3],
}

pub fn series<'a>(all: impl Iterator<Item = &'a Arc<VMatch>>, now: &VMatch, who: &str) -> Vec<Shots> {
    let id = &now.match_info.match_id;
    let one = |m: &VMatch| m.stats().get(who).filter(|s| shares(&s.hits).is_some()).map(|s| Shots { id: m.match_info.match_id.clone(), at: m.match_info.game_start_millis, hits: s.hits });
    let mut out: Vec<Shots> = all.filter(|m| m.match_info.queue_id == now.match_info.queue_id && m.match_info.match_id != *id).filter_map(|m| one(m)).collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.at));
    out.truncate(LAST - 1);
    out.extend(one(now));
    out.sort_by_key(|s| s.at);
    out
}

pub fn known(m: &VMatch, who: &str) -> bool {
    m.stats().get(who).is_some_and(|s| shares(&s.hits).is_some())
}

pub fn weapon_key(d: &VD, w: String, agent: &str) -> String {
    if w == "ability" || w == "melee" || d.weapons.contains_key(&w) { w } else { format!("agent:{}", agent.to_lowercase()) }
}

pub fn weapon_face(d: &VD, w: &str) -> (String, String) {
    let agent = w.strip_prefix("agent:");
    let icon = agent.and_then(|x| d.agents.get(x)).map(|y| y.icon.clone()).or(d.weapons.get(w).map(|y| y.1.clone())).unwrap_or_default();
    let label = match w {
        "ability" => tr!("Compétences", "Abilities").to_string(),
        "melee" => tr!("Couteau", "Knife").to_string(),
        _ => match agent {
            Some(x) => tf!("Arme de {}", "{} weapon", d.agents.get(x).map(|y| y.name.clone()).unwrap_or_else(|| tr!("l'agent", "agent").into())),
            None => d.weapons.get(w).map(|y| y.0.clone()).unwrap_or_else(|| tr!("Arme", "Weapon").into()),
        },
    };
    (icon, label)
}

fn points(now: f64, usual: f64) -> i64 {
    ((now - usual) * 100.0).round() as i64
}

pub fn fill(a: &App, m: &VMatch, d: &VD, who: &str, data: &mut VMatchData) {
    let Some(mine) = m.stats().get(who).filter(|s| shares(&s.hits).is_some()) else { return };
    let list = series(a.valo.by_id.values(), m, who);
    let id = &m.match_info.match_id;
    let others: Vec<&Shots> = list.iter().filter(|s| s.id != *id).collect();
    let usual = if others.len() >= ENOUGH { shares(&pooled(others.iter().map(|s| &s.hits))) } else { None };
    let now = shares(&mine.hits).unwrap_or_default();
    let parts = [tr!("Tête", "Head"), tr!("Corps", "Body"), tr!("Jambes", "Legs")]
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let gap = usual.map(|u| (points(now[i], u[i]), u[i]));
            VAimPart {
                label: ss(label),
                value: ss(pct0(now[i])),
                count: ss(tf!("{} touche{}", "{} hit{}", mine.hits[i], crate::lang::s(mine.hits[i] as usize))),
                sub: ss(gap.map(|(p, u)| tf!("{p:+} pts, d'habitude {}", "{p:+} pts, usually {}", pct0(u))).unwrap_or_default()),
                tone: gap.map(|(p, _)| gap_tone(i, p)).unwrap_or(0),
            }
        })
        .collect();
    let top = list.iter().filter_map(|s| shares(&s.hits)).map(|s| s[0]).fold(0.4, f64::max);
    let busy = a.valo.aim == *id;
    data.aim = VAimData {
        parts: ms(parts),
        busy,
        games: ms(list
            .iter()
            .map(|s| {
                let part = shares(&s.hits).unwrap_or_default()[0];
                VAimGame { route: ss(if s.id == *id { String::new() } else { format!("v-match/{}/{who}", s.id) }), value: ss(pct0(part)), part: (part / top) as f32, here: s.id == *id }
            })
            .collect()),
        mean: usual.map(|u| (u[0] / top) as f32).unwrap_or(0.0),
        text: ss(match usual {
            Some(u) => tf!("Part de tirs à la tête, de la plus ancienne à la plus récente, dans ce mode. Le trait est ta moyenne sur les {} autres parties : {}.", "Headshot share, oldest to newest, in this mode. The line is your average over the {} other games: {}.", others.len(), pct0(u[0])),
            None if busy => tr!("Lecture de tes dernières parties…", "Reading your recent games…").into(),
            None => tr!("Pas encore assez de parties lues dans ce mode pour comparer.", "Not enough games read in this mode to compare yet.").into(),
        }),
    };
    data.x_cols = ms(vec![col(tr!("Période", "Period"), 0.0), col(tr!("Tête", "Head"), 110.0), col(tr!("Corps", "Body"), 110.0), col(tr!("Jambes", "Legs"), 110.0), col(tr!("Touches", "Hits"), 110.0)]);
    data.x_rows = ms(halves(m, who)
        .iter()
        .filter_map(|h| {
            let s = shares(&h.hits)?;
            let mut c = txt(h.name);
            c.sub = ss(h.side);
            let cell = |i: usize| {
                let mut x = txt(pct0(s[i]));
                x.sub = ss(h.hits[i].to_string());
                x
            };
            Some(row(vec![c, cell(0), cell(1), cell(2), txt(h.hits.iter().sum::<i64>().to_string())], ""))
        })
        .collect());
    let agent = m.players.iter().find(|p| p.subject == who).map(|p| p.character_id.clone()).unwrap_or_default();
    let mut kills: HashMap<String, i64> = HashMap::new();
    for (w, n) in v_weapon_kills(m, who) {
        *kills.entry(weapon_key(d, w, &agent)).or_default() += n;
    }
    let all = kills.values().sum::<i64>().max(1);
    let mut kills: Vec<(String, i64)> = kills.into_iter().collect();
    kills.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    data.m_cols = ms(vec![col(tr!("Arme", "Weapon"), 0.0), col(tr!("Éliminations", "Kills"), 120.0), col(tr!("Part", "Share"), 100.0)]);
    data.m_rows = ms(kills
        .iter()
        .map(|(w, n)| {
            let (icon, label) = weapon_face(d, w);
            let mut c = iconed(label, &icon);
            if !icon.is_empty() && !w.starts_with("agent:") {
                c.kind = 7;
            }
            row(vec![c, txt(n.to_string()), toned(pct0(*n as f64 / all as f64), 4)], "")
        })
        .collect());
}

pub fn load(a: &mut App) {
    let Some(m) = a.valo.m.clone() else { return };
    let (id, queue, who) = (m.match_info.match_id.clone(), m.match_info.queue_id.clone(), a.valo.m_puuid.clone());
    if queue.is_empty() || a.valo.aim_done == id || a.valo.aim == id || series(a.valo.by_id.values(), &m, &who).len() >= LAST {
        return;
    }
    a.valo.aim = id.clone();
    let gen = a.gen;
    spawn(async move {
        let ids = v_history(&who, LAST, &queue, 0).await.unwrap_or_default();
        let jobs: Vec<_> = ids.into_iter().map(|x| tokio::spawn(async move { v_match(&x).await.ok() })).collect();
        let mut got = vec![];
        for j in jobs {
            got.extend(j.await.ok().flatten());
        }
        on_ui(move |a| {
            if a.valo.aim == id {
                a.valo.aim.clear();
            }
            a.valo.aim_done = id;
            for m in got {
                a.valo.by_id.entry(m.match_info.match_id.clone()).or_insert(m);
            }
            if a.gen == gen && a.valo.mtab == "visee" {
                crate::page_valo::render_match(a);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game(id: &str, at: i64, queue: &str, hits: [i64; 3]) -> Arc<VMatch> {
        Arc::new(
            serde_json::from_value(json!({
                "matchInfo": {"matchId": id, "gameStartMillis": at, "queueID": queue},
                "players": [{"subject": "a", "teamId": "Red", "stats": {"score": 1, "roundsPlayed": 1, "kills": 0, "deaths": 0, "assists": 0}}],
                "roundResults": [{"roundNum": 0, "winningTeam": "Red", "roundResult": "Eliminated", "playerStats": [{"subject": "a", "kills": [], "damage": [
                    {"receiver": "b", "damage": 100, "headshots": hits[0], "bodyshots": hits[1], "legshots": hits[2]}
                ]}]}]
            }))
            .unwrap(),
        )
    }

    #[test]
    fn hits_become_shares() {
        assert_eq!(shares(&[0, 0, 0]), None);
        assert_eq!(shares(&[1, 2, 1]), Some([0.25, 0.5, 0.25]));
        assert_eq!(pooled([[1, 2, 3], [4, 5, 6]].iter()), [5, 7, 9]);
    }

    #[test]
    fn only_clear_gaps_are_coloured() {
        assert_eq!((gap_tone(0, 1), gap_tone(0, 5), gap_tone(0, -5)), (0, 1, 2));
        assert_eq!((gap_tone(1, 9), gap_tone(2, 5), gap_tone(2, -5)), (0, 2, 1));
    }

    #[test]
    fn series_keeps_the_mode_and_the_open_game() {
        let mut all: Vec<Arc<VMatch>> = (0..30).map(|i| game(&format!("m{i}"), 100 + i, "competitive", [1, 2, 0])).collect();
        all.push(game("dm", 500, "deathmatch", [9, 1, 0]));
        all.push(game("vide", 501, "competitive", [0, 0, 0]));
        let s = series(all.iter(), &all[0], "a");
        assert_eq!(s.len(), LAST);
        assert_eq!((s[0].id.as_str(), s[1].id.as_str(), s[LAST - 1].id.as_str()), ("m0", "m11", "m29"));
        assert!(s.iter().all(|x| x.hits == [1, 2, 0]));
        assert!(known(&all[0], "a") && !known(&all[31], "a") && !known(&all[0], "z"));
    }
}
