use crate::lang::Tr;
use crate::history::{cs, is_remake, kda, n, win, Game, Participant};
use crate::lol::*;
use crate::page_profile::{col, row, toned, txt};
use crate::text::fr;
use crate::{ms, opt, ss, Cell, Col, Opt, TRow};
use serde_json::Value;

pub const TABS: [(&str, Tr); 10] = [("resume", Tr("Résumé", "Summary")), ("analyse", Tr("Analyse", "Analysis")), ("lane", Tr("Phase de lane", "Laning phase")), ("morts", Tr("Morts", "Deaths")), ("combats", Tr("Combats", "Fights")), ("macro", Tr("Macro", "Macro")), ("support", Tr("Objet de support", "Support item")), ("chrono", Tr("Chronologie", "Timeline")), ("apres", Tr("Après-partie", "Post-game")), ("comparer", Tr("Comparer", "Compare"))];
const FILTERS: [(&str, Tr); 4] = [("all", Tr("Tout", "All")), ("kills", Tr("Kills", "Kills")), ("objs", Tr("Objectifs", "Objectives")), ("items", Tr("Mes achats", "My purchases"))];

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
    tf!("{} %", "{}%", (x * 100.0).round() as i64)
}

fn dec(x: f64) -> String {
    crate::lang::dec(format!("{x:.1}"))
}

fn int(x: f64) -> String {
    fr(x.round() as i64)
}

fn metrics(aram: bool) -> Vec<Metric> {
    let mut v = vec![
        Metric { label: "KDA", val: |_, p| kda(&p.stats), fmt: |x| crate::lang::dec(format!("{x:.2}")), low_good: false },
        Metric { label: tr!("Participation aux kills", "Kill participation"), val: |g, p| (n(&p.stats, "kills") + n(&p.stats, "assists")) / team_sum(g, p, "kills"), fmt: pct, low_good: false },
        Metric { label: tr!("Part des dégâts de l'équipe", "Share of team damage"), val: |g, p| n(&p.stats, "totalDamageDealtToChampions") / team_sum(g, p, "totalDamageDealtToChampions"), fmt: pct, low_good: false },
        Metric { label: tr!("Dégâts par minute", "Damage per minute"), val: |g, p| n(&p.stats, "totalDamageDealtToChampions") / minutes(g), fmt: int, low_good: false },
        Metric { label: tr!("Or par minute", "Gold per minute"), val: |g, p| n(&p.stats, "goldEarned") / minutes(g), fmt: int, low_good: false },
        Metric { label: tr!("Dégâts subis", "Damage taken"), val: |_, p| n(&p.stats, "totalDamageTaken"), fmt: int, low_good: false },
        Metric { label: tr!("Morts", "Deaths"), val: |_, p| n(&p.stats, "deaths"), fmt: |x| int(x), low_good: true },
    ];
    if !aram {
        v.insert(4, Metric { label: tr!("CS par minute", "CS per minute"), val: |g, p| cs(&p.stats) / minutes(g), fmt: dec, low_good: false });
        v.push(Metric { label: tr!("Vision par minute", "Vision per minute"), val: |g, p| n(&p.stats, "visionScore") / minutes(g), fmt: crate::text::d2, low_good: false });
        v.push(Metric { label: tr!("Dégâts aux objectifs", "Damage to objectives"), val: |_, p| n(&p.stats, "damageDealtToObjectives"), fmt: int, low_good: false });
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
        tr!("égal", "even").into()
    } else {
        tf!("{}{p} %", "{}{p}%", if p > 0 { "+" } else { "" })
    }
}

