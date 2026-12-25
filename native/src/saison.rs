use crate::lol::{has_rank, img_emblem, rank_label, rank_score, tier_color, tier_index, Queue, TIERS};
use crate::page_profile::LpPt;
use crate::text::now_ms;
use crate::history::{win, Game};
use crate::{ss, store, AnCard, App, RankRow};
use chrono::{Local, NaiveDate, TimeZone};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const DAY: i64 = 86_400_000;
const GRACE: i64 = 7 * DAY;
const MASTER: i64 = 2800;
const BEFORE: i64 = 30 * DAY;
const AFTER: i64 = 120 * DAY;
const BLUR: i64 = 28 * DAY;
const MISSION: usize = 15;
static MORE: AtomicBool = AtomicBool::new(false);
const QUEUES: [&str; 2] = ["RANKED_SOLO_5x5", "RANKED_FLEX_SR"];

type Finals = HashMap<String, Queue>;

fn start() -> i64 {
    static START: OnceLock<i64> = OnceLock::new();
    *START.get_or_init(|| {
        std::env::var("KAIRO_FAKE_SEASON").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| {
            NaiveDate::from_ymd_opt(2027, 1, 7).and_then(|d| d.and_hms_opt(0, 0, 0)).and_then(|d| Local.from_local_datetime(&d).earliest()).map_or(i64::MAX - GRACE, |d| d.timestamp_millis())
        })
    })
}

fn dropped(before: i64, now: i64) -> bool {
    now < before && (now < 400 || before - now >= 300)
}

fn cut_at(pts: &[LpPt], start: i64) -> usize {
    (0..pts.len())
        .find(|&i| {
            let p = &pts[i];
            p.t >= start && (p.t >= start + GRACE || if i == 0 { p.v < 400 } else { dropped(pts[i - 1].v, p.v) })
        })
        .unwrap_or(pts.len())
}

pub fn parts(pts: &[LpPt]) -> [&[LpPt]; 2] {
    let (old, new) = pts.split_at(cut_at(pts, start()));
    [old, new]
}

pub fn current(pts: &[LpPt]) -> &[LpPt] {
    let [old, new] = parts(pts);
    if new.is_empty() { old } else { new }
}

pub fn crosses(pts: &[LpPt], from: i64, to: i64) -> bool {
    parts(pts)[1].first().is_some_and(|p| from < p.t && p.t <= to)
}

fn key(puuid: &str) -> String {
    format!("rw-rang-2026-{puuid}")
}

fn still_2026(kept: Option<&Queue>, q: &Queue, now: i64, start: i64) -> bool {
    let v = rank_score(q);
    now < start || (now < start + GRACE && kept.map_or(v >= 400, |k| !dropped(rank_score(k), v)))
}

pub fn keep(puuid: &str, ranks: &HashMap<String, Queue>) {
    let (now, start) = (now_ms(), start());
    if now >= start + GRACE {
        return;
    }
    let mut kept: Finals = store::load(&key(puuid)).unwrap_or_default();
    let mut changed = false;
    for k in QUEUES {
        let Some(q) = ranks.get(k).filter(|q| has_rank(Some(q))) else { continue };
        let old = kept.get(k);
        if still_2026(old, q, now, start) && old.is_none_or(|o| rank_score(o) != rank_score(q)) {
            kept.insert(k.into(), q.clone());
            changed = true;
        }
    }
    if changed {
        store::save(&key(puuid), &kept);
    }
}

fn from_score(v: i64) -> Option<Queue> {
    (0..MASTER).contains(&v).then(|| Queue { tier: TIERS[(v / 400) as usize].into(), division: ["IV", "III", "II", "I"][(v % 400 / 100) as usize].into(), league_points: v % 100, ..Default::default() })
}

fn started(last: &Queue, q: Option<&Queue>, now: i64, start: i64) -> bool {
    let Some(q) = q.filter(|q| has_rank(Some(q))) else { return now >= start + GRACE };
    let (a, b) = (rank_score(last), rank_score(q));
    now >= start && (dropped(a, b) || (now >= start + GRACE && a != b))
}

