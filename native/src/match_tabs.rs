use crate::history::{cs, kda, n, Game, Participant};
use crate::lol::*;
use crate::page_profile::{col, row, toned, txt};
use crate::text::fr;
use crate::{ms, opt, ss, Cell, Col, Opt, TRow};
use serde_json::Value;

pub const TABS: [(&str, &str); 4] = [("resume", "Résumé"), ("analyse", "Analyse"), ("chrono", "Chronologie"), ("apres", "Après-partie")];
const FILTERS: [(&str, &str); 4] = [("all", "Tout"), ("kills", "Kills"), ("objs", "Objectifs"), ("items", "Mes achats")];

#[derive(Default)]
pub struct Out {
    pub cols: Vec<Col>,
    pub rows: Vec<TRow>,
    pub good: Vec<String>,
    pub work: Vec<String>,
    pub note: String,
    pub filters: Vec<Opt>,
}

fn icons(list: Vec<String>) -> Cell {
    let mut c = txt("");
    c.kind = 2;
    c.icons = ms(list.into_iter().filter(|x| !x.is_empty()).map(ss).collect());
    c
}

fn mmss(ms: i64) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}

struct Metric {
    label: &'static str,
    val: fn(&Game, &Participant) -> f64,
    fmt: fn(f64) -> String,
    low_good: bool,
}

fn team_sum(g: &Game, p: &Participant, k: &str) -> f64 {
    g.participants.iter().filter(|x| x.team_id == p.team_id).map(|x| n(&x.stats, k)).sum::<f64>().max(1.0)
}

fn minutes(g: &Game) -> f64 {
    (g.game_duration as f64 / 60.0).max(1.0)
}

fn pct(x: f64) -> String {
    format!("{} %", (x * 100.0).round() as i64)
}

