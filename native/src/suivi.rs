use crate::bilan::{fact, letter, letter_tone, Fact, MIN_GROUP};
use crate::history::{is_remake, queues_in, Game, REMAKE_SECONDS};
use crate::page_profile::{col, row, spark, toned, txt, LpPt};
use crate::text::{d1, d2, date_long, date_short, now_ms, pct0, signed};
use crate::{good, ms, opt, ss, store, AnCard, AnLine, AnTable, App, Cell, Opt};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const GOAL: &str = "rw-goal-one";
const LEAVE: &str = "rw-leave";
const MINUTE: i64 = 60_000;
const DAY: i64 = 86_400_000;
const SESSION: i64 = 90;
const EXTRA: i64 = 8 * 60;
const FEW: usize = 5;
const NOTE_MAX: usize = 300;

fn avg(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (s, c) = v.fold((0.0, 0usize), |(s, c), x| (s + x, c + 1));
    (c > 0).then(|| s / c as f64)
}

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n > 1 { "s" } else { "" })
}

fn card(tag: &str, title: impl AsRef<str>, text: impl AsRef<str>, proof: impl AsRef<str>, tone: i32) -> AnCard {
    AnCard { tag: ss(tag), title: ss(title), text: ss(text), proof: ss(proof), tone, ..Default::default() }
}

fn or_dash(v: Option<String>) -> Cell {
    v.map(txt).unwrap_or_else(|| toned("–", 4))
}

pub const GOALS: [(&str, &str); 5] = [
    ("tot", "Pas de mort avant 6 minutes"),
    ("morts", "6 morts au plus"),
    ("farm", "CS par minute"),
    ("vision", "Vision par minute"),
    ("pink", "Au moins une balise de contrôle"),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub key: String,
    pub at: i64,
    pub target: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub id: i64,
    pub at: i64,
    pub champ: i64,
    pub win: bool,
    pub held: bool,
    pub text: String,
}

fn measure(key: &str, x: &Fact) -> Option<f64> {
    let has = |k: &str| x.me.stats.contains_key(k);
    match key {
        "tot" => x.deaths.as_ref().map(|d| d.iter().copied().fold(f64::MAX, f64::min)),
        "morts" => has("deaths").then(|| x.stat("deaths")),
        "farm" => (x.role != "utility" && has("totalMinionsKilled")).then(|| (x.cs_min() * 10.0).round() / 10.0),
        "vision" => x.vision_min().map(|v| (v * 100.0).round() / 100.0),
        "pink" => has("visionWardsBoughtInGame").then(|| x.stat("visionWardsBoughtInGame")),
        _ => None,
    }
}

pub fn goal_new(key: &str, f: &[Fact], now: i64) -> Option<Goal> {
    let own = |fixed: f64| {
        let v: Vec<f64> = f.iter().filter_map(|x| measure(key, x)).take(20).collect();
        if v.len() < MIN_GROUP { fixed } else { avg(v.into_iter()).unwrap_or(fixed) }
    };
    let target = match key {
        "tot" | "morts" => 6.0,
        "farm" => (own(6.0) * 10.0).round() / 10.0,
        "vision" => (own(0.7) * 100.0).round() / 100.0,
        "pink" => 1.0,
        _ => return None,
    };
    Some(Goal { key: key.into(), at: now, target })
}

pub fn goal_saved() -> Option<Goal> {
    store::load(GOAL)
}

impl Goal {
    pub fn title(&self) -> String {
        match self.key.as_str() {
            "farm" => format!("{} CS par minute", d1(self.target)),
            "vision" => format!("{} de vision par minute", d2(self.target)),
            k => GOALS.iter().find(|g| g.0 == k).map(|g| g.1.to_string()).unwrap_or_default(),
        }
    }

    pub fn check(&self, x: &Fact) -> Option<Check> {
        let v = measure(&self.key, x)?;
        let (held, text) = match self.key.as_str() {
            "tot" => (v >= self.target, if v == f64::MAX { "Aucune mort".into() } else { format!("Première mort à {}", crate::text::mmss(v * 60.0)) }),
            "morts" => (v <= self.target, count(v as usize, "mort")),
            "farm" => (v >= self.target, format!("{} CS par minute", d1(v))),
            "vision" => (v >= self.target, format!("{} de vision par minute", d2(v))),
            _ => (v >= self.target, if v == 0.0 { "Aucune balise".into() } else { count(v as usize, "balise") }),
        };
        Some(Check { id: x.id, at: x.at, champ: x.champ, win: x.win, held, text })
    }