fn road(last: &Queue, q: Option<&Queue>) -> String {
    let Some(q) = q.filter(|q| has_rank(Some(q))) else { return String::new() };
    let top = tier_index(&last.tier) >= 7;
    let left = rank_score(last).min(if top { MASTER } else { i64::MAX }) - rank_score(q);
    match (left > 0, top) {
        (false, _) => tr!("Tu l'as retrouvé", "Back where it was").into(),
        (_, true) => tf!("Encore {left} LP pour revenir Maître", "{left} LP to go to Master"),
        _ => tf!("Encore {left} LP pour y revenir", "{left} LP to get back"),
    }
}

pub fn rows(puuid: &str, ranks: &HashMap<String, Queue>, pts: &[LpPt], own: bool) -> Vec<RankRow> {
    let (now, start) = (now_ms(), start());
    if now < start {
        return vec![];
    }
    let mut kept: Finals = store::load(&key(puuid)).unwrap_or_default();
    if !kept.contains_key(QUEUES[0]) {
        let [old, new] = parts(pts);
        if let Some(q) = old.last().filter(|_| !new.is_empty()).and_then(|p| from_score(p.v)) {
            kept.insert(QUEUES[0].into(), q);
        }
    }
    QUEUES
        .iter()
        .zip([tr!("Rang 2026, Solo/Duo", "2026 rank, Solo/Duo"), tr!("Rang 2026, Flex", "2026 rank, Flex")])
        .filter_map(|(k, label)| {
            let (last, q) = (kept.get(*k)?, ranks.get(*k));
            started(last, q, now, start).then(|| RankRow { emblem: ss(img_emblem(&last.tier)), has: true, label: ss(label), value: ss(rank_label(Some(last))), color: tier_color(&last.tier), sub: ss(if own { road(last, q) } else { String::new() }) })
        })
        .collect()
}

fn blurry(now: i64, start: i64) -> bool {
    now >= start && now < start + BLUR
}

pub fn live_note() -> String {
    if blurry(now_ms(), start()) { tr!("Début de saison : tout le monde repart de Fer IV. Les rangs affichés ne montrent pas encore le vrai niveau.", "Season start: everyone begins again at Iron IV. The ranks shown don't reflect real skill yet.").into() } else { String::new() }
}

fn shown(now: i64, start: i64) -> bool {
    (start - BEFORE..start + AFTER).contains(&now)
}

pub fn title() -> String {
    let (now, start) = (now_ms(), start());
    if !shown(now, start) {
        String::new()
    } else if now < start {
        tr!("La saison 2027 arrive", "Season 2027 is coming").into()
    } else {
        tr!("Rush Classé", "Ranked Rush").into()
    }
}

pub fn sub() -> String {
    let (now, start) = (now_ms(), start());
    if now < start {
        let days = (start - now + DAY - 1) / DAY;
        tf!("Début attendu dans {days} jours, vers le 7 janvier. D'après les annonces de Riot.", "Expected to start in {days} days, around January 7. Based on Riot's announcements.")
    } else {
        tr!("Ta remontée depuis Fer IV, comptée par Kairo.", "Your climb from Iron IV, tracked by Kairo.").into()
    }
}

fn missions(games: &[Game], start: i64) -> usize {
    games.iter().filter(|g| g.game_creation >= start && [420, 440].contains(&g.queue_id) && !crate::history::is_remake(g) && win(g.me())).count()
}

