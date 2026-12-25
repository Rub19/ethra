use crate::store;
use crate::text::now_ms;
use std::collections::BTreeMap;
use std::sync::Mutex;

const KEY: &str = "rw-temps";
const YEAR: &str = "rw-temps-annee-";
const STEP: i64 = 5;
const LIMITS: [i64; 6] = [0, 1, 2, 3, 4, 6];
const NAMES: [(&str, &str); 9] = [("lol", "League"), ("valo", "VALORANT"), ("cs2", "CS2"), ("deadlock", "Deadlock"), ("fortnite", "Fortnite"), ("apex", "Apex"), ("rivals", "Marvel Rivals"), ("dota", "Dota 2"), ("rocket", "Rocket League")];

type Days = BTreeMap<String, BTreeMap<String, i64>>;

static WAIT: Mutex<BTreeMap<String, i64>> = Mutex::new(BTreeMap::new());

fn day(t: i64) -> String {
    chrono::DateTime::from_timestamp_millis(t).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default()
}

fn add(all: &mut Days, today: &str, more: &BTreeMap<String, i64>) -> (i64, i64) {
    let e = all.entry(today.into()).or_default();
    let before = e.values().sum();
    more.iter().for_each(|(g, s)| *e.entry(g.clone()).or_default() += s);
    let after = e.values().sum();
    while all.len() > 60 {
        all.pop_first();
    }
    (before, after)
}

fn sum_year(all: &Days, year: i32) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for (_, games) in all.iter().filter(|(d, _)| d.starts_with(&format!("{year}-"))) {
        games.iter().for_each(|(g, s)| *out.entry(g.clone()).or_default() += s);
    }
    out
}

pub fn year(y: i32) -> BTreeMap<String, i64> {
    store::load(&format!("{YEAR}{y}")).unwrap_or_else(|| sum_year(&store::load(KEY).unwrap_or_default(), y))
}

pub fn tick(games: &[&str]) {
    let mut w = WAIT.lock().unwrap();
    games.iter().for_each(|g| *w.entry(g.to_string()).or_default() += STEP);
    if w.is_empty() || (!games.is_empty() && w.values().max().is_some_and(|s| *s < 60)) {
        return;
    }
    let more = std::mem::take(&mut *w);
    drop(w);
    let now = crate::annee::year_of(now_ms());
    let mut whole = year(now);
    more.iter().for_each(|(g, s)| *whole.entry(g.clone()).or_default() += s);
    store::save(&format!("{YEAR}{now}"), &whole);
    let mut all: Days = store::load(KEY).unwrap_or_default();
    let (before, after) = add(&mut all, &day(now_ms()), &more);
    store::save(KEY, &all);
    let limit = store::settings().play_limit * 3600;
    if limit > 0 && before < limit && after >= limit {
        crate::on_ui(move |a| a.toast(tf!("Tu as joué {} aujourd'hui : c'est la limite que tu as choisie.", "You've played {} today: that's the limit you chose.", span(after))));
    }
}

fn span(s: i64) -> String {
    let m = s / 60;
    if m >= 60 { tf!("{} h {:02}", "{}h {:02}m", m / 60, m % 60) } else { format!("{m} min") }
}

pub fn next(limit: i64) -> i64 {
    LIMITS[(LIMITS.iter().position(|x| *x == limit).unwrap_or(0) + 1) % LIMITS.len()]
}

pub fn limit_label(limit: i64) -> String {
    if limit == 0 { tr!("Limite : aucune", "Limit: none").into() } else { tf!("Limite : {limit} h", "Limit: {limit}h") }
}

fn describe(all: &Days, now: i64) -> String {
    let today = all.get(&day(now));
    let since = day(now - 6 * 86_400_000);
    let week: i64 = all.range(since..).flat_map(|x| x.1.values()).sum();
    if week == 0 {
        return tr!("Rien compté pour l'instant. Kairo compte le temps passé en jeu quand il est ouvert.", "Nothing counted yet. Kairo counts time spent in game while it's open.").into();
    }
    let mut list: Vec<(&String, &i64)> = today.into_iter().flatten().collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.1));
    let names: Vec<String> = list.iter().map(|(g, s)| format!("{} {}", NAMES.iter().find(|n| n.0 == g.as_str()).map_or(g.as_str(), |n| n.1), span(**s))).collect();
    let now = if names.is_empty() { tr!("rien", "nothing").into() } else { names.join(", ") };
    tf!("Aujourd'hui : {now}. Sur 7 jours : {}.", "Today: {now}. Over 7 days: {}.", span(week))
}

pub fn text(_limit: i64) -> String {
    describe(&store::load(KEY).unwrap_or_default(), now_ms())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_adds_up_by_day() {
        let mut all = Days::new();
        let now = 1_800_000_000_000;
        assert!(describe(&all, now).starts_with("Rien"));
        let more = BTreeMap::from([("cs2".to_string(), 1800), ("lol".to_string(), 4200)]);
        assert_eq!(add(&mut all, &day(now - 86_400_000), &more), (0, 6000));
        assert_eq!(add(&mut all, &day(now), &more), (0, 6000));
        assert_eq!(add(&mut all, &day(now), &more), (6000, 12000));
        assert_eq!(sum_year(&all, 2027), BTreeMap::from([("cs2".to_string(), 5400), ("lol".to_string(), 12600)]));
        assert!(sum_year(&all, 2026).is_empty());
        assert_eq!(describe(&all, now), "Aujourd'hui : League 2 h 20, CS2 1 h 00. Sur 7 jours : 5 h 00.");
        (0..80).for_each(|i| { add(&mut all, &day(now + i * 86_400_000), &more); });
        assert_eq!(all.len(), 60);
        assert_eq!((next(0), next(6), next(5)), (1, 0, 1));
    }
}