    pub fn checks(&self, f: &[Fact]) -> (Vec<Check>, usize) {
        let since: Vec<&Fact> = f.iter().filter(|x| x.at >= self.at).collect();
        let list: Vec<Check> = since.iter().filter_map(|x| self.check(x)).collect();
        let lost = since.len() - list.len();
        (list, lost)
    }
}

pub fn goal_cards(goal: Option<&Goal>, f: &[Fact]) -> Vec<AnCard> {
    let button = |mut c: AnCard, key: String, label: &str| {
        c.key = ss(key);
        c.button = ss(label);
        c
    };
    let Some(g) = goal else {
        return GOALS
            .iter()
            .filter_map(|(k, _)| {
                let g = goal_new(k, f, 0)?;
                let from = if matches!(*k, "farm" | "vision") && f.iter().filter(|x| measure(k, x).is_some()).count() >= MIN_GROUP { "Le seuil vient de ta moyenne récente." } else { "" };
                Some(button(card("Objectif", g.title(), from, "", 0), format!("goal-pick:{k}"), "Choisir"))
            })
            .collect();
    };
    let (list, lost) = g.checks(f);
    let skipped = if lost > 0 { format!("{} sans cette donnée, non {}.", count(lost, "partie"), if lost > 1 { "comptées" } else { "comptée" }) } else { String::new() };
    let mut out = vec![button(card("Ton objectif", g.title(), format!("Choisi le {}.", date_long(g.at)), &skipped, 3), "goal-drop".into(), "Changer d'objectif")];
    let Some(last) = list.first() else {
        out.push(card("En attente", "Aucune partie comptée pour l'instant", "Le résultat s'affiche ici après ta prochaine partie.", "", 4));
        return out;
    };
    out.push(card("Dernière partie comptée", if last.held { "Objectif tenu" } else { "Objectif manqué" }, format!("{}.", last.text), "", good(last.held)));
    let side = |held: bool| {
        let l: Vec<&Check> = list.iter().filter(|c| c.held == held).collect();
        if l.is_empty() { "aucune partie".to_string() } else { format!("{} sur {}", count(l.iter().filter(|c| c.win).count(), "victoire"), count(l.len(), "partie")) }
    };
    let held = list.iter().filter(|c| c.held).count();
    let mut c = card("Bilan", format!("Tenu {held} fois sur {}", count(list.len(), "partie")), format!("Quand il est tenu : {}. Quand il est manqué : {}.", side(true), side(false)), if list.len() < 10 { "Encore peu de parties pour comparer." } else { "" }, 0);
    c.bar = held as f32 / list.len() as f32;
    out.push(c);
    out
}

pub fn goal_table(g: &Goal, f: &[Fact], who: &str, champ: &dyn Fn(i64) -> Cell) -> AnTable {
    let rows = g
        .checks(f)
        .0
        .iter()
        .take(20)
        .map(|c| row(vec![champ(c.champ), toned(if c.held { "Tenu" } else { "Manqué" }, good(c.held)), txt(&c.text), toned(if c.win { "Victoire" } else { "Défaite" }, good(c.win)), toned(date_short(c.at), 4)], format!("match/{}/{who}", c.id)))
        .collect();
    AnTable { title: ss("Partie après partie"), note: ss(g.title()), cols: ms(vec![col("Champion", 0.0), col("Objectif", 100.0), col("Chiffre", 200.0), col("Résultat", 100.0), col("Date", 100.0)]), rows: ms(rows) }
}

