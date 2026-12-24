use crate::lol::{has_rank, img_emblem, rank_label, rank_score, tier_color, tier_index, Queue, TIERS};
use crate::page_profile::LpPt;
use crate::text::now_ms;
use crate::{ss, store, RankRow};
use chrono::{Local, NaiveDate, TimeZone};
use std::collections::HashMap;
use std::sync::OnceLock;

const DAY: i64 = 86_400_000;
const GRACE: i64 = 7 * DAY;
const MASTER: i64 = 2800;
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
