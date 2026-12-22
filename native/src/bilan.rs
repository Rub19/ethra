use crate::history::{cs, kda, n, win, Game, Participant};
use crate::live_draft::role_of;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub const MIN_GROUP: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lane {
    pub gold: f64,
    pub cs: f64,
    pub xp: f64,
    pub my_cs: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Fact {
    pub id: i64,
    pub at: i64,
    pub secs: i64,
    pub win: bool,
    pub champ: i64,
    pub role: String,
    pub queue: i64,
    pub me: Participant,
    pub opp: Option<Participant>,
    pub full: Option<Arc<Game>>,
    pub deaths: Option<Vec<f64>>,
    pub at10: Option<Lane>,
    pub at15: Option<Lane>,
    pub kp: Option<f64>,
    pub note: Option<i64>,
    pub lp: Option<i64>,
    pub friend: bool,
}

impl Fact {
    pub fn min(&self) -> f64 {
        (self.secs as f64 / 60.0).max(1.0)
    }
    pub fn stat(&self, k: &str) -> f64 {
        n(&self.me.stats, k)
    }
    pub fn cs_min(&self) -> f64 {
        cs(&self.me.stats) / self.min()
    }
    pub fn vision_min(&self) -> Option<f64> {
        (self.stat("visionScore") > 0.0).then(|| self.stat("visionScore") / self.min())
    }
}

fn lane_at(frames: &[Value], minute: usize, me: i64, opp: i64) -> Option<Lane> {
    let f = &frames.get(minute)?["participantFrames"];
    let v = |id: i64, k: &str| f[id.to_string()][k].as_f64().unwrap_or(0.0);
    let farm = |id: i64| v(id, "minionsKilled") + v(id, "jungleMinionsKilled");
    Some(Lane { gold: v(me, "totalGold") - v(opp, "totalGold"), cs: farm(me) - farm(opp), xp: v(me, "xp") - v(opp, "xp"), my_cs: farm(me) })
}

pub fn fact(g: &Game, puuid: &str, full: Option<Arc<Game>>, frames: &[Value]) -> Fact {
    let base = g.me();
    let me = full.as_ref().and_then(|f| f.find(puuid)).cloned().unwrap_or_else(|| base.clone());
    let role = [role_of(&me), role_of(base)].into_iter().find(|r| !r.is_empty()).unwrap_or_default().to_string();
    let opp = full.as_ref().filter(|f| f.participants.len() > 1).and_then(|f| {
        let same = f.participants.iter().find(|x| x.team_id != me.team_id && !role.is_empty() && role_of(x) == role);
        same.or_else(|| crate::page_profile::lane_opponent(f, &me, frames)).cloned()
    });
    let kp = full.as_ref().filter(|f| f.participants.len() > 1).map(|f| {
        let team: f64 = f.participants.iter().filter(|x| x.team_id == me.team_id).map(|x| n(&x.stats, "kills")).sum();
        ((n(&me.stats, "kills") + n(&me.stats, "assists")) / team.max(1.0)).min(1.0)
    });
    let events: Vec<&Value> = frames.iter().flat_map(|f| f["events"].as_array().into_iter().flatten()).collect();
    let deaths = (!events.is_empty()).then(|| {
        events.iter().filter(|e| e["type"] == "CHAMPION_KILL" && e["victimId"].as_i64() == Some(me.participant_id)).map(|e| e["timestamp"].as_f64().unwrap_or(0.0) / 60000.0).collect()
    });
    let at = |m| opp.as_ref().and_then(|o| lane_at(frames, m, me.participant_id, o.participant_id));
    Fact {
        id: g.game_id,
        at: g.game_creation,
        secs: g.game_duration,
        win: win(&me),
        champ: me.champion_id,
        role,
        queue: g.queue_id,
        at10: at(10),
        at15: at(15),
        note: full.as_ref().and_then(|f| note(f, &me)),
        me,
        opp,
        full,
        deaths,
        kp,
        lp: None,
        friend: false,
    }
}

fn standing(g: &Game, p: &Participant, f: &dyn Fn(&Participant) -> f64) -> f64 {
    let v = f(p);
    let rest = g.participants.iter().filter(|x| x.participant_id != p.participant_id);
    100.0 * rest.map(|x| if f(x) < v { 1.0 } else if f(x) == v { 0.5 } else { 0.0 }).sum::<f64>() / (g.participants.len().max(2) - 1) as f64
}

pub fn note(g: &Game, p: &Participant) -> Option<i64> {
    if g.participants.len() < 4 || g.game_duration < crate::history::REMAKE_SECONDS {
        return None;
    }
    let kills = |t: i64| g.participants.iter().filter(|x| x.team_id == t).map(|x| n(&x.stats, "kills")).sum::<f64>().max(1.0);
    let parts: [(f64, &dyn Fn(&Participant) -> f64); 6] = [
        (0.25, &|x| kda(&x.stats)),
        (0.2, &|x| (n(&x.stats, "kills") + n(&x.stats, "assists")) / kills(x.team_id)),
        (0.2, &|x| n(&x.stats, "totalDamageDealtToChampions")),
        (0.15, &|x| -n(&x.stats, "deaths")),
        (0.1, &|x| n(&x.stats, "goldEarned")),
        (0.1, &|x| cs(&x.stats) + n(&x.stats, "visionScore") * 3.0),
    ];
    let place: f64 = parts.iter().map(|(w, f)| w * standing(g, p, *f)).sum();
    Some((5.0 + place * 0.85 + if win(p) { 10.0 } else { 0.0 }).round().clamp(0.0, 100.0) as i64)
}

pub fn letter(note: i64) -> &'static str {
    match note {
        80.. => "S",
        66.. => "A",
        46.. => "B",
        30.. => "C",
        _ => "D",
    }
}