pub fn analyse(g: &Game, p: &Participant, opp: Option<&Participant>, d: &DD) -> Out {
    let ms_ = metrics(g.map_id == 12);
    let others: Vec<&Participant> = g.participants.iter().filter(|x| x.participant_id != p.participant_id).collect();
    let mut out = Out { cols: vec![col(tr!("Statistique", "Stat"), 0.0), col(tr!("Toi", "You"), 120.0), col(if opp.is_some() { tr!("Adversaire direct", "Lane opponent") } else { "—" }, 150.0), col(tr!("Moyenne de la partie", "Game average"), 170.0), col(tr!("Écart", "Gap"), 100.0)], ..Default::default() };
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
    out.good = scored.iter().take(2).filter(|x| x.1 >= 1.05).map(|x| tf!("{} : mieux que les autres joueurs ({})", "{}: better than the other players ({})", x.0, gap(x.1))).collect();
    out.work = scored.iter().rev().take(2).filter(|x| x.1 <= 0.95).map(|x| tf!("{} : moins bien que les autres joueurs ({})", "{}: worse than the other players ({})", x.0, gap(x.1))).collect();
    let name = d.champs.get(&p.champion_id).map(|c| c.name.clone()).unwrap_or_default();
    out.note = tf!("{name} comparé aux 9 autres joueurs{}.", "{name} compared to the 9 other players{}.", opp.and_then(|o| d.champs.get(&o.champion_id)).map(|c| tf!(" et à {} en face", " and to the enemy {}", c.name)).unwrap_or_default());
    out
}

pub fn chrono(g: &Game, p: &Participant, frames: &[Value], d: &DD, filter: &str) -> Out {
    let champ = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.champion_id).unwrap_or(0);
    let team = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.team_id).unwrap_or(0);
    let cname = |pid: i64| d.champs.get(&champ(pid)).map(|c| c.name.clone()).unwrap_or_else(|| tr!("Sbires", "Minions").into());
    let side = |t: i64| if t == p.team_id { (1, tr!("Ton équipe", "Your team")) } else { (2, tr!("Adversaires", "Enemies")) };
    let mut out = Out { cols: vec![col(tr!("Temps", "Time"), 70.0), col("", 100.0), col(tr!("Événement", "Event"), 0.0), col(tr!("Camp", "Side"), 130.0)], ..Default::default() };
    out.filters = FILTERS.iter().map(|(k, l)| opt(format!("mfilter:{k}"), l, *k == filter)).collect();
    for e in frames.iter().flat_map(|f| f["events"].as_array().cloned().unwrap_or_default()) {
        let t = e["timestamp"].as_i64().unwrap_or(0);
        let i = |k: &str| e[k].as_i64().unwrap_or(0);
        let kind = e["type"].as_str().unwrap_or("");
        let line = match kind {
            "CHAMPION_KILL" if filter == "all" || filter == "kills" => {
                let (k, v) = (i("killerId"), i("victimId"));
                let mine = [k, v].contains(&p.participant_id) || e["assistingParticipantIds"].as_array().is_some_and(|l| l.iter().any(|x| x.as_i64() == Some(p.participant_id)));
                let who = if k == p.participant_id { tr!("Tu tues", "You kill").to_string() } else if v == p.participant_id { tf!("{} te tue", "{} kills you", cname(k)) } else { tf!("{} tue", "{} kills", cname(k)) };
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
                Some((icons(vec![img_champ(d, champ(i("killerId")))]), txt(tf!("{} prend {label}", "{} takes {label}", cname(i("killerId")))), side(team(i("killerId")))))
            }
            "BUILDING_KILL" if filter == "all" || filter == "objs" => {
                let what = if e["buildingType"].as_str() == Some("INHIBITOR_BUILDING") { tr!("Un inhibiteur", "Inhibitor") } else { tr!("Une tour", "Tower") };
                let lane = match e["laneType"].as_str().unwrap_or("") {
                    "TOP_LANE" => tr!(" du haut", " top"),
                    "MID_LANE" => tr!(" du milieu", " mid"),
                    "BOT_LANE" => tr!(" du bas", " bot"),
                    _ => "",
                };
                let owner = i("teamId");
                Some((icons(vec![img_champ(d, champ(i("killerId")))]), txt(tf!("{what}{lane} tombe", "{what}{lane} falls")), side(if owner == 100 { 200 } else { 100 })))
            }
            "ITEM_PURCHASED" if filter == "items" && i("participantId") == p.participant_id => {
                let id = i("itemId");
                let it = d.items.get(&id);
                if it.is_none_or(|x| x.total < 300) {
                    None
                } else {
                    Some((icons(vec![img_item(d, id)]), txt(tf!("Achat : {}", "Bought: {}", it.map(|x| x.name.clone()).unwrap_or_default())), side(p.team_id)))
                }
            }
            _ => None,
        };
        if let Some((ic, c, (tn, s))) = line {
            out.rows.push(row(vec![toned(mmss(t), 4), ic, c, toned(s, tn)], ""));
        }
    }
    out.note = if frames.is_empty() { tr!("Le client n'a pas renvoyé la chronologie de cette partie.", "The client didn't return the timeline of this game.").into() } else { tf!("{} événements.", "{} events.", out.rows.len()) };
    out
}