pub const FEELS: [&str; 3] = ["Facile", "Équilibré", "Difficile"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DuelSave {
    pub note: String,
    pub note_at: i64,
    pub feel: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Duel {
    pub champ: i64,
    pub foe: i64,
    pub games: usize,
    pub wins: usize,
    pub deaths: f64,
    pub cs_min: f64,
    pub last: i64,
    pub note: String,
    pub feel: Option<usize>,
    pub notes: Vec<(i64, String)>,
}

fn duel_key(champ: i64, foe: i64) -> String {
    format!("rw-duel-{champ}-{foe}")
}

fn duel_from(f: &[Fact], champ: i64, foe: i64, saved: DuelSave, game_note: impl Fn(i64) -> Option<String>) -> Duel {
    let l: Vec<&Fact> = f.iter().filter(|x| x.champ == champ && x.opp.as_ref().is_some_and(|o| o.champion_id == foe)).collect();
    let mut notes: Vec<(i64, String)> = l.iter().filter_map(|x| Some((x.at, clean(&game_note(x.id)?)))).collect();
    notes.push((saved.note_at, saved.note.clone()));
    notes.retain(|n| !n.1.is_empty());
    notes.sort_by_key(|n| std::cmp::Reverse(n.0));
    Duel {
        champ,
        foe,
        games: l.len(),
        wins: l.iter().filter(|x| x.win).count(),
        deaths: avg(l.iter().map(|x| x.stat("deaths"))).unwrap_or(0.0),
        cs_min: avg(l.iter().map(|x| x.cs_min())).unwrap_or(0.0),
        last: l.iter().map(|x| x.at).max().unwrap_or(0),
        note: saved.note,
        feel: saved.feel.filter(|i| *i < FEELS.len()),
        notes,
    }
}

pub fn duel(f: &[Fact], champ: i64, foe: i64) -> Duel {
    duel_from(f, champ, foe, store::load(&duel_key(champ, foe)).unwrap_or_default(), |id| store::get(&format!("rw-note-{id}")))
}

fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NOTE_MAX).collect()
}

impl Duel {
    fn record(&self) -> String {
        format!("{} V - {} D", self.wins, self.games - self.wins)
    }

    pub fn card(&self, champ: &str, foe: &str) -> AnCard {
        let feel = self.feel.map(|i| format!("Ta dernière réponse : {}.", FEELS[i])).unwrap_or_default();
        let text = if self.games == 0 {
            "Aucun duel trouvé dans les parties lues en détail.".to_string()
        } else {
            format!("{} sur {}. {} morts et {} CS par minute en moyenne. Dernier duel le {}.", self.record(), count(self.games, "partie"), d1(self.deaths), d1(self.cs_min), date_long(self.last))
        };
        let mut c = card("Carnet de duel", format!("{champ} contre {foe}"), text, feel, if self.games < FEW { 4 } else { good(self.wins * 2 >= self.games) });
        c.todo = ss(self.notes.first().map(|n| n.1.as_str()).unwrap_or_default());
        c
    }

    pub fn line(&self) -> String {
        let mut p = vec![];
        if self.games > 0 {
            p.push(self.record());
            p.push(format!("{} morts en moyenne", d1(self.deaths)));
        }
        p.extend(self.feel.map(|i| FEELS[i].to_string()));
        p.extend(self.notes.first().map(|n| if n.1.chars().count() > 80 { format!("{}…", n.1.chars().take(79).collect::<String>().trim_end()) } else { n.1.clone() }));
        p.join(" · ")
    }

    pub fn feels(&self) -> Vec<Opt> {
        FEELS.iter().enumerate().map(|(i, l)| opt(format!("duel-feel:{}:{}:{i}", self.champ, self.foe), l, self.feel == Some(i))).collect()
    }
}

fn duel_edit(key: &str, saved: impl Fn(&str) -> DuelSave, now: i64) -> Option<(String, DuelSave)> {
    let (kind, rest) = key.split_once(':')?;
    let mut p = rest.splitn(3, ':');
    let (champ, foe, value) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?);
    let id = duel_key(champ, foe);
    let mut s = saved(&id);
    match kind {
        "duel-note" => {
            s.note = clean(value);
            s.note_at = now;
        }
        "duel-feel" => s.feel = Some(value.parse().ok().filter(|i| *i < FEELS.len())?),
        _ => return None,
    }
    Some((id, s))
}

fn leave_at(now: DateTime<Local>, minutes: i64) -> Option<i64> {
    if !(0..1440).contains(&minutes) {
        return None;
    }
    (-1..=1)
        .filter_map(|k| {
            let t = (now.date_naive() + Duration::days(k)).and_hms_opt(minutes as u32 / 60, minutes as u32 % 60, 0)?;
            Local.from_local_datetime(&t).earliest()
        })
        .map(|t| t.timestamp_millis())
        .min_by_key(|t| (t - now.timestamp_millis()).abs())
}