pub fn letter_tone(note: i64) -> i32 {
    match note {
        80.. => 3,
        66.. => 1,
        46.. => 0,
        30.. => 4,
        _ => 2,
    }
}

pub fn fisher(a: usize, b: usize, c: usize, d: usize) -> f64 {
    let total = a + b + c + d;
    let mut lf = vec![0.0; total + 1];
    for i in 1..=total {
        lf[i] = lf[i - 1] + (i as f64).ln();
    }
    let (row, col) = (a + b, a + c);
    let prob = |x: usize| (lf[row] + lf[total - row] + lf[col] + lf[total - col] - lf[total] - lf[x] - lf[row - x] - lf[col - x] - lf[total + x - row - col]).exp();
    let seen = prob(a);
    let from = (row + col).saturating_sub(total);
    (from..=row.min(col)).map(prob).filter(|q| *q <= seen * (1.0 + 1e-9)).sum::<f64>().min(1.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub key: &'static str,
    pub title: &'static str,
    pub family: &'static str,
    pub advice: &'static str,
    pub with: (usize, usize),
    pub without: (usize, usize),
    pub p: f64,
    pub ids: Vec<i64>,
}

fn rate(x: (usize, usize)) -> f64 {
    x.0 as f64 / x.1.max(1) as f64
}

impl Pattern {
    pub fn gap(&self) -> f64 {
        rate(self.with) - rate(self.without)
    }
    pub fn cost(&self) -> f64 {
        20.0 * self.with.1 as f64 / (self.with.1 + self.without.1).max(1) as f64 * self.gap()
    }
    pub fn trust(&self) -> &'static str {
        if self.p < 0.05 {
            "Preuve solide"
        } else if self.p < 0.2 {
            "Probable"
        } else {
            "À confirmer"
        }
    }
}

type Test<'a> = (&'static str, &'static str, &'static str, &'static str, Box<dyn Fn(usize, &Fact) -> Option<bool> + 'a>);

pub fn hour(t: i64) -> u32 {
    use chrono::{Local, TimeZone, Timelike};
    Local.timestamp_millis_opt(t).single().map(|d| d.hour()).unwrap_or(0)
}

pub fn main_role(f: &[Fact]) -> String {
    let mut c: HashMap<&str, usize> = HashMap::new();
    f.iter().filter(|x| !x.role.is_empty()).for_each(|x| *c.entry(&x.role).or_default() += 1);
    c.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0))).map(|x| x.0.to_string()).unwrap_or_default()
}