pub fn objective(e: &Value) -> Option<(String, Option<i64>)> {
    match e["type"].as_str()? {
        "ELITE_MONSTER_KILL" => Some((monster(e), None)),
        "BUILDING_KILL" => Some((if e["buildingType"] == "INHIBITOR_BUILDING" { tr!("Inhibiteur", "Inhibitor") } else { tr!("Tour", "Tower") }.into(), e["teamId"].as_i64())),
        _ => None,
    }
}

fn monster(e: &Value) -> String {
    match (e["monsterType"].as_str().unwrap_or(""), e["monsterSubType"].as_str().unwrap_or("")) {
        ("DRAGON", s) => tf!("Dragon {}", "{} Dragon", dragon(s)).trim().into(),
        ("BARON_NASHOR", _) => "Baron Nashor".into(),
        ("RIFTHERALD", _) => tr!("Héraut de la Faille", "Rift Herald").into(),
        ("HORDE", _) => tr!("Larve du Néant", "Voidgrub").into(),
        ("ATAKHAN", _) => "Atakhan".into(),
        (m, _) => m.to_lowercase(),
    }
}

pub fn events(frames: &[Value]) -> Vec<&Value> {
    frames.iter().flat_map(|f| f["events"].as_array().into_iter().flatten()).collect()
}

pub fn no_timeline() -> String {
    tr!("Pas de chronologie pour cette partie. Ouvre League puis reviens ici, Kairo la garde ensuite.", "No timeline for this game. Open League then come back here, Kairo keeps it afterwards.").into()
}

fn verdict(good: Option<bool>) -> Cell {
    match good {
        Some(true) => toned(tr!("Bon", "Good"), 1),
        Some(false) => toned(tr!("À revoir", "Needs work"), 2),
        None => toned(tr!("Correct", "Fair"), 4),
    }
}

pub fn zone(x: f64, y: f64, blue: bool) -> &'static str {
    let (x, y) = if blue { (x, y) } else { (14870.0 - x, 14980.0 - y) };
    if x + y < 7000.0 {
        tr!("Ta base", "Your base")
    } else if x + y > 22800.0 {
        tr!("Base adverse", "Enemy base")
    } else if (x - y).abs() < 1700.0 {
        tr!("Voie du milieu", "Mid lane")
    } else if x < 2600.0 || y > 12300.0 || y < 2600.0 || x > 12300.0 {
        tr!("Voie latérale", "Side lane")
    } else if (x + y - 14900.0).abs() < 1900.0 {
        tr!("Rivière", "River")
    } else if x + y < 14900.0 {
        tr!("Ta jungle", "Your jungle")
    } else {
        tr!("Jungle adverse", "Enemy jungle")
    }
}

