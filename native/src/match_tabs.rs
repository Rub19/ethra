use crate::history::{cs, is_remake, kda, n, Game, Participant};
use crate::lol::*;
use crate::page_profile::{col, row, toned, txt};
use crate::text::fr;
use crate::{ms, opt, ss, Cell, Col, Opt, TRow};
use serde_json::Value;

pub const TABS: [(&str, &str); 9] = [("resume", "Résumé"), ("analyse", "Analyse"), ("lane", "Phase de lane"), ("morts", "Morts"), ("combats", "Combats"), ("macro", "Macro"), ("support", "Objet de support"), ("chrono", "Chronologie"), ("apres", "Après-partie")];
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

pub fn icons(list: Vec<String>) -> Cell {
    let mut c = txt("");
    c.kind = 2;
    c.icons = ms(list.into_iter().filter(|x| !x.is_empty()).map(ss).collect());
    c
}

pub fn mmss(ms: i64) -> String {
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
                let label = monster(&e);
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

pub fn objective(e: &Value) -> Option<(String, Option<i64>)> {
    match e["type"].as_str()? {
        "ELITE_MONSTER_KILL" => Some((monster(e), None)),
        "BUILDING_KILL" => Some((if e["buildingType"] == "INHIBITOR_BUILDING" { "Inhibiteur" } else { "Tour" }.into(), e["teamId"].as_i64())),
        _ => None,
    }
}

fn monster(e: &Value) -> String {
    match (e["monsterType"].as_str().unwrap_or(""), e["monsterSubType"].as_str().unwrap_or("")) {
        ("DRAGON", s) => format!("Dragon {}", dragon(s)).trim().into(),
        ("BARON_NASHOR", _) => "Baron Nashor".into(),
        ("RIFTHERALD", _) => "Héraut de la Faille".into(),
        ("HORDE", _) => "Larve du Néant".into(),
        ("ATAKHAN", _) => "Atakhan".into(),
        (m, _) => m.to_lowercase(),
    }
}

pub fn events(frames: &[Value]) -> Vec<&Value> {
    frames.iter().flat_map(|f| f["events"].as_array().into_iter().flatten()).collect()
}

pub fn no_timeline() -> String {
    "Pas de chronologie pour cette partie. Ouvre League puis reviens ici, Kairo la garde ensuite.".into()
}

fn verdict(good: Option<bool>) -> Cell {
    match good {
        Some(true) => toned("Bon", 1),
        Some(false) => toned("À revoir", 2),
        None => toned("Correct", 4),
    }
}

pub fn zone(x: f64, y: f64, blue: bool) -> &'static str {
    let (x, y) = if blue { (x, y) } else { (14870.0 - x, 14980.0 - y) };
    if x + y < 7000.0 {
        "Ta base"
    } else if x + y > 22800.0 {
        "Base adverse"
    } else if (x - y).abs() < 1700.0 {
        "Voie du milieu"
    } else if x < 2600.0 || y > 12300.0 || y < 2600.0 || x > 12300.0 {
        "Voie latérale"
    } else if (x + y - 14900.0).abs() < 1900.0 {
        "Rivière"
    } else if x + y < 14900.0 {
        "Ta jungle"
    } else {
        "Jungle adverse"
    }
}