pub fn patterns(f: &[Fact]) -> Vec<Pattern> {
    let role = main_role(f);
    let mut played: HashMap<i64, usize> = HashMap::new();
    f.iter().for_each(|x| *played.entry(x.champ).or_default() += 1);
    let end = |x: &Fact| x.at + x.secs * 1000;
    let near = |i: usize, back: usize, gap_min: i64| -> Option<&Fact> {
        for k in 0..back {
            let (now, old) = (f.get(i + k)?, f.get(i + k + 1)?);
            if now.at - end(old) > gap_min * 60_000 {
                return None;
            }
        }
        f.get(i + back)
    };
    let tests: Vec<Test> = vec![
        ("tilt", "Après deux défaites de suite", "Mental", "Fais une vraie pause après deux défaites : reprends au plus tôt une heure après.", Box::new(|i, _| Some(near(i, 2, 90).is_some_and(|x| !x.win) && near(i, 1, 90).is_some_and(|x| !x.win)))),
        ("vite", "Partie relancée moins de 10 minutes après une défaite", "Mental", "Attends dix minutes avant de relancer, le temps de revoir ta dernière mort.", Box::new(|i, _| Some(near(i, 1, 10).is_some_and(|x| !x.win)))),
        ("session", "Quatrième partie de la session, ou plus", "Mental", "Arrête-toi à trois parties d'affilée.", Box::new(|i, _| Some(near(i, 3, 60).is_some()))),
        ("nuit", "Partie lancée après 23 h", "Rythme", "Garde les classées pour plus tôt dans la journée.", Box::new(|_, x| Some(hour(x.at) >= 23 || hour(x.at) < 5))),
        ("morts", "Plus de 6 morts", "Survie", "Fixe-toi une limite : 6 morts, pas une de plus. Recule quand deux adversaires manquent sur la carte.", Box::new(|_, x| Some(x.stat("deaths") > 6.0))),
        ("tot", "Une mort avant 6 minutes", "Survie", "Joue les deux premières vagues sans prendre d'échange risqué.", Box::new(|_, x| x.deaths.as_ref().map(|d| d.iter().any(|t| *t < 6.0)))),
        ("farm", "Moins de 6 CS par minute", "Farm", "Récupère les vagues entre deux objectifs avant de rejoindre un combat.", Box::new(|_, x| (x.role != "utility").then(|| x.cs_min() < 6.0))),
        ("vision", "Moins de 0,7 de vision par minute", "Vision", "Achète une balise de contrôle à chaque retour et utilise ta relique dès qu'elle est prête.", Box::new(|_, x| x.vision_min().map(|v| v < 0.7))),
        ("pink", "Aucune balise de contrôle achetée", "Vision", "Garde 75 pièces d'or pour une balise de contrôle à chaque retour.", Box::new(|_, x| x.me.stats.contains_key("visionWardsBoughtInGame").then(|| x.stat("visionWardsBoughtInGame") == 0.0))),
        ("retard", "En retard d'au moins 300 or à 10 minutes", "Voie", "Quand tu prends du retard, laisse la vague venir vers ta tour au lieu de forcer.", Box::new(|_, x| x.at10.map(|l| l.gold <= -300.0))),
        ("avance", "En avance d'au moins 300 or à 10 minutes", "Voie", "Tu sais convertir une avance : prends les plaques puis aide une autre voie.", Box::new(|_, x| x.at10.map(|l| l.gold >= 300.0))),
        ("kp", "Moins de 45 % de participation aux kills", "Équipe", "Regarde la carte à chaque vague poussée et rejoins le prochain objectif en avance.", Box::new(|_, x| x.kp.map(|k| k < 0.45))),
        ("longue", "Partie de plus de 32 minutes", "Rythme", "En fin de partie, reste groupé et ne meurs pas avant un objectif majeur.", Box::new(|_, x| Some(x.min() > 32.0))),
        ("rare", "Champion joué moins de 5 fois", "Champions", "Essaie les nouveaux champions en partie normale avant de les prendre en classée.", Box::new(|_, x| Some(played[&x.champ] < 5))),
        ("role", "Hors de ton poste principal", "Champions", "Choisis un second poste proche du premier, avec deux champions maîtrisés.", Box::new(|_, x| (!x.role.is_empty() && !role.is_empty()).then(|| x.role != role))),
        ("sang", "Tu prends le premier sang", "Voie", "Tes débuts agressifs marchent : prépare le niveau 2 ou 3 avec ton jungler.", Box::new(|_, x| x.me.stats.contains_key("firstBloodKill").then(|| x.stat("firstBloodKill") > 0.0))),
        ("duo", "Avec un joueur croisé au moins 3 fois dans ton équipe", "Équipe", "Regarde l'onglet Duo pour voir avec qui tu gagnes le plus.", Box::new(|_, x| x.full.is_some().then_some(x.friend))),
    ];
    let mut out = vec![];
    for (key, title, family, advice, test) in tests {
        let (mut with, mut without, mut ids) = ((0, 0), (0, 0), vec![]);
        for (i, x) in f.iter().enumerate() {
            match test(i, x) {
                Some(true) => {
                    with.0 += x.win as usize;
                    with.1 += 1;
                    ids.push(x.id);
                }
                Some(false) => {
                    without.0 += x.win as usize;
                    without.1 += 1;
                }
                None => {}
            }
        }
        let p = Pattern { key, title, family, advice, with, without, p: fisher(with.0, with.1 - with.0, without.0, without.1 - without.0), ids };
        if with.1 >= MIN_GROUP && without.1 >= MIN_GROUP && p.gap().abs() >= 0.1 {
            out.push(p);
        }
    }
    out.sort_by(|a, b| a.cost().total_cmp(&b.cost()));
    out
}