pub fn deaths(g: &Game, p: &Participant, frames: &[Value], d: &DD) -> Out {
    let mut out = Out { cols: vec![col(tr!("Temps", "Time"), 70.0), col(tr!("Tueurs", "Killers"), 160.0), col(tr!("Zone", "Area"), 150.0), col("Situation", 0.0), col("Verdict", 120.0)], ..Default::default() };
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
        let deep = matches!(place, "Jungle adverse" | "Enemy jungle" | "Base adverse" | "Enemy base");
        let bad = !traded && (foes.len() >= near + 2 || (near == 0 && deep));
        total += 1;
        avoid += i32::from(bad);
        alone_n += i32::from(near == 0);
        let s = tf!("{} contre {}{}", "{} vs {}{}", if near == 0 { tr!("Seul", "Alone").to_string() } else { tf!("À {}", "{}", near + 1) }, foes.len().max(1), if traded { tr!(", ton équipe a pris quelque chose en échange", ", your team got something in return") } else { "" });
        out.rows.push(row(vec![toned(mmss(t), 4), icons(foes.iter().map(|f| img_champ(d, champ(*f))).collect()), txt(place), txt(s), if bad { toned(tr!("Évitable", "Avoidable"), 2) } else if traded { toned(tr!("Justifiée", "Justified"), 1) } else { toned(tr!("Discutable", "Debatable"), 4) }], if replay { format!("#replay:{}:{t}", g.game_id) } else { String::new() }));
    }
    out.note = if total == 0 { tr!("Aucune mort dans cette partie.", "No deaths in this game.").into() } else { tf!("{total} mort{}, dont {avoid} évitable{}. Alliés comptés d'après leur position la plus proche dans le temps, à une minute près.", "{total} death{}, {avoid} avoidable{:.0}. Allies counted from their closest position in time, within a minute.", crate::lang::s(total as usize), crate::lang::s(avoid as usize)) };
    if total > 0 && replay {
        out.note.insert_str(0, tr!("Clique sur une mort pour revoir le moment. ", "Click a death to watch the moment again. "));
        if crate::replay::wants_api() {
            out.filters = vec![opt("replay-api-on", tr!("Activer le saut direct", "Turn on direct jump"), false)];
            out.note.push_str(tr!(" Saut direct : Kairo change une ligne de game.cfg, le fichier de réglages du jeu, pour que le replay aille seul au bon moment. Une copie du fichier est gardée à côté.", " Direct jump: Kairo changes one line in game.cfg, the game's settings file, so the replay jumps to the right moment on its own. A copy of the file is kept next to it."));
        }
    }
    if total > 0 && avoid * 2 >= total {
        out.work.push(tr!("Avant d'avancer, compte les adversaires visibles : tu es souvent mort en infériorité.", "Before moving up, count the visible enemies: you often died outnumbered.").into());
    }
    if alone_n >= 3 {
        out.work.push(tf!("{alone_n} morts sans allié proche : attends ton équipe ou pose une balise avant.", "{alone_n} deaths with no ally nearby: wait for your team or ward first."));
    }
    if total > 0 && avoid == 0 {
        out.good.push(tr!("Aucune mort évitable.", "No avoidable deaths.").into());
    }
    out
}