fn dec(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn int(x: f64) -> String {
    fr(x.round() as i64)
}

fn metrics(aram: bool) -> Vec<Metric> {
    let mut v = vec![
        Metric { label: "KDA", val: |_, p| kda(&p.stats), fmt: |x| format!("{x:.2}").replace('.', ","), low_good: false },
        Metric { label: "Participation aux kills", val: |g, p| (n(&p.stats, "kills") + n(&p.stats, "assists")) / team_sum(g, p, "kills"), fmt: pct, low_good: false },
        Metric { label: "Part des dégâts de l'équipe", val: |g, p| n(&p.stats, "totalDamageDealtToChampions") / team_sum(g, p, "totalDamageDealtToChampions"), fmt: pct, low_good: false },
        Metric { label: "Dégâts par minute", val: |g, p| n(&p.stats, "totalDamageDealtToChampions") / minutes(g), fmt: int, low_good: false },
        Metric { label: "Or par minute", val: |g, p| n(&p.stats, "goldEarned") / minutes(g), fmt: int, low_good: false },
        Metric { label: "Dégâts subis", val: |_, p| n(&p.stats, "totalDamageTaken"), fmt: int, low_good: false },
        Metric { label: "Morts", val: |_, p| n(&p.stats, "deaths"), fmt: |x| int(x), low_good: true },
    ];
    if !aram {
        v.insert(4, Metric { label: "CS par minute", val: |g, p| cs(&p.stats) / minutes(g), fmt: dec, low_good: false });
        v.push(Metric { label: "Vision par minute", val: |g, p| n(&p.stats, "visionScore") / minutes(g), fmt: crate::text::d2, low_good: false });
        v.push(Metric { label: "Dégâts aux objectifs", val: |_, p| n(&p.stats, "damageDealtToObjectives"), fmt: int, low_good: false });
    }
    v
}

fn ratio(me: f64, other: f64, low_good: bool) -> f64 {
    let r = if other.abs() < 1e-9 { if me > 0.0 { 2.0 } else { 1.0 } } else { me / other };
    if low_good {
        if me.abs() < 1e-9 {
            2.0
        } else {
            1.0 / r
        }
    } else {
        r
    }
}

fn tone(r: f64) -> i32 {
    if r >= 1.1 {
        1
    } else if r <= 0.9 {
        2
    } else {
        4
    }
}

fn gap(r: f64) -> String {
    let p = ((r - 1.0) * 100.0).round() as i64;
    if p == 0 {
        "égal".into()
    } else {
        format!("{}{p} %", if p > 0 { "+" } else { "" })
    }
}

pub fn analyse(g: &Game, p: &Participant, opp: Option<&Participant>, d: &DD) -> Out {
    let ms_ = metrics(g.map_id == 12);
    let others: Vec<&Participant> = g.participants.iter().filter(|x| x.participant_id != p.participant_id).collect();
    let mut out = Out { cols: vec![col("Statistique", 0.0), col("Toi", 120.0), col(if opp.is_some() { "Adversaire direct" } else { "—" }, 150.0), col("Moyenne de la partie", 170.0), col("Écart", 100.0)], ..Default::default() };
    let mut scored = vec![];
    for m in &ms_ {
        let me = (m.val)(g, p);
        let avg = others.iter().map(|x| (m.val)(g, x)).sum::<f64>() / others.len().max(1) as f64;
        let o = opp.map(|o| (m.val)(g, o));
        let r = ratio(me, avg, m.low_good);
        scored.push((m.label, r));
        out.rows.push(row(vec![txt(m.label), toned((m.fmt)(me), tone(r)), txt(o.map(m.fmt).unwrap_or_default()), txt((m.fmt)(avg)), toned(gap(r), tone(r))], ""));
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.good = scored.iter().take(2).filter(|x| x.1 >= 1.05).map(|x| format!("{} : mieux que les autres joueurs ({})", x.0, gap(x.1))).collect();
    out.work = scored.iter().rev().take(2).filter(|x| x.1 <= 0.95).map(|x| format!("{} : moins bien que les autres joueurs ({})", x.0, gap(x.1))).collect();
    let name = d.champs.get(&p.champion_id).map(|c| c.name.clone()).unwrap_or_default();
    out.note = format!("{name} comparé aux 9 autres joueurs{}.", opp.and_then(|o| d.champs.get(&o.champion_id)).map(|c| format!(" et à {} en face", c.name)).unwrap_or_default());
    out
}

pub fn chrono(g: &Game, p: &Participant, frames: &[Value], d: &DD, filter: &str) -> Out {
    let champ = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.champion_id).unwrap_or(0);
    let team = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.team_id).unwrap_or(0);
    let cname = |pid: i64| d.champs.get(&champ(pid)).map(|c| c.name.clone()).unwrap_or_else(|| "Sbires".into());
    let side = |t: i64| if t == p.team_id { (1, "Ton équipe") } else { (2, "Adversaires") };
    let mut out = Out { cols: vec![col("Temps", 70.0), col("", 100.0), col("Événement", 0.0), col("Camp", 130.0)], ..Default::default() };
    out.filters = FILTERS.iter().map(|(k, l)| opt(format!("mfilter:{k}"), l, *k == filter)).collect();
    for e in frames.iter().flat_map(|f| f["events"].as_array().cloned().unwrap_or_default()) {
        let t = e["timestamp"].as_i64().unwrap_or(0);
        let i = |k: &str| e[k].as_i64().unwrap_or(0);
        let kind = e["type"].as_str().unwrap_or("");
        let line = match kind {
            "CHAMPION_KILL" if filter == "all" || filter == "kills" => {
                let (k, v) = (i("killerId"), i("victimId"));
                let mine = [k, v].contains(&p.participant_id) || e["assistingParticipantIds"].as_array().is_some_and(|l| l.iter().any(|x| x.as_i64() == Some(p.participant_id)));
                let who = if k == p.participant_id { "Tu tues".to_string() } else if v == p.participant_id { format!("{} te tue", cname(k)) } else { format!("{} tue", cname(k)) };
                let text = if v == p.participant_id { who } else { format!("{who} {}", cname(v)) };
                let mut c = txt(text);
                if v == p.participant_id {
                    c.tone = 2;
                } else if mine {
                    c.tone = 1;
                }
                Some((icons(vec![img_champ(d, champ(k)), img_champ(d, champ(v))]), c, side(team(if k == 0 { v } else { k }))))
            }
            "ELITE_MONSTER_KILL" if filter == "all" || filter == "objs" => {
                let label = match (e["monsterType"].as_str().unwrap_or(""), e["monsterSubType"].as_str().unwrap_or("")) {
                    ("DRAGON", s) => format!("Dragon {}", dragon(s)),
                    ("BARON_NASHOR", _) => "Baron Nashor".into(),
                    ("RIFTHERALD", _) => "Héraut de la Faille".into(),
                    ("HORDE", _) => "Larve du Néant".into(),
                    ("ATAKHAN", _) => "Atakhan".into(),
                    (m, _) => m.to_lowercase(),
                };
                Some((icons(vec![img_champ(d, champ(i("killerId")))]), txt(format!("{} prend {label}", cname(i("killerId")))), side(team(i("killerId")))))
            }
            "BUILDING_KILL" if filter == "all" || filter == "objs" => {
                let what = if e["buildingType"].as_str() == Some("INHIBITOR_BUILDING") { "Un inhibiteur" } else { "Une tour" };
                let lane = match e["laneType"].as_str().unwrap_or("") {
                    "TOP_LANE" => " du haut",
                    "MID_LANE" => " du milieu",
                    "BOT_LANE" => " du bas",
                    _ => "",
                };
                let owner = i("teamId");
                Some((icons(vec![img_champ(d, champ(i("killerId")))]), txt(format!("{what}{lane} tombe")), side(if owner == 100 { 200 } else { 100 })))
            }
            "ITEM_PURCHASED" if filter == "items" && i("participantId") == p.participant_id => {
                let id = i("itemId");
                let it = d.items.get(&id);
                if it.is_none_or(|x| x.total < 300) {
                    None
                } else {
                    Some((icons(vec![img_item(d, id)]), txt(format!("Achat : {}", it.map(|x| x.name.clone()).unwrap_or_default())), side(p.team_id)))
                }
            }
            _ => None,
        };
        if let Some((ic, c, (tn, s))) = line {
            out.rows.push(row(vec![toned(mmss(t), 4), ic, c, toned(s, tn)], ""));
        }
    }
    out.note = if frames.is_empty() { "Le client n'a pas renvoyé la chronologie de cette partie.".into() } else { format!("{} événements.", out.rows.len()) };
    out
}