pub const FAMILIES: [&str; 6] = ["Combat", "Farm", "Vision", "Survie", "Objectifs", "Équipe"];

pub fn dna(f: &[Fact]) -> [Option<f64>; 6] {
    let mut sum = [(0.0, 0usize); 6];
    for x in f {
        let Some(o) = &x.opp else { continue };
        let mut add = |i: usize, me: f64, other: f64| {
            if me + other > 0.0 {
                sum[i].0 += (50.0 + (me / (me + other) - 0.5) * 170.0).clamp(0.0, 100.0);
                sum[i].1 += 1;
            }
        };
        let (a, b) = (&x.me.stats, &o.stats);
        for k in ["totalDamageDealtToChampions", "kills"] {
            add(0, n(a, k), n(b, k));
        }
        add(1, cs(a), cs(b));
        add(1, n(a, "goldEarned"), n(b, "goldEarned"));
        add(2, n(a, "visionScore"), n(b, "visionScore"));
        add(3, n(b, "deaths") + 1.0, n(a, "deaths") + 1.0);
        for k in ["damageDealtToObjectives", "damageDealtToTurrets"] {
            add(4, n(a, k), n(b, k));
        }
        add(5, n(a, "assists") + 1.0, n(b, "assists") + 1.0);
    }
    sum.map(|(s, c)| (c >= MIN_GROUP).then(|| s / c as f64))
}

pub struct Profile {
    pub name: &'static str,
    pub line: &'static str,
    pub trap: &'static str,
    pub plan: &'static str,
    shape: [f64; 6],
}