pub fn lane(g: &Game, p: &Participant, opp: Option<&Participant>, frames: &[Value]) -> Out {
    let mut out = Out { cols: vec![col(tr!("Repère", "Stat"), 0.0), col(tr!("Toi", "You"), 120.0), col(tr!("Adversaire direct", "Lane opponent"), 150.0), col(tr!("Écart", "Gap"), 120.0)], ..Default::default() };
    let Some(o) = opp.filter(|_| frames.len() > 5 && g.map_id == 11) else {
        out.note = if frames.len() > 5 { tr!("Pas d'adversaire direct trouvé dans cette partie.", "No lane opponent found in this game.").into() } else { no_timeline() };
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
        let c = line(tf!("CS à {at} min", "CS at {at} min"), val(at, p, "cs"), val(at, o, "cs"));
        let m = line(tf!("Or à {at} min", "Gold at {at} min"), val(at, p, "gold"), val(at, o, "gold"));
        line(tf!("Expérience à {at} min", "XP at {at} min"), val(at, p, "xp"), val(at, o, "xp"));
        last = (at, c, m);
    }
    let all = events(frames);
    let count = |x: &Participant, kind: &str| all.iter().filter(|e| e["type"] == kind && e["killerId"].as_i64() == Some(x.participant_id)).count() as i64;
    let duel = |a: &Participant, b: &Participant| all.iter().filter(|e| e["type"] == "CHAMPION_KILL" && e["timestamp"].as_i64().unwrap_or(0) < 900_000 && e["killerId"].as_i64() == Some(a.participant_id) && e["victimId"].as_i64() == Some(b.participant_id)).count() as i64;
    line(tr!("Kills sur l'autre avant 15 min", "Kills on each other before 15 min").into(), duel(p, o), duel(o, p));
    line(tr!("Plaques de tour", "Turret plates").into(), count(p, "TURRET_PLATE_DESTROYED"), count(o, "TURRET_PLATE_DESTROYED"));
    let six = |x: &Participant| all.iter().find(|e| e["type"] == "LEVEL_UP" && e["level"].as_i64() == Some(6) && e["participantId"].as_i64() == Some(x.participant_id)).and_then(|e| e["timestamp"].as_i64());
    if let (Some(a), Some(b)) = (six(p), six(o)) {
        out.rows.push(row(vec![txt(tr!("Niveau 6", "Level 6")), txt(mmss(a)), txt(mmss(b)), toned(if a <= b { tr!("Avant", "First") } else { tr!("Après", "Second") }, if a <= b { 1 } else { 2 })], ""));
    }
    let (at, c, m) = last;
    let text = tf!("À {at} min : {} or et {} CS d'écart.", "At {at} min: {} gold and {} CS difference.", if m >= 0 { format!("+{}", fr(m)) } else { fr(m) }, if c >= 0 { format!("+{c}") } else { c.to_string() });
    if m >= 300 { out.good.push(tf!("Tu as gagné ta phase de lane. {text}", "You won your laning phase. {text}")) } else if m <= -300 { out.work.push(tf!("Tu as perdu ta phase de lane. {text}", "You lost your laning phase. {text}")) } else { out.good.push(tf!("Phase de lane équilibrée. {text}", "Even laning phase. {text}")) }
    out.note = tr!("Comparé minute par minute à ton adversaire direct.", "Compared minute by minute with your lane opponent.").into();
    out
}