pub fn deaths(g: &Game, p: &Participant, frames: &[Value], d: &DD) -> Out {
    let mut out = Out { cols: vec![col("Temps", 70.0), col("Tueurs", 160.0), col("Zone", 150.0), col("Situation", 0.0), col("Verdict", 120.0)], ..Default::default() };
    if frames.is_empty() {
        out.note = no_timeline();
        return out;
    }
    let team = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.team_id).unwrap_or(0);
    let champ = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.champion_id).unwrap_or(0);
    let all = events(frames);
    let (mut avoid, mut alone_n, mut total) = (0, 0, 0);
    let replay = g.who(p.participant_id).is_some_and(|w| crate::replay::ready(g.game_id, &w.puuid));
    for e in all.iter().filter(|e| e["type"] == "CHAMPION_KILL" && e["victimId"].as_i64() == Some(p.participant_id)) {
        let t = e["timestamp"].as_i64().unwrap_or(0);
        let (x, y) = (e["position"]["x"].as_f64().unwrap_or(0.0), e["position"]["y"].as_f64().unwrap_or(0.0));
        let mut foes: Vec<i64> = e["killerId"].as_i64().into_iter().chain(e["assistingParticipantIds"].as_array().into_iter().flatten().filter_map(|x| x.as_i64())).filter(|x| *x > 0).collect();
        foes.dedup();
        let near = frames.iter().min_by_key(|f| (f["timestamp"].as_i64().unwrap_or(0) - t).abs()).map(|f| {
            g.participants.iter().filter(|q| q.team_id == p.team_id && q.participant_id != p.participant_id).filter(|q| {
                let at = &f["participantFrames"][q.participant_id.to_string()]["position"];
                at["x"].as_f64().zip(at["y"].as_f64()).is_some_and(|(a, b)| ((a - x).powi(2) + (b - y).powi(2)).sqrt() < 2800.0)
            }).count()
        }).unwrap_or(0);
        let traded = all.iter().any(|o| {
            let dt = o["timestamp"].as_i64().unwrap_or(0) - t;
            let ours = team(o["killerId"].as_i64().unwrap_or(0)) == p.team_id;
            ours && match o["type"].as_str().unwrap_or("") {
                "CHAMPION_KILL" => (-8000..=8000).contains(&dt),
                "ELITE_MONSTER_KILL" | "BUILDING_KILL" => (0..=20000).contains(&dt),
                _ => false,
            }
        });
        let place = if g.map_id == 11 { zone(x, y, p.team_id == 100) } else { "" };
        let deep = matches!(place, "Jungle adverse" | "Base adverse");
        let bad = !traded && (foes.len() >= near + 2 || (near == 0 && deep));
        total += 1;
        avoid += i32::from(bad);
        alone_n += i32::from(near == 0);
        let s = format!("{} contre {}{}", if near == 0 { "Seul".to_string() } else { format!("À {}", near + 1) }, foes.len().max(1), if traded { ", ton équipe a pris quelque chose en échange" } else { "" });
        out.rows.push(row(vec![toned(mmss(t), 4), icons(foes.iter().map(|f| img_champ(d, champ(*f))).collect()), txt(place), txt(s), if bad { toned("Évitable", 2) } else if traded { toned("Justifiée", 1) } else { toned("Discutable", 4) }], if replay { format!("#replay:{}:{t}", g.game_id) } else { String::new() }));
    }
    out.note = if total == 0 { "Aucune mort dans cette partie.".into() } else { format!("{total} mort{}, dont {avoid} évitable{}. Alliés comptés d'après leur position la plus proche dans le temps, à une minute près.", if total > 1 { "s" } else { "" }, if avoid > 1 { "s" } else { "" }) };
    if total > 0 && replay {
        out.note.insert_str(0, "Clique sur une mort pour revoir le moment. ");
        if crate::replay::wants_api() {
            out.filters = vec![opt("replay-api-on", "Activer le saut direct", false)];
            out.note.push_str(" Saut direct : Kairo change une ligne de game.cfg, le fichier de réglages du jeu, pour que le replay aille seul au bon moment. Une copie du fichier est gardée à côté.");
        }
    }
    if total > 0 && avoid * 2 >= total {
        out.work.push("Avant d'avancer, compte les adversaires visibles : tu es souvent mort en infériorité.".into());
    }
    if alone_n >= 3 {
        out.work.push(format!("{alone_n} morts sans allié proche : attends ton équipe ou pose une balise avant."));
    }
    if total > 0 && avoid == 0 {
        out.good.push("Aucune mort évitable.".into());
    }
    out
}