pub const PROFILES: [Profile; 12] = [
    Profile { name: "Le Duelliste", line: "Tu cherches le un contre un et tu le gagnes.", trap: "Un duel gagné loin de l'équipe peut coûter un dragon.", plan: "Après chaque duel gagné, prends une tour ou un objectif dans la minute.", shape: [3.0, 1.0, -1.0, 1.0, 0.0, -1.0] },
    Profile { name: "Le Casse-cou", line: "Beaucoup de dégâts, beaucoup de risques.", trap: "Tes morts redonnent l'avance que tu as gagnée.", plan: "Garde un sort pour repartir avant chaque combat.", shape: [3.0, 0.0, -1.0, -3.0, 0.0, 1.0] },
    Profile { name: "Le Fermier", line: "Tu gagnes la partie par l'or, vague après vague.", trap: "Tu peux arriver trop tard aux combats qui comptent.", plan: "Rejoins l'équipe dès que ton deuxième objet est fini.", shape: [-1.0, 3.0, 0.0, 1.0, 0.0, -1.0] },
    Profile { name: "Le Rouleau", line: "Tu écrases ta voie en or et en dégâts.", trap: "Une avance non convertie disparaît après 25 minutes.", plan: "Transforme chaque avance en plaques puis en première tour.", shape: [2.0, 2.0, 0.0, 0.0, 2.0, -1.0] },
    Profile { name: "L'Éclaireur", line: "Tu vois tout avant les autres.", trap: "Poser une balise seul dans le noir coûte souvent une mort.", plan: "Pose la vision avec un coéquipier, 45 secondes avant l'objectif.", shape: [-1.0, 0.0, 3.0, 0.0, 0.0, 1.0] },
    Profile { name: "Le Survivant", line: "Tu meurs peu et tu restes utile longtemps.", trap: "Trop de prudence laisse l'adversaire jouer seul.", plan: "Prends un risque calculé par partie quand tu as l'avantage du nombre.", shape: [0.0, 0.0, 0.0, 3.0, 0.0, 0.0] },
    Profile { name: "Le Démolisseur", line: "Les tours et les monstres tombent avec toi.", trap: "Pousser sans vision donne des morts gratuites.", plan: "Pousse une voie quand un objectif arrive de l'autre côté.", shape: [0.0, 1.0, 0.0, 0.0, 3.0, -1.0] },
    Profile { name: "Le Lien", line: "Tu es partout où ton équipe se bat.", trap: "À force d'aider, tu peux manquer de niveaux.", plan: "Reprends une vague complète entre deux déplacements.", shape: [0.0, -1.0, 0.0, 0.0, 0.0, 3.0] },
    Profile { name: "Le Gardien", line: "Vision, présence et peu d'erreurs : ton équipe joue mieux avec toi.", trap: "Tu dépends beaucoup de tes coéquipiers.", plan: "Choisis le joueur le plus en forme et joue autour de lui.", shape: [-1.0, -1.0, 2.0, 1.0, 0.0, 2.0] },
    Profile { name: "Le Stratège", line: "Tu gagnes par la carte plus que par les kills.", trap: "Sans dégâts, il faut que l'équipe suive.", plan: "Annonce le prochain objectif une minute avant.", shape: [-1.0, 0.0, 2.0, 1.0, 2.0, 0.0] },
    Profile { name: "Le Chasseur", line: "Tu bouges, tu participes et tu fais mal.", trap: "Les déplacements ratés coûtent des vagues.", plan: "Pousse ta vague avant de partir en chasse.", shape: [2.0, -1.0, 0.0, 0.0, 0.0, 2.0] },
    Profile { name: "Le Patient", line: "Tu grandis sans te presser et tu ne meurs pas.", trap: "La partie peut être jouée avant ton pic de puissance.", plan: "Vise un premier objectif avec l'équipe avant 20 minutes.", shape: [-1.0, 2.0, 0.0, 2.0, 0.0, 0.0] },
];