fn clock(t: i64) -> Option<(i64, String)> {
    let d = Local.timestamp_millis_opt(t).single()?;
    Some(((d.hour() * 60 + d.minute()) as i64, format!("{:02}:{:02}", d.hour(), d.minute())))
}

pub fn leave_saved(now: i64) -> Option<i64> {
    store::load::<i64>(LEAVE).filter(|t| now - t < 60 * MINUTE)
}

pub fn leave_opts(now: i64, at: Option<i64>) -> Vec<Opt> {
    let quarter = 15 * MINUTE;
    (1..=12)
        .filter_map(|k| {
            let t = (now.div_euclid(quarter) + k) * quarter;
            let (m, label) = clock(t)?;
            Some(opt(format!("leave:{m}"), label, at == Some(t)))
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub queue: i64,
    pub games: usize,
    pub on_time: usize,
    pub long: i64,
}

impl Fit {
    pub fn verdict(&self) -> (&'static str, i32) {
        if self.on_time * 10 >= self.games * 9 {
            ("Ça passe", 1)
        } else if self.on_time * 2 >= self.games {
            ("Risqué", 3)
        } else {
            ("Trop court", 2)
        }
    }
}

pub fn fits(games: &[Game], now: i64, at: i64) -> Vec<Fit> {
    let recent: Vec<Game> = games.iter().filter(|g| !is_remake(g) && g.queue_id != 0).cloned().collect();
    let left = (at - now) / 1000;
    queues_in(&recent)
        .into_iter()
        .filter_map(|queue| {
            let l: Vec<&Game> = recent.iter().filter(|g| g.queue_id == queue).take(20).collect();
            if now - l[0].game_creation > 30 * DAY {
                return None;
            }
            let mut secs: Vec<i64> = l.iter().map(|g| g.game_duration).collect();
            secs.sort_by_key(|s| std::cmp::Reverse(*s));
            Some(Fit { queue, games: secs.len(), on_time: secs.iter().filter(|s| **s + EXTRA <= left).count(), long: secs[secs.len() / 10] })
        })
        .collect()
}

pub fn leave_cards(games: &[Game], now: i64, at: i64, queue: &dyn Fn(i64) -> String) -> Vec<AnCard> {
    let hour = clock(at).map(|c| c.1).unwrap_or_default();
    if at <= now {
        return vec![card("Départ", format!("Il est {hour} passé"), "L'heure de départ est atteinte.", "", 4)];
    }
    let list = fits(games, now, at);
    if list.is_empty() {
        return vec![card("Départ", format!("Départ à {hour}"), "Aucune partie des 30 derniers jours pour estimer une durée.", "", 4)];
    }
    list.iter()
        .map(|f| {
            let (tag, tone) = f.verdict();
            let few = f.games < FEW;
            let long = (f.long + 59) / 60;
            let mut c = card(
                tag,
                queue(f.queue),
                format!("{} sur {} {} finie{} avant {hour}, avec 8 minutes pour la file, la sélection et le chargement.", f.on_time, count(f.games, "partie"), if f.on_time > 1 { "seraient" } else { "serait" }, if f.on_time > 1 { "s" } else { "" }),
                format!("{}{}", if f.games < 10 { format!("La plus longue a duré {long} min.") } else { format!("Environ 1 partie sur 10 dépasse {long} min.") }, if few { " Peu de parties : réponse peu sûre." } else { "" }),
                if few { 4 } else { tone },
            );
            c.bar = f.on_time as f32 / f.games as f32;
            c
        })
        .collect()
}

fn period(t: i64, month: bool) -> Option<NaiveDate> {
    let d = Local.timestamp_millis_opt(t).single()?.date_naive();
    if month { d.with_day(1) } else { Some(d - Duration::days(d.weekday().num_days_from_monday() as i64)) }
}

fn start_ms(d: NaiveDate) -> i64 {
    d.and_hms_opt(0, 0, 0).and_then(|t| Local.from_local_datetime(&t).earliest()).map(|t| t.timestamp_millis()).unwrap_or(0)
}

fn trend(title: &str, vals: &[(Option<f64>, usize)], fmt: fn(f64) -> String, before: &str, better: Option<bool>) -> Option<AnLine> {
    let known: Vec<(f64, usize)> = vals.iter().filter_map(|(v, n)| Some(((*v)?, *n))).collect();
    let (now, n) = *known.last()?;
    let old = Some(known[known.len().checked_sub(2)?]);
    let sure = old.is_some_and(|o| o.1 >= MIN_GROUP && n >= MIN_GROUP && fmt(o.0) != fmt(now));
    let tone = match (better, old) {
        (Some(up), Some(o)) if sure => good((now > o.0) == up),
        _ => 4,
    };
    let path: Vec<f64> = known.iter().map(|k| k.0).collect();
    Some(AnLine { title: ss(title), value: ss(fmt(now)), sub: ss(old.map(|o| format!("{} {before}", fmt(o.0))).unwrap_or_default()), path: ss(spark(&path, 300.0, 60.0)), tone, delta: ss("") })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Week {
    pub start: i64,
    pub games: usize,
    pub after_loss: usize,
    pub quick: usize,
    pub streak: usize,
    pub after_two: usize,
    pub after_two_wins: usize,
    pub deaths_after: Option<f64>,
    pub deaths_other: Option<f64>,
}

pub fn mental(f: &[Fact]) -> Vec<Week> {
    let near = |i: usize, minutes: i64| -> Option<&Fact> { f.get(i + 1).filter(|o| f[i].at - (o.at + o.secs * 1000) < minutes * MINUTE) };
    let lost = |i: usize| near(i, SESSION).is_some_and(|x| !x.win);
    let mut weeks: BTreeMap<NaiveDate, Vec<usize>> = BTreeMap::new();
    for (i, x) in f.iter().enumerate() {
        if let Some(d) = period(x.at, false) {
            weeks.entry(d).or_default().push(i);
        }
    }
    weeks
        .into_iter()
        .map(|(d, l)| {
            let two: Vec<usize> = l.iter().copied().filter(|&i| lost(i) && lost(i + 1)).collect();
            Week {
                start: start_ms(d),
                games: l.len(),
                after_loss: l.iter().filter(|&&i| lost(i)).count(),
                quick: l.iter().filter(|&&i| near(i, 10).is_some_and(|x| !x.win)).count(),
                streak: l.iter().map(|&i| f[i..].iter().take_while(|x| !x.win).count()).max().unwrap_or(0),
                after_two: two.len(),
                after_two_wins: two.iter().filter(|&&i| f[i].win).count(),
                deaths_after: avg(l.iter().filter(|&&i| lost(i)).map(|&i| f[i].stat("deaths"))),
                deaths_other: avg(l.iter().filter(|&&i| !lost(i)).map(|&i| f[i].stat("deaths"))),
            }
        })
        .collect()
}

pub fn mental_table(w: &[Week]) -> AnTable {
    let part = |a: usize, b: usize| or_dash((b > 0).then(|| format!("{a} sur {b}")));
    let rows = w
        .iter()
        .rev()
        .take(12)
        .map(|w| row(vec![txt(format!("Semaine du {}", date_short(w.start))), txt(w.games.to_string()), part(w.quick, w.after_loss), txt(w.streak.to_string()), part(w.after_two_wins, w.after_two), or_dash(w.deaths_after.map(d1)), or_dash(w.deaths_other.map(d1))], ""))
        .collect();
    AnTable {
        title: ss("Semaine par semaine"),
        note: ss("Des comptes, sans jugement. « Après une défaite » : la partie suivante, lancée moins de 90 minutes après. « Relancées vite » : moins de 10 minutes après."),
        cols: ms(vec![col("Semaine", 0.0), col("Parties", 80.0), col("Relancées vite", 130.0), col("Défaites de suite", 140.0), col("Gagnées après 2 défaites", 190.0), col("Morts après défaite", 160.0), col("Morts sinon", 110.0)]),
        rows: ms(rows),
    }
}

pub fn mental_lines(w: &[Week]) -> Vec<AnLine> {
    let w = &w[w.len().saturating_sub(12)..];
    let line = |title: &str, f: &dyn Fn(&Week) -> (Option<f64>, usize), fmt: fn(f64) -> String| trend(title, &w.iter().map(f).collect::<Vec<_>>(), fmt, "la semaine d'avant", None);
    [
        line("Relancées moins de 10 min après une défaite", &|w| ((w.after_loss > 0).then(|| w.quick as f64 / w.after_loss as f64), w.after_loss), pct0),
        line("Plus longue série de défaites", &|w| (Some(w.streak as f64), w.games), |v| v.to_string()),
        line("Victoires après deux défaites", &|w| ((w.after_two > 0).then(|| w.after_two_wins as f64 / w.after_two as f64), w.after_two), pct0),
        line("Morts après une défaite", &|w| (w.deaths_after, w.after_loss), d1),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Month {
    pub start: i64,
    pub games: usize,
    pub wins: usize,
    pub kda: f64,
    pub cs: Option<f64>,
    pub vision: Option<f64>,
    pub note: Option<f64>,
    pub noted: usize,
    pub lp: Option<i64>,
}

pub fn season(f: &[Fact], lp: &[LpPt]) -> Vec<Month> {
    let mut months: BTreeMap<NaiveDate, Vec<&Fact>> = BTreeMap::new();
    for x in f {
        if let Some(d) = period(x.at, true) {
            months.entry(d).or_default().push(x);
        }
    }
    months
        .into_iter()
        .map(|(d, l)| {
            let inside: Vec<i64> = lp.iter().filter(|p| period(p.t, true) == Some(d)).map(|p| p.v).collect();
            let start = start_ms(d);
            let from = lp.iter().filter(|p| p.t < start).next_back().map(|p| p.v).or_else(|| (inside.len() > 1).then(|| inside[0]));
            let sum = |k: &str| l.iter().map(|x| x.stat(k)).sum::<f64>();
            Month {
                start,
                games: l.len(),
                wins: l.iter().filter(|x| x.win).count(),
                kda: (sum("kills") + sum("assists")) / sum("deaths").max(1.0),
                cs: avg(l.iter().map(|x| x.cs_min())),
                vision: avg(l.iter().filter_map(|x| x.vision_min())),
                note: avg(l.iter().filter_map(|x| x.note.map(|n| n as f64))),
                noted: l.iter().filter(|x| x.note.is_some()).count(),
                lp: inside.last().zip(from).map(|(a, b)| a - b),
            }
        })
        .collect()
}

fn month_name(t: i64) -> String {
    let year = Local.timestamp_millis_opt(t).single().map(|d| d.year()).unwrap_or(0);
    let d = date_long(t);
    format!("{} {year}", d.split_once(' ').map(|x| x.1).unwrap_or_default())
}

pub fn season_table(m: &[Month]) -> AnTable {
    let rows = m
        .iter()
        .rev()
        .take(12)
        .map(|m| {
            let wr = m.wins as f64 / m.games.max(1) as f64;
            let note = m.note.map(|n| n.round() as i64);
            row(
                vec![
                    txt(month_name(m.start)),
                    txt(m.games.to_string()),
                    toned(pct0(wr), if m.games < MIN_GROUP { 4 } else { good(wr >= 0.5) }),
                    txt(d2(m.kda)),
                    or_dash(m.cs.map(d1)),
                    or_dash(m.vision.map(d2)),
                    note.map(|n| toned(format!("{} {n}", letter(n)), letter_tone(n))).unwrap_or_else(|| toned("–", 4)),
                    m.lp.map(|v| toned(signed(v), good(v >= 0))).unwrap_or_else(|| toned("–", 4)),
                ],
                "",
            )
        })
        .collect();
    AnTable {
        title: ss("Mois par mois"),
        note: ss("Parties sur la Faille gardées par Kairo : le premier mois peut être incomplet. La note ne compte que les parties lues en détail. LP : le gain du mois en Solo/Duo, quand il est connu."),
        cols: ms(vec![col("Mois", 0.0), col("Parties", 80.0), col("Victoires", 90.0), col("KDA", 80.0), col("CS / min", 90.0), col("Vision / min", 110.0), col("Note", 80.0), col("LP", 80.0)]),
        rows: ms(rows),
    }
}

pub fn season_lines(m: &[Month]) -> Vec<AnLine> {
    let m = &m[m.len().saturating_sub(12)..];
    let before = m.len().checked_sub(2).map(|_| "au relevé d'avant").unwrap_or_default();
    let line = |title: &str, f: &dyn Fn(&Month) -> (Option<f64>, usize), fmt: fn(f64) -> String| trend(title, &m.iter().map(f).collect::<Vec<_>>(), fmt, before, Some(true));
    [
        line("Victoires", &|m| (Some(m.wins as f64 / m.games.max(1) as f64), m.games), pct0),
        line("KDA", &|m| (Some(m.kda), m.games), d2),
        line("CS par minute", &|m| (m.cs, m.games), d1),
        line("Vision par minute", &|m| (m.vision, m.games), d2),
        line("Note moyenne", &|m| (m.note, m.noted), |v| v.round().to_string()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn own_facts(a: &App) -> Vec<Fact> {
    let Some(puuid) = a.self_.as_ref().map(|s| s.puuid.clone()) else { return vec![] };
    let games: Vec<Game> = store::load(&format!("rw-games-{puuid}")).unwrap_or_default();
    games.iter().filter(|g| g.map_id == 11 && g.game_duration >= REMAKE_SECONDS).take(100).map(|g| fact(g, &puuid, None, &[])).collect()
}

pub fn action(a: &mut App, key: &str) -> bool {
    let (kind, value) = key.split_once(':').unwrap_or((key, ""));
    match kind {
        "goal-pick" => {
            if let Some(g) = goal_new(value, &own_facts(a), now_ms()) {
                store::save(GOAL, &g);
            }
        }
        "goal-drop" => store::remove(&[GOAL.to_string()]),
        "duel-note" | "duel-feel" => {
            if let Some((id, s)) = duel_edit(key, |id| store::load(id).unwrap_or_default(), now_ms()) {
                if s.note.is_empty() && s.feel.is_none() { store::remove(&[id]) } else { store::save(&id, &s) }
            }
        }
        "leave" => {
            if let Some(t) = value.parse().ok().and_then(|m| leave_at(Local::now(), m)) {
                store::save(LEAVE, &t);
            }
        }
        "leave-off" => store::remove(&[LEAVE.to_string()]),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Participant;
    use serde_json::json;

    fn at(d: u32, h: u32, m: u32) -> i64 {
        Local.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap().timestamp_millis()
    }

    fn f(id: i64, at: i64, win: bool, deaths: i64, cs: i64) -> Fact {
        let me: Participant = serde_json::from_value(json!({"championId": 1, "stats": {"win": win, "kills": 4, "assists": 4, "deaths": deaths, "totalMinionsKilled": cs, "visionScore": 30}})).unwrap();
        Fact { id, at, secs: 1800, win, champ: 1, role: "middle".into(), me, opp: Some(Participant { champion_id: 2 + id % 2, ..Default::default() }), ..Default::default() }
    }

    #[test]
    fn goal_counts_only_known_games_since_the_choice() {
        let mut l = vec![f(4, at(20, 12, 0), true, 3, 210), f(3, at(19, 12, 0), false, 9, 150), f(2, at(18, 12, 0), true, 6, 180), f(1, at(10, 12, 0), true, 2, 180)];
        let g = goal_new("morts", &l, at(15, 0, 0)).unwrap();
        let (c, lost) = g.checks(&l);
        assert_eq!((c.iter().map(|c| c.held).collect::<Vec<_>>(), lost), (vec![true, false, true], 0));
        assert_eq!(c[1].text, "9 morts");
        assert_eq!(goal_cards(Some(&g), &l)[2].text, "Quand il est tenu : 2 victoires sur 2 parties. Quand il est manqué : 0 victoire sur 1 partie.");
        l[0].deaths = Some(vec![5.5, 20.0]);
        l[1].deaths = Some(vec![]);
        let (c, lost) = goal_new("tot", &l, at(15, 0, 0)).unwrap().checks(&l);
        assert_eq!((c[0].held, c[0].text.as_str(), c[1].held, lost), (false, "Première mort à 5:30", true, 1));
        assert_eq!(goal_new("farm", &l, 0).unwrap().target, 6.0);
        l.push(f(0, at(9, 12, 0), true, 2, 240));
        assert_eq!(goal_new("farm", &l, 0).unwrap().target, 6.4);
        assert_eq!((goal_new("next", &l, 0), goal_cards(None, &l).len()), (None, 5));
    }

    #[test]
    fn duel_gathers_games_and_notes() {
        let l = vec![f(4, at(20, 12, 0), true, 3, 210), f(3, at(19, 12, 0), false, 9, 150), f(2, at(18, 12, 0), false, 6, 180)];
        let (id, s) = duel_edit("duel-note:1:2:Attention : niveau 6\nrecule", |_| DuelSave::default(), at(19, 0, 0)).unwrap();
        assert_eq!((id.as_str(), s.note.as_str()), ("rw-duel-1-2", "Attention : niveau 6 recule"));
        let (_, s) = duel_edit("duel-feel:1:2:2", |_| s.clone(), 0).unwrap();
        let d = duel_from(&l, 1, 2, s, |id| (id == 4).then(|| "Bon début".to_string()));
        assert_eq!((d.games, d.wins, d.deaths, d.last), (2, 1, 4.5, at(20, 12, 0)));
        assert_eq!(d.notes.iter().map(|n| n.1.as_str()).collect::<Vec<_>>(), ["Bon début", "Attention : niveau 6 recule"]);
        assert_eq!(d.line(), "1 V - 1 D · 4,5 morts en moyenne · Difficile · Bon début");
        assert!(duel_edit("duel-feel:1:2:3", |_| DuelSave::default(), 0).is_none());
        assert_eq!(duel_edit(&format!("duel-note:1:2:{}", "é".repeat(400)), |_| DuelSave::default(), 0).unwrap().1.note.chars().count(), 300);
    }

    #[test]
    fn leaving_after_midnight() {
        let now = at(23, 23, 40);
        let local = Local.timestamp_millis_opt(now).unwrap();
        assert_eq!(leave_at(local, 20), Some(at(24, 0, 20)));
        assert_eq!(leave_at(local, 23 * 60 + 39), Some(at(23, 23, 39)));
        assert_eq!(leave_at(local, 1440), None);
        let o = leave_opts(now, Some(at(24, 0, 0)));
        assert_eq!((o.len(), o[0].key.as_str(), o[1].key.as_str(), o[1].label.as_str(), o[1].on), (12, "leave:1425", "leave:0", "00:00", true));
        let g = |queue_id: i64, min: i64| Game { queue_id, game_duration: min * 60, game_creation: now - DAY, ..Default::default() };
        let mut games: Vec<Game> = (0..20).map(|i| g(420, if i < 2 { 45 } else { 30 })).collect();
        games.extend([g(450, 32), g(450, 33), g(450, 2), g(0, 10)]);
        let r = fits(&games, now, at(24, 0, 20));
        assert_eq!(r, vec![Fit { queue: 420, games: 20, on_time: 18, long: 1800 }, Fit { queue: 450, games: 2, on_time: 1, long: 33 * 60 }]);
        assert_eq!((r[0].verdict().0, r[1].verdict().0), ("Ça passe", "Risqué"));
        assert_eq!(fits(&games, now, at(24, 0, 0))[0].verdict().0, "Trop court");
    }

    #[test]
    fn mental_by_week() {
        let l = vec![f(5, at(22, 15, 0), true, 2, 100), f(4, at(22, 14, 0), false, 8, 100), f(3, at(22, 13, 25), false, 6, 100), f(2, at(22, 10, 0), true, 4, 100), f(1, at(15, 10, 0), false, 5, 100)];
        let w = mental(&l);
        assert_eq!(w.len(), 2);
        assert_eq!((w[1].start, w[1].games, w[1].after_loss, w[1].quick, w[1].streak), (at(21, 0, 0), 4, 2, 1, 2));
        assert_eq!((w[1].after_two, w[1].after_two_wins, w[1].deaths_after, w[1].deaths_other), (1, 1, Some(5.0), Some(5.0)));
        assert_eq!(mental_lines(&w).len(), 1);
        assert!(mental_lines(&[]).is_empty());
    }

    #[test]
    fn season_by_month() {
        let nov = Local.with_ymd_and_hms(2026, 11, 20, 12, 0, 0).unwrap().timestamp_millis();
        let l = vec![f(3, at(20, 12, 0), true, 4, 240), f(2, at(2, 12, 0), false, 4, 180), f(1, nov, true, 2, 180)];
        let lp = [LpPt { t: nov, v: 1000 }, LpPt { t: at(2, 13, 0), v: 980 }, LpPt { t: at(20, 13, 0), v: 1034 }];
        let m = season(&l, &lp);
        assert_eq!((m.len(), m[1].games, m[1].wins, m[1].kda, m[1].cs, m[1].lp), (2, 2, 1, 2.0, Some(7.0), Some(34)));
        assert_eq!((m[0].lp, m[1].note), (None, None));
        assert_eq!(month_name(m[1].start), "décembre 2026");
        assert_eq!(season_lines(&m).len(), 4);
    }
}
