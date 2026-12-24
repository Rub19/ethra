use crate::history::{Game, Participant};
use crate::lol::{img_champ, DD};
use crate::match_tabs::{events, icons, mmss, no_timeline, objective, zone, Out};
use crate::page_profile::{col, row, toned, txt};
use crate::valo_api::{half_of, VKill, VMatch};
use serde_json::Value;
use std::collections::HashSet;

pub struct Moment {
    pub round: usize,
    pub label: String,
    pub won: bool,
    pub weight: i64,
    pub victims: Vec<String>,
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Half {
    pub name: &'static str,
    pub side: &'static str,
    pub rounds: i64,
    pub won: i64,
    pub kda: [i64; 3],
    pub score: f64,
    pub dmg: i64,
    pub hits: [i64; 3],
}

fn ordered(r: &crate::valo_api::VRound) -> Vec<&VKill> {
    let mut l: Vec<&VKill> = r.player_stats.iter().flat_map(|p| p.kills.iter().flatten()).collect();
    l.sort_by_key(|k| k.round_time);
    l
}

fn alone_against(kills: &[&VKill], who: &str, ours: &HashSet<&str>, theirs: &HashSet<&str>) -> usize {
    let (mut a, mut b) = (ours.clone(), theirs.clone());
    let mut found = 0;
    for k in kills {
        let v = k.victim.as_str();
        if !a.remove(v) && !b.remove(v) {
            return 0;
        }
        if found == 0 && a.len() == 1 && a.contains(who) {
            found = b.len();
        }
    }
    found
}

pub fn highlights(m: &VMatch, who: &str) -> Vec<Moment> {
    let Some(me) = m.players.iter().find(|p| p.subject == who) else { return vec![] };
    let ours: HashSet<&str> = m.players.iter().filter(|p| p.team_id == me.team_id).map(|p| p.subject.as_str()).collect();
    let theirs: HashSet<&str> = m.players.iter().filter(|p| p.team_id != me.team_id).map(|p| p.subject.as_str()).collect();
    if ours.len() < 2 || half_of(&m.match_info.queue_id).is_none() {
        return vec![];
    }
    let mut out = vec![];
    for r in m.round_results.iter().flatten() {
        let kills = ordered(r);
        let mine: Vec<&&VKill> = kills.iter().filter(|k| k.killer == who && theirs.contains(k.victim.as_str())).collect();
        let won = r.winning_team == me.team_id;
        let mut labels = vec![];
        let mut weight = mine.len() as i64 * 10;
        match mine.len() {
            0..=2 => {}
            n if n >= theirs.len() => labels.push("Ace".to_string()),
            n => labels.push(tf!("{n} éliminations", "{n} kills")),
        }
        let alone = if won { alone_against(&kills, who, &ours, &theirs) } else { 0 };
        if alone > 0 {
            labels.push(tf!("Seul contre {alone}, gagné", "1v{alone} clutch won"));
            weight += 15 + alone as i64 * 10;
        }
        if mine.iter().any(|k| k.finishing_damage.as_ref().is_some_and(|f| f.damage_type == "Melee")) {
            labels.push(tr!("Au couteau", "Knife kill").into());
            weight += 5;
        }
        if !labels.is_empty() {
            out.push(Moment { round: r.round_num as usize, label: labels.join(", "), won, weight, victims: mine.iter().map(|k| k.victim.clone()).collect() });
        }
    }
    out.sort_by_key(|x| (std::cmp::Reverse(x.weight), x.round));
    out
}

pub fn halves(m: &VMatch, who: &str) -> Vec<Half> {
    let Some(me) = m.players.iter().find(|p| p.subject == who) else { return vec![] };
    let Some(half) = half_of(&m.match_info.queue_id) else { return vec![] };
    let red = me.team_id == "Red";
    let side = |attack: bool| if attack { tr!("Attaque", "Attack") } else { tr!("Défense", "Defense") };
    let mut out = vec![Half { name: tr!("1re mi-temps", "1st half"), side: side(red), ..Default::default() }, Half { name: tr!("2e mi-temps", "2nd half"), side: side(!red), ..Default::default() }, Half { name: tr!("Prolongations", "Overtime"), ..Default::default() }];
    for r in m.round_results.iter().flatten().filter(|r| r.played()) {
        let h = &mut out[(r.round_num as usize / half).min(2)];
        h.rounds += 1;
        h.won += i64::from(r.winning_team == me.team_id);
        for k in ordered(r) {
            h.kda[0] += i64::from(k.killer == who && k.victim != who);
            h.kda[1] += i64::from(k.victim == who);
            h.kda[2] += i64::from(k.assistants.iter().flatten().any(|a| a == who));
        }
        if let Some(p) = r.player_stats.iter().find(|p| p.subject == who) {
            h.score += p.score;
            for d in p.damage.iter().flatten() {
                h.dmg += d.damage;
                for (t, n) in h.hits.iter_mut().zip([d.headshots, d.bodyshots, d.legshots]) {
                    *t += n;
                }
            }
        }
    }
    out.retain(|h| h.rounds > 0);
    out
}

struct Fight<'a> {
    start: i64,
    end: i64,
    at: (f64, f64),
    kills: Vec<&'a Value>,
}