fn mission_card(wins: usize) -> AnCard {
    let (done, left) = (wins / MISSION, wins % MISSION);
    let honor = tr!("Il faut l'honneur 3 ou plus. Compté sur les parties que Kairo connaît.", "Requires honor level 3 or higher. Counted from the games Kairo knows.");
    if done >= 3 {
        return AnCard { tag: ss(tr!("Missions classées", "Ranked missions")), title: ss(tr!("Les 3 missions sont finies", "All 3 missions are done")), text: ss(honor), tone: 1, bar: 1.0, ..Default::default() };
    }
    AnCard { tag: ss(tf!("Mission classée {} sur 3", "Ranked mission {} of 3", done + 1)), title: ss(tf!("{left} victoires sur {MISSION}", "{left} of {MISSION} wins")), text: ss(honor), bar: left as f32 / MISSION as f32, ..Default::default() }
}

fn climb_card(q: &Queue, last: Option<&Queue>, gain: Option<i64>) -> AnCard {
    let v = rank_score(q);
    let goal = last.map(rank_score).filter(|g| *g > 0);
    AnCard {
        tag: ss(tr!("Depuis Fer IV", "Since Iron IV")),
        title: ss(tf!("{} LP gagnés", "{} LP gained", crate::text::fr(v))),
        text: ss(rank_label(Some(q))),
        proof: ss(gain.map(|g| tf!("+{g} LP par victoire en moyenne", "+{g} LP per win on average")).unwrap_or_default()),
        icon: ss(img_emblem(&q.tier)),
        bar: goal.map_or(0.0, |g| (v as f32 / g as f32).min(1.0)),
        ..Default::default()
    }
}

fn changes() -> Vec<AnCard> {
    [
        (tr!("Runes", "Runes"), "Titanborn", tr!("Nouvelle rune majeure : de l'armure et de la résistance magique qui montent en combat, puis une onde de choc.", "New keystone: armor and magic resist that build up in combat, then a shockwave.")),
        (tr!("Runes", "Runes"), tr!("Kleptomancie revient", "Kleptomancy returns"), tr!("De nouveau une rune majeure, avec un butin qui baisse un peu le prix des objets.", "A keystone again, with loot that slightly lowers item prices.")),
        (tr!("Objets", "Items"), tr!("Trois nouveaux objets", "Three new items"), tr!("Fatetaker pour les effets à l'impact, Lifebloom Crown pour la puissance, Gravescourge pour la létalité.", "Fatetaker for on-hit, Lifebloom Crown for ability power, Gravescourge for lethality.")),
        (tr!("Carte", "Map"), tr!("Les Faelights disparaissent", "Faelights are gone"), tr!("Riot les retire de la Faille de l'invocateur.", "Riot is removing them from Summoner's Rift.")),
        (tr!("Sélection", "Champion select"), tr!("Les rôles ennemis affichés", "Enemy roles revealed"), tr!("Pendant les 15 dernières secondes, tu vois le champion et le rôle de chaque adversaire.", "During the last 15 seconds, you see each opponent's champion and role.")),
        (tr!("ARAM du chaos", "ARAM: Mayhem"), tr!("Des augments surchargés", "Overloaded augments"), tr!("Une mise à jour est prévue en janvier, avec un vote pour ramener d'anciens augments.", "An update is planned for January, with a vote to bring back old augments.")),
    ]
    .into_iter()
    .map(|(tag, title, text)| AnCard { tag: ss(tag), title: ss(title), text: ss(text), ..Default::default() })
    .collect()
}