pub fn lane(g: &Game, p: &Participant, opp: Option<&Participant>, frames: &[Value]) -> Out {
    let mut out = Out { cols: vec![col("Repère", 0.0), col("Toi", 120.0), col("Adversaire direct", 150.0), col("Écart", 120.0)], ..Default::default() };
    let Some(o) = opp.filter(|_| frames.len() > 5 && g.map_id == 11) else {
        out.note = if frames.len() > 5 { "Pas d'adversaire direct trouvé dans cette partie.".into() } else { no_timeline() };
        return out;
    };
    let mut line = |label: String, a: i64, b: i64| {
        let diff = a - b;
        out.rows.push(row(vec![txt(label), txt(fr(a)), txt(fr(b)), toned(format!("{}{}", if diff > 0 { "+" } else { "" }, fr(diff)), if diff > 0 { 1 } else if diff < 0 { 2 } else { 4 })], ""));
        diff
    };
    let val = |at: usize, x: &Participant, k: &str| crate::page_profile::frame_val(&frames[at], x.participant_id, k);
    let mut last = (0, 0, 0);
    for at in [5, 10, 15].into_iter().filter(|m| *m < frames.len()) {
        let c = line(format!("CS à {at} min"), val(at, p, "cs"), val(at, o, "cs"));
        let m = line(format!("Or à {at} min"), val(at, p, "gold"), val(at, o, "gold"));
        line(format!("Expérience à {at} min"), val(at, p, "xp"), val(at, o, "xp"));
        last = (at, c, m);
    }
    let all = events(frames);
    let count = |x: &Participant, kind: &str| all.iter().filter(|e| e["type"] == kind && e["killerId"].as_i64() == Some(x.participant_id)).count() as i64;
    let duel = |a: &Participant, b: &Participant| all.iter().filter(|e| e["type"] == "CHAMPION_KILL" && e["timestamp"].as_i64().unwrap_or(0) < 900_000 && e["killerId"].as_i64() == Some(a.participant_id) && e["victimId"].as_i64() == Some(b.participant_id)).count() as i64;
    line("Kills sur l'autre avant 15 min".into(), duel(p, o), duel(o, p));
    line("Plaques de tour".into(), count(p, "TURRET_PLATE_DESTROYED"), count(o, "TURRET_PLATE_DESTROYED"));
    let six = |x: &Participant| all.iter().find(|e| e["type"] == "LEVEL_UP" && e["level"].as_i64() == Some(6) && e["participantId"].as_i64() == Some(x.participant_id)).and_then(|e| e["timestamp"].as_i64());
    if let (Some(a), Some(b)) = (six(p), six(o)) {
        out.rows.push(row(vec![txt("Niveau 6"), txt(mmss(a)), txt(mmss(b)), toned(if a <= b { "Avant" } else { "Après" }, if a <= b { 1 } else { 2 })], ""));
    }
    let (at, c, m) = last;
    let text = format!("À {at} min : {} or et {} CS d'écart.", if m >= 0 { format!("+{}", fr(m)) } else { fr(m) }, if c >= 0 { format!("+{c}") } else { c.to_string() });
    if m >= 300 { out.good.push(format!("Tu as gagné ta phase de lane. {text}")) } else if m <= -300 { out.work.push(format!("Tu as perdu ta phase de lane. {text}")) } else { out.good.push(format!("Phase de lane équilibrée. {text}")) }
    out.note = "Comparé minute par minute à ton adversaire direct.".into();
    out
}