pub fn macro_(g: &Game, p: &Participant, opp: Option<&Participant>, frames: &[Value], d: &DD) -> Out {
    let mut out = Out { cols: vec![col("Moment", 170.0), col(tr!("Indicateur", "Metric"), 0.0), col(tr!("Valeur", "Value"), 190.0), col("Verdict", 110.0)], ..Default::default() };
    if frames.len() < 5 {
        out.note = no_timeline();
        return out;
    }
    let val = |at: usize, x: &Participant, k: &str| crate::page_profile::frame_val(&frames[at], x.participant_id, k) as f64;
    let end = frames.len() - 1;
    if g.map_id == 11 {
        for (a, b, label) in [(0, 14, tr!("0 à 14 min", "0 to 14 min")), (14, 25, tr!("14 à 25 min", "14 to 25 min")), (25, usize::MAX, tr!("Après 25 min", "After 25 min"))] {
            let b = b.min(end);
            if b < a + 3 {
                continue;
            }
            let rate = |x: &Participant| (val(b, x, "cs") - val(a, x, "cs")) / (b - a) as f64;
            let (me, foe) = (rate(p), opp.map(rate));
            out.rows.push(row(vec![txt(label), txt(tr!("CS par minute", "CS per minute")), txt(format!("{}{}", dec(me), foe.map(|f| tf!(" contre {}", " vs {}", dec(f))).unwrap_or_default())), verdict(foe.and_then(|f| if me >= f + 0.4 { Some(true) } else if me <= f - 0.4 { Some(false) } else { None }))], ""));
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
        out.rows.push(row(vec![txt(mmss(t)), txt(tr!("Retour à la base, or dépensé", "Recall, gold spent")), txt(fr(spent)), verdict(if spent >= 1300 { Some(true) } else if spent < 900 { Some(false) } else { None })], ""));
    }
    let team = |pid: i64| g.participants.iter().find(|x| x.participant_id == pid).map(|x| x.team_id).unwrap_or(0);
    let (mut there, mut taken) = (0, 0);
    for e in all.iter().filter(|e| e["type"] == "ELITE_MONSTER_KILL" && team(e["killerId"].as_i64().unwrap_or(0)) == p.team_id) {
        let t = e["timestamp"].as_i64().unwrap_or(0);
        let helped = e["killerId"].as_i64() == Some(p.participant_id) || e["assistingParticipantIds"].as_array().is_some_and(|l| l.iter().any(|x| x.as_i64() == Some(p.participant_id)));
        let name = monster(e);
        taken += 1;
        there += i32::from(helped);
        out.rows.push(row(vec![txt(mmss(t)), txt(name), txt(if helped { tr!("Tu y as participé", "You were there") } else { tr!("Pris sans toi", "Taken without you") }), if helped { toned(tr!("Présent", "Present"), 1) } else { toned("Absent", 4) }], ""));
    }
    if !shops.is_empty() && weak * 2 > shops.len() {
        out.work.push(tf!("{weak} retours sur {} avec moins de 900 or : rentre quand tu peux finir un composant.", "{weak} recalls out of {} with less than 900 gold: recall when you can finish a component.", shops.len()));
    }
    if taken > 0 && there * 3 >= taken * 2 {
        out.good.push(tf!("Présent sur {there} objectifs sur {taken}.", "Present at {there} of {taken} objectives."));
    } else if taken >= 3 {
        out.work.push(tf!("Présent sur {there} objectifs sur {taken} pris par ton équipe.", "Present at {there} of {taken} objectives taken by your team."));
    }
    out.note = tr!("Farm par phase, retours à la base et objectifs de ton équipe.", "Farm by phase, recalls and your team's objectives.").into();
    out
}

fn dragon(s: &str) -> &'static str {
    match s {
        "FIRE_DRAGON" => tr!("infernal", "Infernal"),
        "WATER_DRAGON" => tr!("océanique", "Ocean"),
        "EARTH_DRAGON" => tr!("des montagnes", "Mountain"),
        "AIR_DRAGON" => tr!("des nuages", "Cloud"),
        "HEXTECH_DRAGON" => tr!("hextech", "Hextech"),
        "CHEMTECH_DRAGON" => tr!("chimtech", "Chemtech"),
        "ELDER_DRAGON" => tr!("ancestral", "Elder"),
        _ => "",
    }
}

fn same_mode<'a>(g: &Game, recent: &'a [Game], puuid: &str) -> Vec<(&'a Game, &'a Participant)> {
    recent.iter().filter(|x| x.game_id != g.game_id && !is_remake(x) && (x.map_id == 12) == (g.map_id == 12)).filter_map(|x| x.find(puuid).or_else(|| (x.participants.len() == 1).then(|| x.me())).map(|p| (x, p))).collect()
}

fn solo(m: &Metric) -> bool {
    !matches!(m.label, "Participation aux kills" | "Kill participation" | "Part des dégâts de l'équipe" | "Share of team damage")
}