fn spot(e: &Value) -> (f64, f64) {
    (e["position"]["x"].as_f64().unwrap_or(0.0), e["position"]["y"].as_f64().unwrap_or(0.0))
}

fn grouped<'a>(all: &[&'a Value]) -> Vec<Fight<'a>> {
    let mut out: Vec<Fight> = vec![];
    for e in all.iter().filter(|e| e["type"] == "CHAMPION_KILL") {
        let (t, p) = (e["timestamp"].as_i64().unwrap_or(0), spot(e));
        match out.iter_mut().rev().find(|f| t - f.end <= 15_000 && (f.at.0 - p.0).hypot(f.at.1 - p.1) < 4000.0) {
            Some(f) => {
                f.end = t;
                f.at = p;
                f.kills.push(e);
            }
            None => out.push(Fight { start: t, end: t, at: p, kills: vec![e] }),
        }
    }
    out.retain(|f| f.kills.len() >= 3);
    out
}

pub fn fights(g: &Game, p: &Participant, frames: &[Value], d: &DD) -> Out {
    let mut out = Out { cols: vec![col(tr!("Temps", "Time"), 70.0), col(tr!("Lieu", "Place"), 150.0), col("Kills", 90.0), col(tr!("Ton rôle", "Your part"), 0.0), col(tr!("Dans la minute", "Within a minute"), 260.0), col(tr!("Résultat", "Result"), 110.0)], ..Default::default() };
    if frames.is_empty() {
        out.note = no_timeline();
        return out;
    }
    let who = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid);
    let ours = |pid: i64| who(pid).is_some_and(|x| x.team_id == p.team_id);
    let all = events(frames);
    let (mut there, mut there_won, mut away, mut away_won, mut alone_first) = (0, 0, 0, 0, 0);
    for f in grouped(&all) {
        let lost = f.kills.iter().filter(|e| ours(e["victimId"].as_i64().unwrap_or(0))).count();
        let taken = f.kills.len() - lost;
        let is = |e: &Value, k: &str| e[k].as_i64() == Some(p.participant_id);
        let k = f.kills.iter().filter(|e| is(e, "killerId")).count();
        let v = f.kills.iter().filter(|e| is(e, "victimId")).count();
        let a = f.kills.iter().filter(|e| e["assistingParticipantIds"].as_array().is_some_and(|l| l.iter().any(|x| x.as_i64() == Some(p.participant_id)))).count();
        let present = k + v + a > 0;
        let won = taken > lost;
        if present {
            there += 1;
            there_won += i32::from(won);
        } else {
            away += 1;
            away_won += i32::from(won);
        }
        let first = is(f.kills[0], "victimId");
        alone_first += i32::from(first);
        let role = if !present {
            toned("Absent", 4)
        } else {
            let mut parts = vec![];
            for (n, one, many) in [(k, "kill", "kills"), (a, tr!("assistance", "assist"), tr!("assistances", "assists")), (v, tr!("mort", "death"), tr!("morts", "deaths"))] {
                if n > 0 {
                    parts.push(format!("{n} {}", if n > 1 { many } else { one }));
                }
            }
            if first {
                parts.push(tr!("tombé en premier", "died first").into());
            }
            txt(parts.join(", "))
        };
        let after = all.iter().filter(|e| (0..=60_000).contains(&(e["timestamp"].as_i64().unwrap_or(0) - f.end))).find_map(|e| objective(e).map(|(name, owner)| (name, owner.map(|t| t != p.team_id).unwrap_or_else(|| ours(e["killerId"].as_i64().unwrap_or(0))))));
        let after = after.map(|(n, us)| toned(tf!("{n} pour {}", "{n} for {}", if us { tr!("toi", "you") } else { tr!("eux", "them") }), if us { 1 } else { 2 })).unwrap_or_else(|| toned(tr!("Rien", "Nothing"), 4));
        let result = match taken.cmp(&lost) {
            std::cmp::Ordering::Greater => toned(tr!("Gagné", "Won"), 1),
            std::cmp::Ordering::Less => toned(tr!("Perdu", "Lost"), 2),
            _ => toned(tr!("Égalité", "Tie"), 4),
        };
        let mut place = txt(if g.map_id == 11 { zone(f.at.0, f.at.1, p.team_id == 100) } else { "" });
        if place.text.is_empty() {
            let mut seen: Vec<i64> = f.kills.iter().filter_map(|e| who(e["victimId"].as_i64().unwrap_or(0))).map(|x| x.champion_id).collect();
            seen.dedup();
            place = icons(seen.into_iter().take(5).map(|c| img_champ(d, c)).collect());
        }
        out.rows.push(row(vec![toned(mmss(f.start), 4), place, txt(tf!("{taken} à {lost}", "{taken} to {lost}")), role, after, result], ""));
    }
    let total = there + away;
    if total == 0 {
        out.note = tr!("Aucun combat d'au moins 3 kills dans cette partie.", "No fight with at least 3 kills in this game.").into();
        return out;
    }
    out.note = tf!("{total} combat{} d'au moins 3 kills. {} gagné{}.", "{total} fight{} with at least 3 kills. {} won{:.0}.", crate::lang::s(total as usize), there_won + away_won, if there_won + away_won > 1 { "s" } else { "" });
    if there >= 2 && there_won * 2 > there {
        out.good.push(tf!("{there_won} combats gagnés sur {there} quand tu es là.", "{there_won} fights won out of {there} when you are there."));
    } else if there >= 2 && there_won * 2 < there {
        out.work.push(tf!("{there_won} combat{} gagné{} sur {there} quand tu es là : regarde qui manque avant d'engager.", "{there_won} fight{} won{:.0} out of {there} when you are there: check who is missing before engaging.", crate::lang::s(there_won as usize), crate::lang::s(there_won as usize)));
    }
    if away >= 2 && away_won * 2 < away {
        out.work.push(tf!("{away} combats sans toi, dont {} pas gagnés : rejoins plus vite ton équipe.", "{away} fights without you, {} of them not won: join your team faster.", away - away_won));
    }
    if alone_first >= 2 {
        out.work.push(tf!("Tombé en premier dans {alone_first} combats : laisse quelqu'un d'autre entrer avant toi.", "Died first in {alone_first} fights: let someone else go in before you."));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn duel(killer: &str, victim: &str, t: i64) -> Value {
        json!({"killer": killer, "victim": victim, "roundTime": t, "finishingDamage": {"damageType": "Weapon", "damageItem": "x"}})
    }

    fn valo(rounds: Value) -> VMatch {
        let team = |s: &str, t: &str| json!({"subject": s, "teamId": t});
        serde_json::from_value(json!({"matchInfo": {"queueID": "competitive"}, "players": [team("a", "Blue"), team("b", "Blue"), team("x", "Red"), team("y", "Red"), team("z", "Red")], "roundResults": rounds})).unwrap()
    }

    #[test]
    fn clutch_ace_and_halves() {
        let kills = |l: Vec<Value>| json!([{"subject": "a", "score": 300, "kills": l, "damage": [{"damage": 150, "headshots": 1, "bodyshots": 1}]}]);
        let m = valo(json!([
            {"roundNum": 0, "winningTeam": "Blue", "playerStats": kills(vec![duel("x", "b", 1), duel("a", "x", 2), duel("a", "y", 3), duel("a", "z", 4)])},
            {"roundNum": 1, "winningTeam": "Blue", "playerStats": kills(vec![duel("a", "x", 1), duel("x", "b", 2), duel("a", "x", 3)])},
            {"roundNum": 12, "winningTeam": "Red", "playerStats": kills(vec![duel("x", "b", 1), duel("y", "a", 2)])}
        ]));
        let h = highlights(&m, "a");
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].round, h[0].label.as_str(), h[0].victims.len()), (0, "Ace, Seul contre 3, gagné", 3));
        let p = halves(&m, "a");
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].side, p[0].rounds, p[0].won, p[0].kda), ("Défense", 2, 2, [5, 0, 0]));
        assert_eq!((p[1].side, p[1].kda[1], p[1].dmg), ("Attaque", 1, 150));
    }

    #[test]
    fn halves_follow_the_mode_and_skip_given_rounds() {
        let round = |n: i64, how: &str| json!({"roundNum": n, "winningTeam": "Blue", "roundResult": how, "playerStats": [{"subject": "a", "score": 200}]});
        let mut m = valo(json!([round(0, "Eliminated"), round(3, "Eliminated"), round(4, "Surrendered"), round(5, "Surrendered")]));
        let h = halves(&m, "a");
        assert_eq!((h.len(), h[0].rounds, h[0].won, h[0].score), (1, 2, 2, 400.0));
        m.match_info.queue_id = "spikerush".into();
        let h = halves(&m, "a");
        assert_eq!((h.len(), h[0].side, h[1].side, h[1].rounds), (2, "Défense", "Attaque", 1));
        m.match_info.queue_id = "hurm".into();
        assert!(halves(&m, "a").is_empty() && highlights(&m, "a").is_empty());
    }

    #[test]
    fn fights_are_grouped() {
        let part = |i: i64, t: i64| json!({"participantId": i, "teamId": t, "championId": i, "stats": {}});
        let g: Game = serde_json::from_value(json!({"gameId": 1, "mapId": 11, "gameDuration": 1800, "participants": [part(1, 100), part(2, 100), part(6, 200), part(7, 200)], "participantIdentities": [], "teams": []})).unwrap();
        let kill = |t: i64, k: i64, v: i64, x: i64| json!({"type": "CHAMPION_KILL", "timestamp": t, "killerId": k, "victimId": v, "assistingParticipantIds": [], "position": {"x": x, "y": 5000}});
        let frames = vec![json!({"events": [
            kill(600_000, 6, 1, 9000), kill(605_000, 2, 6, 9100), kill(606_000, 7, 2, 1000), kill(612_000, 2, 7, 9200),
            {"type": "ELITE_MONSTER_KILL", "timestamp": 650_000, "killerId": 2, "monsterType": "DRAGON", "monsterSubType": "FIRE_DRAGON"},
            kill(900_000, 6, 1, 9000), kill(940_000, 6, 2, 9000)
        ]})];
        let o = fights(&g, &g.participants[0], &frames, &DD::default());
        assert_eq!(o.rows.len(), 1);
        let cells: Vec<String> = slint::Model::iter(&o.rows[0].cells).map(|c| c.text.to_string()).collect();
        assert_eq!(cells[2], "2 à 1");
        assert_eq!(cells[3], "1 mort, tombé en premier");
        assert_eq!(cells[4], "Dragon infernal pour toi");
        assert_eq!(cells[5], "Gagné");
    }
}