pub fn cards(puuid: &str, games: &[Game], ranks: &HashMap<String, Queue>, pts: &[LpPt]) -> Vec<AnCard> {
    let (now, start) = (now_ms(), start());
    if !shown(now, start) {
        return vec![];
    }
    let kept: Finals = store::load(&key(puuid)).unwrap_or_default();
    let last = kept.get(QUEUES[0]);
    let more = MORE.load(Ordering::SeqCst);
    let button = ss(if more { tr!("Masquer ce qui change", "Hide what's changing") } else { tr!("Voir ce qui change", "See what's changing") });
    let mut out = if now < start {
        vec![
            match last {
                Some(q) => AnCard { tag: ss(tr!("Ton rang 2026", "Your 2026 rank")), title: ss(rank_label(Some(q))), text: ss(tr!("Kairo le garde. Il restera sur ton profil après la remise à zéro.", "Kairo keeps it. It will stay on your profile after the reset.")), icon: ss(img_emblem(&q.tier)), tone: 1, ..Default::default() },
                None => AnCard { tag: ss(tr!("À faire", "To do")), title: ss(tr!("Garde ton rang 2026", "Keep your 2026 rank")), text: ss(tr!("Ouvre Kairo avec League lancé avant le 7 janvier. Sinon ton rang Solo/Duo ne sera pas gardé.", "Open Kairo with League running before January 7. Otherwise your Solo/Duo rank won't be kept.")), tone: 3, ..Default::default() },
            },
            AnCard { tag: ss(tr!("Classé", "Ranked")), title: ss(tr!("Tout le monde repart en Fer IV", "Everyone starts at Iron IV")), text: ss(tr!("Une seule partie de placement. Tes adversaires gardent ton niveau, et tes premières victoires rapportent bien plus de LP.", "Just one placement game. Your opponents still match your skill, and your first wins give far more LP.")), ..Default::default() },
            AnCard { tag: ss(tr!("Missions classées", "Ranked missions")), title: ss(tr!("3 fois 15 victoires", "3 times 15 wins")), text: ss(tr!("Chaque mission donne un jeton pour un skin Héros de guerre intemporel. Il faut l'honneur 3 ou plus.", "Each mission gives a token for a Timeless Victorious skin. Requires honor level 3 or higher.")), ..Default::default() },
        ]
    } else {
        let new = parts(pts)[1];
        let gains: Vec<i64> = games.iter().filter(|g| g.game_creation >= start && win(g.me())).filter_map(|g| crate::page_profile::lp_delta(new, g, games)).filter(|x| *x > 0).collect();
        let gain = (!gains.is_empty()).then(|| gains.iter().sum::<i64>() / gains.len() as i64);
        let q = ranks.get(QUEUES[0]).filter(|q| has_rank(Some(q)));
        let old = kept.get(QUEUES[0]).zip(q).is_some_and(|(l, q)| !started(l, Some(q), now, start));
        let mut out = vec![match q.filter(|_| !old) {
            Some(q) => climb_card(q, last, gain),
            None => AnCard { tag: ss(tr!("Classé", "Ranked")), title: ss(tr!("Joue ta partie de placement", "Play your placement game")), text: ss(tr!("Une seule suffit en Solo/Duo. Tu commenceras en Fer IV.", "One is enough in Solo/Duo. You'll start at Iron IV.")), ..Default::default() },
        }, mission_card(missions(games, start))];
        if blurry(now, start) {
            out.push(AnCard { tag: ss(tr!("À savoir", "Good to know")), title: ss(tr!("Les rangs trompent encore", "Ranks are misleading for now")), text: ss(tr!("Un joueur en Fer peut être un ancien Diamant. Regarde plutôt ses parties que son rang.", "An Iron player may be a former Diamond. Look at their games rather than their rank.")), tone: 3, ..Default::default() });
        }
        out
    };
    if let Some(c) = out.last_mut() {
        (c.button, c.key) = (button, ss("saison-plus"));
    }
    if more {
        out.extend(changes());
    }
    out
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key != "saison-plus" {
        return false;
    }
    MORE.fetch_xor(true, Ordering::SeqCst);
    crate::page_misc::rerender_current(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000 * DAY;

    fn p(day: i64, v: i64) -> LpPt {
        LpPt { t: S + day * DAY, v }
    }

    fn q(tier: &str, division: &str, league_points: i64) -> Queue {
        Queue { tier: tier.into(), division: division.into(), league_points, ..Default::default() }
    }

    #[test]
    fn season_starts_on_the_real_reset() {
        assert_eq!(cut_at(&[p(-3, 1440), p(-2, 0)], S), 2);
        assert_eq!(cut_at(&[p(-3, 1440), p(0, 1425), p(1, 0), p(2, 60)], S), 2);
        assert_eq!(cut_at(&[p(-3, 2200), p(3, 1500), p(4, 1540)], S), 1);
        assert_eq!(cut_at(&[p(-3, 1440), p(9, 1450)], S), 1);
        assert_eq!(cut_at(&[p(-3, 250), p(1, 40)], S), 1);
        assert_eq!((cut_at(&[p(1, 30)], S), cut_at(&[p(1, 1440)], S), cut_at(&[], S)), (0, 1, 0));
    }

    #[test]
    fn last_rank_is_not_overwritten_by_the_reset() {
        let (old, iron) = (q("EMERALD", "II", 40), q("IRON", "IV", 0));
        assert!(still_2026(None, &old, S - 1, S) && still_2026(Some(&old), &q("GOLD", "I", 0), S - 1, S));
        assert!(still_2026(Some(&old), &q("EMERALD", "II", 20), S + 1, S));
        assert!(!still_2026(Some(&old), &iron, S + 1, S) && !still_2026(None, &iron, S + 1, S));
        assert!(!still_2026(Some(&old), &old, S + GRACE, S));
    }

    #[test]
    fn row_waits_for_the_new_season() {
        let old = q("EMERALD", "II", 40);
        assert!(!started(&old, Some(&old), S + 1, S) && !started(&old, Some(&old), S + GRACE, S));
        assert!(started(&old, Some(&q("IRON", "IV", 0)), S + 1, S) && !started(&old, Some(&q("IRON", "IV", 0)), S - 1, S));
        assert!(!started(&old, None, S + 1, S) && started(&old, None, S + GRACE, S));
    }

    #[test]
    fn rush_counts_ranked_wins_only() {
        let g = |t: i64, queue: i64, won: bool| -> Game { serde_json::from_value(serde_json::json!({"gameId": t, "gameCreation": t, "gameDuration": 1800, "queueId": queue, "participants": [{"participantId": 1, "championId": 1, "stats": {"win": won}}]})).unwrap() };
        assert_eq!(missions(&[g(S + 1, 420, true), g(S + 2, 440, true), g(S + 3, 450, true), g(S + 4, 420, false), g(S - 1, 420, true)], S), 2);
        let c = mission_card(19);
        assert_eq!((c.tag.as_str(), c.title.as_str()), ("Mission classée 2 sur 3", "4 victoires sur 15"));
        assert_eq!(mission_card(45).bar, 1.0);
        assert!(blurry(S, S) && !blurry(S - 1, S) && !blurry(S + BLUR, S));
        assert!(shown(S - 10 * DAY, S) && shown(S + 10 * DAY, S) && !shown(S + AFTER, S));
    }

    #[test]
    fn climb_goes_to_last_rank() {
        let c = climb_card(&q("GOLD", "IV", 0), Some(&q("DIAMOND", "IV", 0)), Some(42));
        assert_eq!((c.title.as_str(), c.bar, c.proof.as_str()), ("1\u{202f}200 LP gagnés", 0.5, "+42 LP par victoire en moyenne"));
    }

    #[test]
    fn way_back() {
        let old = q("EMERALD", "II", 40);
        assert_eq!(road(&old, Some(&q("GOLD", "II", 40))), "Encore 800 LP pour y revenir");
        assert_eq!(road(&old, Some(&q("EMERALD", "I", 0))), "Tu l'as retrouvé");
        assert_eq!(road(&q("CHALLENGER", "I", 900), Some(&q("DIAMOND", "I", 60))), "Encore 40 LP pour revenir Maître");
        assert_eq!(road(&old, None), "");
    }

    #[test]
    fn rank_from_the_curve() {
        for x in [q("EMERALD", "II", 40), q("IRON", "IV", 0), q("DIAMOND", "I", 99)] {
            let y = from_score(rank_score(&x)).unwrap();
            assert_eq!((y.tier, y.division, y.league_points), (x.tier, x.division, x.league_points));
        }
        assert!(from_score(MASTER).is_none() && from_score(-5).is_none());
    }
}