pub fn compare(g: &Game, p: &Participant, recent: Option<&[Game]>, puuid: &str, d: &DD, pick: &str) -> Out {
    let mut out = Out::default();
    let Some(recent) = recent else {
        out.note = tr!("Chargement de tes parties récentes…", "Loading your recent games…").into();
        return out;
    };
    let mut list = same_mode(g, recent, puuid);
    list.sort_by_key(|(x, q)| (q.champion_id != p.champion_id, std::cmp::Reverse(x.game_creation)));
    list.truncate(4);
    let Some(&(other, q)) = list.iter().find(|(x, _)| x.game_id.to_string() == pick).or(list.first()) else {
        out.note = tr!("Pas d'autre partie de ce mode dans tes parties récentes.", "No other game of this mode in your recent games.").into();
        return out;
    };
    let name = |q: &Participant| d.champs.get(&q.champion_id).map(|c| c.name.clone()).unwrap_or_default();
    let result = |q: &Participant| if win(q) { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") };
    out.filters = list.iter().map(|(x, y)| opt(format!("mfilter:{}", x.game_id), format!("{}, {}", name(y), crate::text::ago(x.game_creation)), x.game_id == other.game_id)).collect();
    out.cols = vec![col(tr!("Statistique", "Stat"), 0.0), col(tr!("Cette partie", "This game"), 140.0), col(tr!("L'autre partie", "The other game"), 140.0), col(tr!("Écart", "Gap"), 100.0)];
    out.rows.push(row(vec![txt(tr!("Résultat", "Result")), toned(result(p), if win(p) { 1 } else { 2 }), toned(result(q), if win(q) { 1 } else { 2 }), txt("")], ""));
    let mut scored = vec![];
    for m in metrics(g.map_id == 12).iter().filter(|m| (g.participants.len() > 1 && other.participants.len() > 1) || solo(m)) {
        let (me, then) = ((m.val)(g, p), (m.val)(other, q));
        let r = ratio(me, then, m.low_good);
        scored.push((m.label, r));
        out.rows.push(row(vec![txt(m.label), toned((m.fmt)(me), tone(r)), txt((m.fmt)(then)), toned(gap(r), tone(r))], ""));
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.good = scored.iter().take(3).filter(|x| x.1 >= 1.05).map(|x| tf!("{} : mieux cette fois ({})", "{}: better this time ({})", x.0, gap(x.1))).collect();
    out.work = scored.iter().rev().take(3).filter(|x| x.1 <= 0.95).map(|x| tf!("{} : moins bien cette fois ({})", "{}: worse this time ({})", x.0, gap(x.1))).collect();
    out
}

pub fn apres(g: &Game, p: &Participant, recent: Option<&[Game]>, puuid: &str) -> Out {
    let aram = g.map_id == 12;
    let mut out = Out { cols: vec![col(tr!("Statistique", "Stat"), 0.0), col(tr!("Cette partie", "This game"), 140.0), col(tr!("Ta moyenne", "Your average"), 140.0), col(tr!("Écart", "Gap"), 100.0)], ..Default::default() };
    let Some(recent) = recent else {
        out.note = tr!("Chargement de tes parties récentes…", "Loading your recent games…").into();
        return out;
    };
    let mine = same_mode(g, recent, puuid);
    if mine.is_empty() {
        out.note = tr!("Pas d'autre partie de ce mode dans tes parties récentes.", "No other game of this mode in your recent games.").into();
        return out;
    }
    let mut scored = vec![];
    for m in metrics(aram).iter().filter(|m| mine.iter().all(|(x, _)| x.participants.len() > 1) || solo(m)) {
        let me = (m.val)(g, p);
        let avg = mine.iter().map(|(x, q)| (m.val)(x, q)).sum::<f64>() / mine.len() as f64;
        let r = ratio(me, avg, m.low_good);
        scored.push((m.label, r, (m.fmt)(avg), m.low_good));
        out.rows.push(row(vec![txt(m.label), toned((m.fmt)(me), tone(r)), txt((m.fmt)(avg)), toned(gap(r), tone(r))], ""));
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.good = scored.iter().take(2).filter(|x| x.1 >= 1.05).map(|x| tf!("{} : mieux que d'habitude ({})", "{}: better than usual ({})", x.0, gap(x.1))).collect();
    out.work = scored.iter().rev().take(2).filter(|x| x.1 <= 0.95).map(|x| if x.3 { tf!("Prochaine partie, vise {} {} au plus", "Next game, aim for {} {} at most", x.2, if x.2 == "1" { tr!("mort", "death") } else { tr!("morts", "deaths") }) } else { tf!("Prochaine partie, vise au moins {} en {}", "Next game, aim for at least {} in {}", x.2, x.0.to_lowercase()) }).collect();
    out.note = tf!("Comparée à {} {}.", "Compared to {} {}.", if mine.len() == 1 { tr!("ta dernière partie", "your last game").to_string() } else { tf!("tes {} dernières parties", "your last {} games", mine.len()) }, if aram { tr!("d'ARAM", "in ARAM") } else { tr!("sur la Faille", "on the Rift") });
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