fn dragon(s: &str) -> &'static str {
    match s {
        "FIRE_DRAGON" => "infernal",
        "WATER_DRAGON" => "océanique",
        "EARTH_DRAGON" => "des montagnes",
        "AIR_DRAGON" => "des nuages",
        "HEXTECH_DRAGON" => "hextech",
        "CHEMTECH_DRAGON" => "chimtech",
        "ELDER_DRAGON" => "ancestral",
        _ => "",
    }
}

pub fn apres(g: &Game, p: &Participant, recent: Option<&[Game]>, puuid: &str) -> Out {
    let aram = g.map_id == 12;
    let mut out = Out { cols: vec![col("Statistique", 0.0), col("Cette partie", 140.0), col("Ta moyenne", 140.0), col("Écart", 100.0)], ..Default::default() };
    let Some(recent) = recent else {
        out.note = "Chargement de tes parties récentes…".into();
        return out;
    };
    let mine: Vec<(&Game, &Participant)> = recent.iter().filter(|x| x.game_id != g.game_id && (x.map_id == 12) == aram).filter_map(|x| x.find(puuid).or_else(|| (x.participants.len() == 1).then(|| x.me())).map(|p| (x, p))).collect();
    let solo = |m: &Metric| !matches!(m.label, "Participation aux kills" | "Part des dégâts de l'équipe");
    let mut scored = vec![];
    for m in metrics(aram).iter().filter(|m| mine.iter().all(|(x, _)| x.participants.len() > 1) || solo(m)) {
        let me = (m.val)(g, p);
        let avg = mine.iter().map(|(x, q)| (m.val)(x, q)).sum::<f64>() / mine.len().max(1) as f64;
        let r = ratio(me, avg, m.low_good);
        scored.push((m.label, r, (m.fmt)(avg)));
        out.rows.push(row(vec![txt(m.label), toned((m.fmt)(me), tone(r)), txt((m.fmt)(avg)), toned(gap(r), tone(r))], ""));
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.good = scored.iter().take(2).filter(|x| x.1 >= 1.05).map(|x| format!("{} : mieux que d'habitude ({})", x.0, gap(x.1))).collect();
    out.work = scored.iter().rev().take(2).filter(|x| x.1 <= 0.95).map(|x| format!("Prochaine partie, vise au moins {} en {}", x.2, x.0.to_lowercase())).collect();
    out.note = format!("Comparée à {} {}.", if mine.len() == 1 { "ta dernière partie".to_string() } else { format!("tes {} dernières parties", mine.len()) }, if aram { "d'ARAM" } else { "sur la Faille" });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn timeline_lines() {
        let g: Game = serde_json::from_value(json!({"gameId": 1, "mapId": 11, "gameDuration": 1800, "participants": [
            {"participantId": 1, "teamId": 100, "championId": 1, "stats": {"kills": 5, "deaths": 1, "assists": 2, "win": true}},
            {"participantId": 6, "teamId": 200, "championId": 2, "stats": {"kills": 1, "deaths": 5, "assists": 0, "win": false}}
        ], "participantIdentities": [], "teams": []}))
        .unwrap();
        let frames = vec![json!({"events": [
            {"type": "CHAMPION_KILL", "timestamp": 300000, "killerId": 1, "victimId": 6, "assistingParticipantIds": []},
            {"type": "ELITE_MONSTER_KILL", "timestamp": 600000, "killerId": 6, "monsterType": "DRAGON", "monsterSubType": "FIRE_DRAGON"},
            {"type": "BUILDING_KILL", "timestamp": 900000, "killerId": 1, "teamId": 200, "buildingType": "TOWER_BUILDING", "laneType": "MID_LANE"}
        ]})];
        let d = DD::default();
        let p = &g.participants[0];
        assert_eq!(chrono(&g, p, &frames, &d, "all").rows.len(), 3);
        assert_eq!(chrono(&g, p, &frames, &d, "objs").rows.len(), 2);
        let a = analyse(&g, p, Some(&g.participants[1]), &d);
        assert!(a.good.iter().any(|x| x.starts_with("KDA")));
    }
}