pub fn macro_(g: &Game, p: &Participant, opp: Option<&Participant>, frames: &[Value], d: &DD) -> Out {
    let mut out = Out { cols: vec![col("Moment", 170.0), col("Indicateur", 0.0), col("Valeur", 190.0), col("Verdict", 110.0)], ..Default::default() };
    if frames.len() < 5 {
        out.note = no_timeline();
        return out;
    }
    let val = |at: usize, x: &Participant, k: &str| crate::page_profile::frame_val(&frames[at], x.participant_id, k) as f64;
    let end = frames.len() - 1;
    if g.map_id == 11 {
        for (a, b, label) in [(0, 14, "0 à 14 min"), (14, 25, "14 à 25 min"), (25, usize::MAX, "Après 25 min")] {
            let b = b.min(end);
            if b < a + 3 {
                continue;
            }
            let rate = |x: &Participant| (val(b, x, "cs") - val(a, x, "cs")) / (b - a) as f64;
            let (me, foe) = (rate(p), opp.map(rate));
            out.rows.push(row(vec![txt(label), txt("CS par minute"), txt(format!("{}{}", dec(me), foe.map(|f| format!(" contre {}", dec(f))).unwrap_or_default())), verdict(foe.and_then(|f| if me >= f + 0.4 { Some(true) } else if me <= f - 0.4 { Some(false) } else { None }))], ""));
        }
    }
    let all = events(frames);
    let mut trips: Vec<(i64, i64)> = vec![];
    let mut previous = i64::MIN / 2;
    for e in all.iter().filter(|e| e["type"] == "ITEM_PURCHASED" && e["participantId"].as_i64() == Some(p.participant_id)) {
        let t = e["timestamp"].as_i64().unwrap_or(0);
        let it = d.items.get(&e["itemId"].as_i64().unwrap_or(0));
        let cost = it.map(|x| x.total - x.from.iter().map(|f| d.items.get(f).map(|y| y.total).unwrap_or(0)).sum::<i64>()).unwrap_or(0).max(0);
        if t - previous > 45_000 {
            trips.push((t, 0));
        }
        previous = t;
        if let Some(l) = trips.last_mut() {
            l.1 += cost;
        }
    }
    let shops: Vec<&(i64, i64)> = trips.iter().filter(|x| x.0 > 90_000).collect();
    let weak = shops.iter().filter(|x| x.1 < 900).count();
    for (t, spent) in shops.iter().map(|x| **x) {
        out.rows.push(row(vec![txt(mmss(t)), txt("Retour à la base, or dépensé"), txt(fr(spent)), verdict(if spent >= 1300 { Some(true) } else if spent < 900 { Some(false) } else { None })], ""));
    }
    let team = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.team_id).unwrap_or(0);
    let (mut there, mut taken) = (0, 0);
    for e in all.iter().filter(|e| e["type"] == "ELITE_MONSTER_KILL" && team(e["killerId"].as_i64().unwrap_or(0)) == p.team_id) {
        let t = e["timestamp"].as_i64().unwrap_or(0);
        let helped = e["killerId"].as_i64() == Some(p.participant_id) || e["assistingParticipantIds"].as_array().is_some_and(|l| l.iter().any(|x| x.as_i64() == Some(p.participant_id)));
        let name = monster(e);
        taken += 1;
        there += i32::from(helped);
        out.rows.push(row(vec![txt(mmss(t)), txt(name), txt(if helped { "Tu y as participé" } else { "Pris sans toi" }), if helped { toned("Présent", 1) } else { toned("Absent", 4) }], ""));
    }
    if !shops.is_empty() && weak * 2 > shops.len() {
        out.work.push(format!("{weak} retours sur {} avec moins de 900 or : rentre quand tu peux finir un composant.", shops.len()));
    }
    if taken > 0 && there * 3 >= taken * 2 {
        out.good.push(format!("Présent sur {there} objectifs sur {taken}."));
    } else if taken >= 3 {
        out.work.push(format!("Présent sur {there} objectifs sur {taken} pris par ton équipe."));
    }
    out.note = "Farm par phase, retours à la base et objectifs de ton équipe.".into();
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
    let mine: Vec<(&Game, &Participant)> = recent.iter().filter(|x| x.game_id != g.game_id && !is_remake(x) && (x.map_id == 12) == aram).filter_map(|x| x.find(puuid).or_else(|| (x.participants.len() == 1).then(|| x.me())).map(|p| (x, p))).collect();
    if mine.is_empty() {
        out.note = "Pas d'autre partie de ce mode dans tes parties récentes.".into();
        return out;
    }
    let solo = |m: &Metric| !matches!(m.label, "Participation aux kills" | "Part des dégâts de l'équipe");
    let mut scored = vec![];
    for m in metrics(aram).iter().filter(|m| mine.iter().all(|(x, _)| x.participants.len() > 1) || solo(m)) {
        let me = (m.val)(g, p);
        let avg = mine.iter().map(|(x, q)| (m.val)(x, q)).sum::<f64>() / mine.len() as f64;
        let r = ratio(me, avg, m.low_good);
        scored.push((m.label, r, (m.fmt)(avg), m.low_good));
        out.rows.push(row(vec![txt(m.label), toned((m.fmt)(me), tone(r)), txt((m.fmt)(avg)), toned(gap(r), tone(r))], ""));
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.good = scored.iter().take(2).filter(|x| x.1 >= 1.05).map(|x| format!("{} : mieux que d'habitude ({})", x.0, gap(x.1))).collect();
    out.work = scored.iter().rev().take(2).filter(|x| x.1 <= 0.95).map(|x| if x.3 { format!("Prochaine partie, vise {} {} au plus", x.2, if x.2 == "1" { "mort" } else { "morts" }) } else { format!("Prochaine partie, vise au moins {} en {}", x.2, x.0.to_lowercase()) }).collect();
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
        let foe = &g.participants[1];
        let lost = vec![
            json!({"timestamp": 0, "participantFrames": {}}),
            json!({"timestamp": 60000, "participantFrames": {}, "events": [
                {"type": "CHAMPION_KILL", "timestamp": 61000, "killerId": 1, "victimId": 6, "assistingParticipantIds": [], "position": {"x": 3000, "y": 6000}}
            ]}),
        ];
        assert_eq!(zone(3000.0, 6000.0, true), "Ta jungle");
        assert_eq!(zone(3000.0, 6000.0, false), "Jungle adverse");
        let x = deaths(&g, foe, &lost, &d);
        assert_eq!((x.rows.len(), x.work.len(), x.good.len()), (1, 1, 0));
        assert_eq!(deaths(&g, p, &lost, &d).rows.len(), 0);
        let long: Vec<Value> = (0..16).map(|m| json!({"timestamp": m * 60000, "participantFrames": {"1": {"minionsKilled": m * 8, "totalGold": m * 400, "xp": m * 500}, "6": {"minionsKilled": m * 6, "totalGold": m * 350, "xp": m * 450}}})).collect();
        let l = lane(&g, p, Some(foe), &long);
        assert!(l.good[0].starts_with("Tu as gagné") && l.rows.len() == 11);
        assert!(!macro_(&g, p, Some(foe), &long, &d).rows.is_empty());
        let a = analyse(&g, p, Some(&g.participants[1]), &d);
        assert!(a.good.iter().any(|x| x.starts_with("KDA")));
    }

    #[test]
    fn after_game_compares_real_games() {
        let game = |id: i64, secs: i64, deaths: i64| -> Game { serde_json::from_value(json!({"gameId": id, "mapId": 11, "gameDuration": secs, "participants": [{"participantId": 1, "teamId": 100, "stats": {"kills": 5, "deaths": deaths, "assists": 5}}]})).unwrap() };
        let g = game(1, 1800, 9);
        let p = &g.participants[0];
        let alone = apres(&g, p, Some(&[game(1, 1800, 9), game(2, 120, 0)]), "x");
        assert!(alone.rows.is_empty() && alone.good.is_empty() && alone.note.starts_with("Pas d'autre partie"));
        let o = apres(&g, p, Some(&[game(2, 120, 0), game(3, 1800, 4)]), "x");
        assert!(o.note.contains("ta dernière partie"));
        assert!(o.work.iter().any(|x| x == "Prochaine partie, vise 4 morts au plus"), "{:?}", o.work);
    }
}