pub fn profile(d: &[Option<f64>; 6]) -> (&'static Profile, bool) {
    let v: Vec<f64> = d.iter().map(|x| x.map(|v| v - 50.0).unwrap_or(0.0)).collect();
    let len = |x: &[f64]| x.iter().map(|a| a * a).sum::<f64>().sqrt().max(1e-9);
    let mut s: Vec<(f64, &'static Profile)> = PROFILES.iter().map(|p| (p.shape.iter().zip(&v).map(|(a, b)| a * b).sum::<f64>() / len(&p.shape) / len(&v), p)).collect();
    s.sort_by(|a, b| b.0.total_cmp(&a.0));
    (s[0].1, s[0].0 - s[1].0 < 0.05)
}

#[derive(Clone, Debug, Default)]
pub struct Pool {
    pub champ: i64,
    pub role: String,
    pub games: usize,
    pub wins: usize,
    pub month: usize,
    pub month_wins: usize,
    pub kda: f64,
    pub cs: f64,
    pub cs10: Option<f64>,
    pub note: Option<f64>,
    pub last: i64,
}

impl Pool {
    pub fn wr(&self) -> f64 {
        rate((self.wins, self.games))
    }
}

pub fn pool(f: &[Fact], now: i64) -> Vec<Pool> {
    let mut by: HashMap<i64, Vec<&Fact>> = HashMap::new();
    f.iter().for_each(|x| by.entry(x.champ).or_default().push(x));
    let mut out: Vec<Pool> = by
        .into_iter()
        .map(|(champ, l)| {
            let avg = |v: Vec<f64>| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
            let month: Vec<&&Fact> = l.iter().filter(|x| now - x.at < 30 * 86_400_000).collect();
            Pool {
                champ,
                role: main_role(&l.iter().map(|x| Fact { role: x.role.clone(), ..Default::default() }).collect::<Vec<_>>()),
                games: l.len(),
                wins: l.iter().filter(|x| x.win).count(),
                month: month.len(),
                month_wins: month.iter().filter(|x| x.win).count(),
                kda: (l.iter().map(|x| x.stat("kills") + x.stat("assists")).sum::<f64>()) / l.iter().map(|x| x.stat("deaths")).sum::<f64>().max(1.0),
                cs: avg(l.iter().map(|x| x.cs_min()).collect()).unwrap_or(0.0),
                cs10: avg(l.iter().filter_map(|x| x.at10.map(|a| a.my_cs)).collect()),
                note: avg(l.iter().filter_map(|x| x.note.map(|n| n as f64)).collect()),
                last: l.iter().map(|x| x.at).max().unwrap_or(0),
            }
        })
        .collect();
    out.sort_by(|a, b| b.games.cmp(&a.games).then(b.last.cmp(&a.last)));
    out
}

pub fn verdict(p: &Pool, total: usize) -> (&'static str, i32) {
    let share = p.games as f64 / total.max(1) as f64;
    if p.games >= 10 && p.wr() < 0.35 {
        ("À laisser", 2)
    } else if p.month >= 5 && p.games > p.month && rate((p.month_wins, p.month)) + 0.1 < p.wr() {
        ("En baisse", 2)
    } else if p.games >= 50 || (total >= 20 && share >= 0.25) {
        ("Pilier", 3)
    } else if p.games >= 20 && p.wr() >= 0.55 && p.month == 0 {
        ("À relancer", 1)
    } else if p.games >= 10 && p.wr() >= 0.6 {
        ("Piste à tester", 1)
    } else if p.games < 10 {
        ("Trop peu de parties", 4)
    } else {
        ("Stable", 0)
    }
}

pub struct Goal {
    pub name: &'static str,
    pub family: &'static str,
    pub unit: &'static str,
    pub value: f64,
    pub steps: [f64; 4],
}

impl Goal {
    pub fn level(&self) -> usize {
        self.steps.iter().filter(|s| self.value >= **s).count()
    }
}

pub fn goals(f: &[Fact]) -> Vec<Goal> {
    let count = |t: &dyn Fn(&Fact) -> bool| f.iter().filter(|x| t(x)).count() as f64;
    let max = |t: &dyn Fn(&Fact) -> f64| f.iter().map(t).fold(0.0, f64::max);
    let mut champs: HashMap<i64, usize> = HashMap::new();
    f.iter().for_each(|x| *champs.entry(x.champ).or_default() += 1);
    let (mut run, mut best) = (0usize, 0usize);
    for x in f {
        run = if x.win { run + 1 } else { 0 };
        best = best.max(run);
    }
    let g = |name, family, unit, value, steps| Goal { name, family, unit, value, steps };
    vec![
        g("Parties à KDA de 3 ou plus", "Combat", "parties", count(&|x| kda(&x.me.stats) >= 3.0), [5.0, 15.0, 40.0, 80.0]),
        g("Meilleur nombre de kills", "Combat", "kills", max(&|x| x.stat("kills")), [10.0, 15.0, 20.0, 25.0]),
        g("Triplés ou mieux", "Combat", "parties", count(&|x| x.stat("largestMultiKill") >= 3.0), [1.0, 5.0, 12.0, 25.0]),
        g("Pentakills", "Combat", "parties", count(&|x| x.stat("largestMultiKill") >= 5.0), [1.0, 2.0, 4.0, 8.0]),
        g("Parties à 7 CS par minute", "Farm", "parties", count(&|x| x.cs_min() >= 7.0), [3.0, 10.0, 30.0, 60.0]),
        g("Meilleur farm", "Farm", "CS par minute", max(&|x| x.cs_min()), [6.0, 7.5, 9.0, 10.0]),
        g("Parties à 1 de vision par minute", "Vision", "parties", count(&|x| x.vision_min().is_some_and(|v| v >= 1.0)), [3.0, 10.0, 30.0, 60.0]),
        g("Parties à 3 morts ou moins", "Survie", "parties", count(&|x| x.stat("deaths") <= 3.0), [5.0, 15.0, 40.0, 80.0]),
        g("Parties sans mourir", "Survie", "parties", count(&|x| x.stat("deaths") == 0.0), [1.0, 3.0, 8.0, 15.0]),
        g("Parties à 60 % de participation", "Équipe", "parties", count(&|x| x.kp.is_some_and(|k| k >= 0.6)), [5.0, 15.0, 40.0, 80.0]),
        g("Parties notées S", "Progression", "parties", count(&|x| x.note.is_some_and(|k| k >= 80)), [1.0, 5.0, 15.0, 40.0]),
        g("Victoires d'affilée", "Progression", "victoires", best as f64, [3.0, 5.0, 8.0, 12.0]),
        g("Champions différents", "Progression", "champions", champs.len() as f64, [5.0, 15.0, 30.0, 60.0]),
        g("Parties sur un même champion", "Progression", "parties", champs.values().max().copied().unwrap_or(0) as f64, [10.0, 25.0, 50.0, 100.0]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn f(i: i64, win: bool, deaths: i64) -> Fact {
        let me: Participant = serde_json::from_value(json!({"championId": i % 2 + 1, "stats": {"win": win, "kills": 5, "deaths": deaths, "assists": 5, "totalMinionsKilled": 200}})).unwrap();
        Fact { id: i, at: 1_700_000_000_000 - i * 86_400_000, secs: 1800, win, champ: i % 2 + 1, role: "middle".into(), me, ..Default::default() }
    }

    #[test]
    fn fisher_known_values() {
        assert!((fisher(3, 1, 1, 3) - 0.4857).abs() < 0.001);
        assert!((fisher(10, 0, 0, 10) - 0.0000108).abs() < 0.00001);
        assert!((fisher(5, 5, 5, 5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn deaths_pattern_found() {
        let list: Vec<Fact> = (0..20).map(|i| f(i, i < 10, if i < 10 { 2 } else { 9 })).collect();
        let p = patterns(&list);
        let m = p.iter().find(|x| x.key == "morts").unwrap();
        assert_eq!((m.with, m.without), ((0, 10), (10, 10)));
        assert_eq!(m.trust(), "Preuve solide");
        assert!((m.cost() + 10.0).abs() < 1e-9);
        assert!(patterns(&list[..4]).is_empty());
    }

    #[test]
    fn pool_and_goals() {
        let list: Vec<Fact> = (0..24).map(|i| f(i, i % 2 == 0, 2)).collect();
        let p = pool(&list, list[0].at);
        assert_eq!((p[0].games, p[1].games), (12, 12));
        let bad = p.iter().find(|x| x.wins == 0).unwrap();
        assert_eq!(verdict(bad, 24).0, "À laisser");
        let g = goals(&list);
        assert_eq!(g.iter().find(|x| x.name == "Parties à 3 morts ou moins").unwrap().level(), 2);
    }

    #[test]
    fn profile_follows_the_strong_side() {
        assert_eq!(profile(&[Some(50.0), Some(50.0), Some(50.0), Some(80.0), Some(50.0), Some(50.0)]).0.name, "Le Survivant");
        assert_eq!(profile(&[Some(80.0), Some(50.0), Some(40.0), Some(20.0), Some(50.0), Some(60.0)]).0.name, "Le Casse-cou");
        assert_eq!((letter(80), letter(66), letter(46), letter(30), letter(0)), ("S", "A", "B", "C", "D"));
    }
}
