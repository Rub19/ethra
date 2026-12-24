use crate::lang::Tr;
use crate::bilan::{self, Fact, MIN_GROUP};
use crate::history::{cs, minutes_text, n, Game, Participant};
use crate::live_draft::role_of;
use crate::lol::{img_champ, img_splash, DD};
use crate::page_profile::{col, iconed, played_with, row, toned, txt, Mate};
use crate::text::{ago, d1, d2, date_long, fold, fr, pct0, signed};
use crate::{good, ms, ss, stat, with_app, AnBar, AnBlock, AnCard, AnData, AnTable, App, BandeData, BandePlayer};
use std::cell::RefCell;
use std::collections::BTreeMap;

const GAP: i64 = 90 * 60_000;
const TOGETHER: usize = 3;
const FRIENDS: usize = 7;
const ASK_MAX: usize = 100;

thread_local! {
    static NIGHT: RefCell<Option<(i64, BandeData)>> = const { RefCell::new(None) };
    static ASK: RefCell<(String, Option<usize>)> = const { RefCell::new((String::new(), Some(0))) };
}

fn avg(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (s, c) = v.fold((0.0, 0usize), |(s, c), x| (s + x, c + 1));
    (c > 0).then(|| s / c as f64)
}

fn wins(f: &[&Fact]) -> usize {
    f.iter().filter(|x| x.win).count()
}

fn wr(f: &[&Fact]) -> f64 {
    wins(f) as f64 / f.len().max(1) as f64
}

fn vd(f: &[&Fact]) -> String {
    tf!("{} V - {} D", "{}W - {}L", wins(f), f.len() - wins(f))
}

fn games(n: usize) -> String {
    tf!("{n} partie{}", "{n} game{}", crate::lang::s(n as usize))
}

fn secs(f: &[&Fact]) -> i64 {
    f.iter().map(|x| x.secs).sum()
}

fn short(name: &str) -> &str {
    name.split('#').next().unwrap_or_default()
}

fn role_name(r: &str) -> &'static str {
    match r {
        "top" => "Top",
        "jungle" => "Jungle",
        "middle" => "Mid",
        "bottom" => "ADC",
        "utility" => "Support",
        _ => "–",
    }
}

fn champ(d: &DD, id: i64) -> String {
    d.champs.get(&id).map(|c| c.name.clone()).unwrap_or_else(|| format!("Champion {id}"))
}

fn card(tag: &str, title: impl AsRef<str>, text: impl AsRef<str>, proof: impl AsRef<str>, todo: &str, tone: i32) -> AnCard {
    AnCard { tag: ss(tag), title: ss(title), text: ss(text), proof: ss(proof), todo: ss(todo), tone, ..Default::default() }
}

fn bar(label: &str, f: &[&Fact]) -> AnBar {
    let few = f.len() < TOGETHER;
    AnBar { label: ss(label), value: wr(f) as f32, text: ss(if f.is_empty() { "–".into() } else { pct0(wr(f)) }), sub: ss(if f.is_empty() { tr!("aucune partie", "no games").into() } else { games(f.len()) }), tone: if few { 4 } else { good(wr(f) >= 0.5) }, ..Default::default() }
}

fn most<K: Ord>(it: impl Iterator<Item = K>) -> Option<K> {
    let mut m: BTreeMap<K, usize> = BTreeMap::new();
    it.for_each(|k| *m.entry(k).or_default() += 1);
    m.into_iter().max_by_key(|x| x.1).map(|x| x.0)
}

fn best<K: Ord>(it: impl Iterator<Item = (K, bool)>) -> Option<(K, usize, usize)> {
    let mut m: BTreeMap<K, (usize, usize)> = BTreeMap::new();
    for (k, win) in it {
        let e = m.entry(k).or_default();
        e.0 += win as usize;
        e.1 += 1;
    }
    let score = |w: usize, g: usize| (w as f64 + 5.0) / (g as f64 + 10.0);
    m.into_iter().map(|(k, (w, g))| (k, w, g)).filter(|x| x.2 >= TOGETHER).max_by(|a, b| score(a.1, a.2).total_cmp(&score(b.1, b.2)))
}

fn mates(f: &[Fact], who: &str) -> Vec<Mate> {
    let mut l = played_with(f.iter().filter_map(|x| x.full.as_deref()), who);
    l.retain(|m| m.ally >= TOGETHER);
    l.sort_by(|a, b| b.ally.cmp(&a.ally).then(a.name.cmp(&b.name)));
    l
}

struct Seen<'a> {
    x: &'a Fact,
    with: Vec<(usize, &'a Participant)>,
}

fn seen<'a>(f: &'a [Fact], mates: &[Mate]) -> Vec<Seen<'a>> {
    f.iter()
        .filter_map(|x| {
            let g: &'a Game = x.full.as_deref()?;
            let with: Vec<_> = mates.iter().enumerate().filter_map(|(i, m)| g.find(&m.puuid).filter(|p| p.team_id == x.me.team_id).map(|p| (i, p))).collect();
            (!with.is_empty()).then_some(Seen { x, with })
        })
        .collect()
}

fn sessions(f: &[Fact]) -> impl Iterator<Item = &[Fact]> {
    f.chunk_by(|new, old| new.at - (old.at + old.secs * 1000) < GAP)
}

type Title = (Tr, Tr, fn(&Participant) -> f64);

const TITLES: [Title; 10] = [
    (Tr("Le mur", "The Wall"), Tr("dégâts encaissés", "damage taken"), |p| n(&p.stats, "totalDamageTaken")),
    (Tr("Les yeux de l'équipe", "Eyes of the Team"), Tr("de score de vision", "vision score"), |p| n(&p.stats, "visionScore")),
    (Tr("La puissance de feu", "The Firepower"), Tr("dégâts aux champions", "damage to champions"), |p| n(&p.stats, "totalDamageDealtToChampions")),
    (Tr("La main sur les objectifs", "Objective Handler"), Tr("dégâts aux objectifs", "damage to objectives"), |p| n(&p.stats, "damageDealtToObjectives")),
    (Tr("Le bulldozer", "The Bulldozer"), Tr("dégâts aux tours", "damage to towers"), |p| n(&p.stats, "damageDealtToTurrets")),
    (Tr("Le trait d'union", "The Playmaker"), Tr("assists", "assists"), |p| n(&p.stats, "assists")),
    (Tr("La touche finale", "The Finisher"), Tr("kills", "kills"), |p| n(&p.stats, "kills")),
    (Tr("La moisson", "The Harvester"), Tr("sbires et monstres", "minions and monsters"), |p| cs(&p.stats)),
    (Tr("Le second souffle", "Second Wind"), Tr("points de vie soignés", "HP healed"), |p| n(&p.stats, "totalHeal")),
    (Tr("Le verrou", "The Lockdown"), Tr("secondes de contrôle", "seconds of crowd control"), |p| n(&p.stats, "timeCCingOthers")),
];

fn titles(players: &[Vec<&Participant>]) -> Vec<(&'static str, String)> {
    let mut all: Vec<(f64, usize, usize, f64)> = vec![];
    for (t, title) in TITLES.iter().enumerate() {
        let v: Vec<f64> = players.iter().map(|l| avg(l.iter().map(|p| title.2(p))).unwrap_or(0.0)).collect();
        let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
        all.extend(v.iter().enumerate().filter(|x| *x.1 >= 2.0).map(|(i, x)| (x / mean, t, i, *x)));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut out: Vec<Option<(&'static str, String)>> = vec![None; players.len()];
    let mut used = [false; TITLES.len()];
    for (_, t, i, v) in all {
        if !used[t] && out[i].is_none() {
            used[t] = true;
            out[i] = Some((TITLES[t].0.get(), tf!("{} {} par partie, sur {}", "{} {} per game, over {}", if v < 100.0 { d1(v) } else { fr(v.round() as i64) }, TITLES[t].1, games(players[i].len()))));
        }
    }
    out.into_iter().zip(players).map(|(x, l)| x.unwrap_or_else(|| (tr!("Toujours là", "Always There"), tf!("{} avec la bande", "{} with the squad", games(l.len()))))).collect()
}

pub struct Star {
    pub name: String,
    pub champ: i64,
    pub title: &'static str,
    pub text: String,
}

pub struct Night {
    pub at: i64,
    pub span: i64,
    pub games: usize,
    pub wins: usize,
    pub stars: Vec<Star>,
}

impl Night {
    fn line(&self) -> String {
        tf!("{} en {}", "{} in {}", games(self.games), minutes_text(self.span))
    }

    fn share(&self, d: &DD) -> BandeData {
        BandeData {
            title: ss(if self.wins * 2 >= self.games { tr!("Belle session, la bande", "Great session, squad") } else { tr!("Session avec la bande", "Session with the squad") }),
            result: ss(tf!("{} V - {} D", "{}W - {}L", self.wins, self.games - self.wins)),
            sub: ss(format!("{}, {}", date_long(self.at), self.line())),
            splash: ss(self.stars.first().and_then(|s| d.champs.get(&s.champ)).map(|c| img_splash(&c.id)).unwrap_or_default()),
            players: ms(self.stars.iter().map(|s| BandePlayer { icon: ss(img_champ(d, s.champ)), name: ss(&s.name), title: ss(s.title), text: ss(&s.text) }).collect()),
        }
    }
}

pub fn night(f: &[Fact], who: &str) -> Option<Night> {
    sessions(f).filter(|s| s.len() >= TOGETHER).find_map(|s| {
        let mut l = mates(s, who);
        l.truncate(FRIENDS);
        let seen = seen(s, &l);
        let (last, first) = (seen.first()?.x, seen.last()?.x);
        let me = last.full.as_ref().and_then(|g| g.who(last.me.participant_id)).map(|w| w.game_name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| tr!("Toi", "You").into());
        let mut names = vec![me];
        names.extend(l.iter().map(|m| short(&m.name).to_string()));
        let mut players: Vec<Vec<&Participant>> = vec![seen.iter().map(|x| &x.x.me).collect()];
        players.extend((0..l.len()).map(|i| seen.iter().flat_map(|x| &x.with).filter(|w| w.0 == i).map(|w| w.1).collect()));
        let stars = names.into_iter().zip(&players).zip(titles(&players)).map(|((name, p), (title, text))| Star { name, champ: most(p.iter().map(|x| x.champion_id)).unwrap_or(0), title, text }).collect();
        Some(Night { at: first.at, span: (last.at - first.at) / 1000 + last.secs, games: seen.len(), wins: seen.iter().filter(|x| x.x.win).count(), stars })
    })
}

fn works(seen: &[Seen], mates: &[Mate], d: &DD) -> Vec<AnCard> {
    let made = |tag: &str, title: String, w: usize, g: usize| card(tag, title, tf!("{} de victoires ({w} V - {} D).", "{} win rate ({w}W - {}L).", pct0(w as f64 / g as f64), g - w), tf!("Sur {}{}", "Over {}{}", games(g), if g < MIN_GROUP { tr!(", à confirmer", ", to be confirmed") } else { "" }), "", 3);
    let mut out = vec![];
    if let Some(((a, b), w, g)) = best(seen.iter().flat_map(|s| s.with.iter().enumerate().flat_map(move |(i, a)| s.with[i + 1..].iter().map(move |b| ((a.0, b.0), s.x.win))))) {
        out.push(made(tr!("Meilleur trio", "Best trio"), tf!("Toi, {} et {}", "You, {} and {}", short(&mates[a].name), short(&mates[b].name)), w, g));
    }
    if let Some(((a, b), w, g)) = best(seen.iter().flat_map(|s| s.with.iter().map(move |p| ((s.x.role.as_str(), role_of(p.1)), s.x.win))).filter(|x| !x.0 .0.is_empty() && !x.0 .1.is_empty())) {
        out.push(made(tr!("Vos postes", "Your roles"), tf!("Toi en {}, avec un ami en {}", "You as {}, with a friend as {}", role_name(a), role_name(b)), w, g));
    }
    if let Some(((a, b), w, g)) = best(seen.iter().flat_map(|s| s.with.iter().map(move |p| ((s.x.champ, p.1.champion_id), s.x.win)))) {
        out.push(AnCard { icon: ss(img_champ(d, a)), ..made(tr!("Vos champions", "Your champions"), tf!("{} avec {}", "{} with {}", champ(d, a), champ(d, b)), w, g) });
    }
    let lane: Vec<(&Fact, f64)> = seen.iter().filter_map(|s| s.x.at15.map(|l| (s.x, l.gold))).collect();
    if lane.len() >= TOGETHER {
        let gold = avg(lane.iter().map(|x| x.1)).unwrap_or(0.0);
        let ahead: Vec<&Fact> = lane.iter().filter(|x| x.1 >= 300.0).map(|x| x.0).collect();
        let more = if ahead.len() >= TOGETHER { tf!(" Avec au moins 300 or d'avance : {} de victoires sur {}.", " With at least 300 gold ahead: {} win rate over {}.", pct0(wr(&ahead)), games(ahead.len())) } else { String::new() };
        out.push(card(tr!("À 15 minutes", "At 15 minutes"), tf!("{} or en moyenne", "{} gold on average", signed(gold.round() as i64)), tf!("Ton écart avec ton adversaire direct quand tu joues avec la bande.{more}", "Your lead over your lane opponent when you play with the squad.{more}"), tf!("Sur {}", "Over {}", games(lane.len())), "", if gold >= 0.0 { 1 } else { 0 }));
    }
    out
}

fn members(seen: &[Seen], mates: &[Mate], d: &DD) -> AnTable {
    let rows = mates
        .iter()
        .enumerate()
        .take(30)
        .map(|(i, m)| {
            let l: Vec<(&Fact, &Participant)> = seen.iter().flat_map(|s| s.with.iter().filter(|w| w.0 == i).map(|w| (s.x, w.1))).collect();
            let f: Vec<&Fact> = l.iter().map(|x| x.0).collect();
            let c = most(l.iter().map(|x| x.1.champion_id)).unwrap_or(0);
            let role = most(l.iter().map(|x| role_of(x.1)).filter(|r| !r.is_empty())).unwrap_or("");
            row(vec![txt(short(&m.name)), txt(f.len().to_string()), toned(pct0(wr(&f)), if wr(&f) >= 0.5 { 1 } else { 0 }), txt(vd(&f)), txt(role_name(role)), iconed(champ(d, c), img_champ(d, c)), toned(f.first().map(|x| ago(x.at)).unwrap_or_default(), 4)], format!("profil/{}", m.puuid))
        })
        .collect();
    AnTable {
        title: ss(tr!("Les membres", "Members")),
        note: ss(""),
        cols: ms(vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Ensemble", "Together"), 90.0), col(tr!("Victoires", "Wins"), 90.0), col(tr!("Bilan", "Record"), 110.0), col(tr!("Poste", "Role"), 80.0), col("Champion", 170.0), col(tr!("Vu", "Seen"), 110.0)]),
        rows: ms(rows),
    }
}

pub fn bande(f: &[Fact], who: &str, d: &DD, loading: bool, out: &mut AnData) {
    let mates = mates(f, who);
    let known: Vec<&Fact> = f.iter().filter(|x| x.full.is_some()).collect();
    NIGHT.with(|n| n.replace(None));
    if mates.is_empty() {
        out.text = ss(if loading { tr!("Kairo lit tes parties…", "Kairo is reading your games…").into() } else { tf!("Un ami entre dans la bande après {TOGETHER} parties dans ton équipe. Personne pour l'instant, sur {} en détail.", "A friend joins the squad after {TOGETHER} games on your team. Nobody yet, out of {} read in detail.", if known.len() > 1 { tf!("{} parties lues", "{} games read", known.len()) } else { tf!("{} partie lue", "{} game read", known.len()) }) });
        return;
    }
    let seen = seen(f, &mates);
    let group: Vec<&Fact> = seen.iter().map(|s| s.x).collect();
    let alone: Vec<&Fact> = known.iter().filter(|x| !group.iter().any(|g| g.id == x.id)).copied().collect();
    out.tiles = ms(vec![
        stat(mates.len().to_string(), if mates.len() > 1 { tr!("amis dans la bande", "friends in the squad") } else { tr!("ami dans la bande", "friend in the squad") }, 3),
        stat(group.len().to_string(), if group.len() > 1 { tr!("parties ensemble", "games together") } else { tr!("partie ensemble", "game together") }, 0),
        stat(pct0(wr(&group)), tf!("de victoires ({})", "win rate ({})", vd(&group)), good(wr(&group) >= 0.5)),
        stat(minutes_text(secs(&group)), tr!("de jeu ensemble", "played together"), 0),
    ]);
    out.cards = ms(works(&seen, &mates, d));
    let size = |a: usize, b: usize| -> Vec<&Fact> { seen.iter().filter(|s| (a..=b).contains(&s.with.len())).map(|s| s.x).collect() };
    out.blocks = ms(vec![
        AnBlock { title: ss(tr!("Avec ou sans la bande", "With or without the squad")), note: ss(tr!("Tes victoires", "Your wins")), bars: ms(vec![bar(tr!("Avec la bande", "With the squad"), &group), bar(tr!("Sans la bande", "Without the squad"), &alone)]) },
        AnBlock { title: ss(tr!("Selon le nombre d'amis", "By number of friends")), note: ss(tr!("Amis présents dans ton équipe", "Friends on your team")), bars: ms(vec![bar(tr!("Avec 1 ami", "With 1 friend"), &size(1, 1)), bar(tr!("Avec 2 amis", "With 2 friends"), &size(2, 2)), bar(tr!("Avec 3 amis ou plus", "With 3 friends or more"), &size(3, 9))]) },
    ]);
    out.tables = ms(vec![members(&seen, &mates, d)]);
    if let Some(n) = night(f, who) {
        out.more_title = ss(tf!("Fin de soirée : votre session du {}", "End of the night: your session on {}", date_long(n.at)));
        out.more_text = ss(tf!("{}, {} V - {} D. Un titre par joueur, tiré de ses propres chiffres.", "{}, {}W - {}L. One title per player, based on their own numbers.", n.line(), n.wins, n.games - n.wins));
        out.more = ms(n.stars.iter().map(|s| AnCard { icon: ss(img_champ(d, s.champ)), ..card(&s.name, s.title, format!("{}.", s.text), "", "", 3) }).collect());
        out.share = true;
        let data = n.share(d);
        crate::images::img(&data.splash);
        NIGHT.with(|x| x.replace(Some((n.at, data))));
    }
}

pub const QUESTIONS: [(Tr, Tr); 12] = [
    (Tr("Pourquoi je perds en ce moment ?", "Why am I losing right now?"), Tr("défaite perdre lose série mauvaise habitude", "loss losing lose streak bad habit")),
    (Tr("Quel champion jouer en classée ?", "Which champion should I play in ranked?"), Tr("personnage pick ranked choisir pool main", "character pick ranked choose pool main")),
    (Tr("À quelle heure je joue le mieux ?", "What time do I play best?"), Tr("moment horaire matin soir nuit journée", "moment time morning evening night day")),
    (Tr("Est-ce que je meurs trop ?", "Do I die too much?"), Tr("mort mourir death survie kda", "death die dying survival kda")),
    (Tr("Est-ce que je farme assez ?", "Do I farm enough?"), Tr("cs farm sbires minions or gold", "cs farm minions gold")),
    (Tr("Est-ce que je pose assez de vision ?", "Do I place enough vision?"), Tr("ward balise pink carte vue", "ward pink control map vision")),
    (Tr("Je continue après deux défaites ?", "Do I keep going after two losses?"), Tr("tilt arrêter pause mental énervé rage perdre", "tilt stop break mental rage lose")),
    (Tr("Combien de parties d'affilée je peux jouer ?", "How many games in a row can I play?"), Tr("session fatigue longtemps enchaîner arrêter", "session tired long streak stop")),
    (Tr("Quel est mon meilleur poste ?", "What is my best role?"), Tr("rôle lane voie top jungle mid adc support", "role lane position top jungle mid adc support")),
    (Tr("Quel champion adverse me gêne le plus ?", "Which enemy champion bothers me most?"), Tr("contre counter matchup adversaire ennemi bannir ban duel", "against counter matchup opponent enemy ban duel")),
    (Tr("Est-ce que je sais garder mon avance ?", "Can I hold a lead?"), Tr("gagner convertir mener or 15 minutes", "win convert lead gold 15 minutes")),
    (Tr("Est-ce que je progresse ?", "Am I improving?"), Tr("progression amélioration évolution mieux niveau stagner", "progress improvement better level stuck")),
];

const SMALL: [&str; 19] = ["est", "que", "les", "des", "une", "mon", "mes", "moi", "pour", "avec", "dans", "sur", "quel", "quelle", "quels", "quelles", "suis", "fait", "faire"];

pub fn find(q: &str) -> Vec<usize> {
    let words = |s: &str| -> Vec<String> { fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() };
    let mut asked = words(q);
    asked.retain(|w| w.len() >= 2 && !SMALL.contains(&w.as_str()));
    asked.sort();
    asked.dedup();
    let mut out: Vec<(usize, usize)> = QUESTIONS
        .iter()
        .enumerate()
        .map(|(i, (a, b))| {
            let known = words(&format!("{a} {b}"));
            let hits = asked.iter().filter(|w| known.iter().any(|k| k == *w || (w.len() >= 3 && k.starts_with(w.as_str())) || (k.len() >= 4 && w.starts_with(k.as_str())))).count();
            (hits, i)
        })
        .filter(|x| x.0 > 0)
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|x| x.1).collect()
}

fn few(q: &str, need: &str, have: usize) -> AnCard {
    card(tr!("Pas assez de parties", "Not enough games"), q, tf!("Il me faut {need}.", "I need {need}."), tf!("Pour l'instant : {}", "So far: {}", games(have)), "", 4)
}

fn versus(q: &str, a: (&str, Vec<&Fact>), b: (&str, Vec<&Fact>), bad: (&str, &str), fine: (&str, &str)) -> AnCard {
    if a.1.len() < MIN_GROUP || b.1.len() < MIN_GROUP {
        return few(q, &tf!("au moins {MIN_GROUP} parties de chaque côté pour comparer", "at least {MIN_GROUP} games on each side to compare"), a.1.len().min(b.1.len()));
    }
    let gap = wr(&a.1) - wr(&b.1);
    let (tag, todo, tone) = if gap <= -0.1 { (bad.0, bad.1, 2) } else { (fine.0, fine.1, 1) };
    card(tag, q, tf!("{} : {} de victoires sur {}. {} : {} sur {}.", "{}: {} win rate over {}. {}: {} over {}.", a.0, pct0(wr(&a.1)), games(a.1.len()), b.0, pct0(wr(&b.1)), games(b.1.len())), tf!("Calculé sur {}", "Based on {}", games(a.1.len() + b.1.len())), todo, tone)
}

fn groups<'a, K: Ord>(f: impl Iterator<Item = &'a Fact>, key: impl Fn(&'a Fact) -> Option<K>, min: usize) -> Vec<(K, Vec<&'a Fact>)> {
    let mut m: BTreeMap<K, Vec<&'a Fact>> = BTreeMap::new();
    for x in f {
        if let Some(k) = key(x) {
            m.entry(k).or_default().push(x);
        }
    }
    let score = |l: &[&Fact]| (wins(l) as f64 + 5.0) / (l.len() as f64 + 10.0);
    let mut v: Vec<_> = m.into_iter().filter(|x| x.1.len() >= min).collect();
    v.sort_by(|a, b| score(&b.1).total_cmp(&score(&a.1)));
    v
}

fn slot(x: &Fact) -> &'static str {
    match bilan::hour(x.at) {
        5..=11 => tr!("le matin", "in the morning"),
        12..=17 => tr!("l'après-midi", "in the afternoon"),
        18..=22 => tr!("en soirée", "in the evening"),
        _ => tr!("la nuit, après 23 h", "at night, after 11 pm"),
    }
}

pub fn answer(i: usize, f: &[Fact], d: &DD) -> AnCard {
    let Some((q, _)) = QUESTIONS.get(i) else { return AnCard::default() };
    let last: Vec<&Fact> = f.iter().take(20).collect();
    let sure = |n: usize| tf!("Calculé sur {}", "Based on {}", games(n));
    let level = |v: f64, ok: f64, high: f64| if v >= high { (tr!("Bon", "Good"), 1) } else if v >= ok { (tr!("Correct", "Fair"), 0) } else { (tr!("À améliorer", "Needs work"), 2) };
    let split = |test: &dyn Fn(&[Fact], usize) -> Option<bool>| -> (Vec<&Fact>, Vec<&Fact>) {
        let (mut a, mut b) = (vec![], vec![]);
        for s in sessions(f) {
            for (k, x) in s.iter().enumerate() {
                match test(s, k) {
                    Some(true) => a.push(x),
                    Some(false) => b.push(x),
                    None => {}
                }
            }
        }
        (a, b)
    };
    if last.len() < MIN_GROUP {
        return few(q, &tf!("au moins {MIN_GROUP} parties", "at least {MIN_GROUP} games"), last.len());
    }
    match i {
        0 => {
            let head = tf!("Tes {} dernières parties : {}, soit {} de victoires.", "Your last {} games: {}, or {} wins.", last.len(), vd(&last), pct0(wr(&last)));
            match bilan::patterns(f).into_iter().find(|p| p.gap() < 0.0) {
                Some(p) => {
                    let r = |x: (usize, usize)| tf!("{} sur {}", "{} over {}", pct0(x.0 as f64 / x.1.max(1) as f64), games(x.1));
                    card(p.trust(), q, tf!("{head} Ce qui te coûte le plus : « {} ». Victoires avec : {}. Sans : {}.", "{head} What costs you most: \"{}\". Win rate with it: {}. Without: {}.", p.title, r(p.with), r(p.without)), sure(f.len()), p.advice, 2)
                }
                None => card(tr!("Rien de net", "Nothing clear"), q, tf!("{head} Aucune habitude ne ressort : il faut {MIN_GROUP} parties avec, {MIN_GROUP} sans, et 10 points d'écart.", "{head} No habit stands out: it takes {MIN_GROUP} games with, {MIN_GROUP} without, and a 10-point gap."), sure(f.len()), "", 0),
            }
        }
        1 => {
            let ranked: Vec<&Fact> = f.iter().filter(|x| matches!(x.queue, 420 | 440)).collect();
            let l = groups(ranked.iter().copied(), |x| Some(x.champ), TOGETHER);
            let Some((c, g)) = l.first() else { return few(q, &tf!("au moins {TOGETHER} parties en classée avec un même champion", "at least {TOGETHER} ranked games on the same champion"), ranked.len()) };
            let next = l.get(1).map(|(c, g)| tf!(" Ensuite : {}, {} sur {}.", " Next: {}, {} over {}.", champ(d, *c), pct0(wr(g)), games(g.len()))).unwrap_or_default();
            let mut k = card(if g.len() < 10 { tr!("À confirmer", "To be confirmed") } else if wr(g) >= 0.5 { tr!("Bon choix", "Good choice") } else { tr!("Ton choix le plus sûr", "Your safest pick") }, q, tf!("{} : {} de victoires sur {} en classée.{next}", "{}: {} win rate over {} in ranked.{next}", champ(d, *c), pct0(wr(g)), games(g.len())), sure(ranked.len()), "", 3);
            k.icon = ss(img_champ(d, *c));
            k
        }
        2 => {
            let l = groups(f.iter(), |x| Some(slot(x)), MIN_GROUP);
            let (Some(a), Some(b)) = (l.first(), l.last().filter(|_| l.len() > 1)) else { return few(q, &tf!("au moins {MIN_GROUP} parties sur deux moments différents de la journée", "at least {MIN_GROUP} games at two different times of day"), f.len()) };
            let clear = wr(&a.1) - wr(&b.1) >= 0.1;
            card(if clear { tr!("Écart net", "Clear gap") } else { tr!("Peu d'écart", "Small gap") }, q, tf!("Ton meilleur moment : {}, {} de victoires sur {}. Le moins bon : {}, {} sur {}.", "Your best time: {}, {} win rate over {}. Your worst: {}, {} over {}.", a.0, pct0(wr(&a.1)), games(a.1.len()), b.0, pct0(wr(&b.1)), games(b.1.len())), sure(l.iter().map(|x| x.1.len()).sum()), "", if clear { 3 } else { 0 })
        }
        3 => {
            let deaths = |w: Option<bool>| avg(last.iter().filter(|x| w.is_none_or(|w| x.win == w)).map(|x| x.stat("deaths")));
            let m = deaths(None).unwrap_or(0.0);
            let part = |l: &str, v: Option<f64>| v.map(|v| tf!(" {} dans tes {l}.", " {} in your {l}.", d1(v))).unwrap_or_default();
            let (tag, tone) = if m > 7.0 { (tr!("Oui, un peu trop", "Yes, a bit too much"), 2) } else if m > 5.0 { (tr!("Correct", "Fair"), 0) } else { (tr!("Non, c'est bien", "No, you're fine"), 1) };
            card(tag, q, tf!("{} par partie en moyenne.{}{}", "{} per game on average.{}{}", d1(m), part(tr!("victoires", "wins"), deaths(Some(true))), part(tr!("défaites", "losses"), deaths(Some(false)))), sure(last.len()), if m > 5.0 { tr!("Recule quand deux adversaires manquent sur la carte.", "Back off when two enemies are missing from the map.") } else { "" }, tone)
        }
        4 => {
            let l: Vec<&Fact> = f.iter().filter(|x| x.role != "utility").take(20).collect();
            if l.len() < MIN_GROUP {
                return few(q, &tf!("au moins {MIN_GROUP} parties hors support", "at least {MIN_GROUP} non-support games"), l.len());
            }
            let v = avg(l.iter().map(|x| x.cs_min())).unwrap_or(0.0);
            let (tag, tone) = level(v, 6.0, 7.0);
            card(tag, q, tf!("{} CS par minute en moyenne, hors support. Repère : 7 par minute.", "{} CS per minute on average, excluding support. Benchmark: 7 per minute.", d1(v)), sure(l.len()), if v < 7.0 { tr!("Récupère une vague entre deux objectifs avant de rejoindre un combat.", "Grab a wave between two objectives before joining a fight.") } else { "" }, tone)
        }
        5 => {
            let l: Vec<f64> = f.iter().filter_map(|x| x.vision_min()).take(20).collect();
            if l.len() < MIN_GROUP {
                return few(q, &tf!("au moins {MIN_GROUP} parties où le score de vision est connu", "at least {MIN_GROUP} games with a known vision score"), l.len());
            }
            let v = avg(l.iter().copied()).unwrap_or(0.0);
            let (tag, tone) = level(v, 0.7, 1.0);
            card(tag, q, tf!("{} de vision par minute en moyenne. Repère : 1 par minute.", "{} vision per minute on average. Benchmark: 1 per minute.", d2(v)), sure(l.len()), if v < 1.0 { tr!("Achète une balise de contrôle à chaque retour à la base.", "Buy a control ward every time you recall.") } else { "" }, tone)
        }
        6 => {
            let (a, b) = split(&|s, k| Some(k + 2 < s.len() && !s[k + 1].win && !s[k + 2].win));
            versus(q, (tr!("Juste après deux défaites de suite", "Right after two losses in a row"), a), (tr!("Le reste du temps", "The rest of the time"), b), (tr!("Mieux vaut t'arrêter", "Better stop there"), tr!("Fais une pause d'une heure après deux défaites.", "Take an hour off after two losses.")), (tr!("Tu peux continuer", "You can keep going"), ""))
        }
        7 => {
            let (a, b) = split(&|s, k| Some(s.len() - k >= 4));
            versus(q, (tr!("À partir de la quatrième partie d'une session", "From the fourth game of a session"), a), (tr!("Les trois premières", "The first three"), b), (tr!("Trois, pas plus", "Three, no more"), tr!("Arrête-toi à trois parties d'affilée.", "Stop at three games in a row.")), (tr!("Plus de trois te va bien", "More than three suits you fine"), ""))
        }
        8 => {
            let l = groups(f.iter().filter(|x| !x.role.is_empty()), |x| Some(x.role.as_str()), MIN_GROUP);
            let Some((r, g)) = l.first() else { return few(q, &tf!("au moins {MIN_GROUP} parties à un même poste", "at least {MIN_GROUP} games in the same role"), f.len()) };
            let next = l.get(1).map(|(r, g)| tf!(" Ensuite : {}, {} sur {}.", " Next: {}, {} over {}.", role_name(r), pct0(wr(g)), games(g.len()))).unwrap_or_default();
            card(role_name(r), q, tf!("{} : {} de victoires sur {}.{next}", "{}: {} win rate over {}.{next}", role_name(r), pct0(wr(g)), games(g.len())), sure(l.iter().map(|x| x.1.len()).sum()), "", 3)
        }
        9 => {
            let known = f.iter().filter(|x| x.opp.is_some()).count();
            let l = groups(f.iter(), |x| x.opp.as_ref().map(|o| o.champion_id), TOGETHER);
            let Some((c, g)) = l.last() else { return few(q, &tf!("au moins {TOGETHER} parties contre un même champion", "at least {TOGETHER} games against the same champion"), known) };
            if wr(g) >= 0.5 {
                return card(tr!("Aucun", "None"), q, tf!("Parmi les champions croisés au moins {TOGETHER} fois en face de toi, aucun ne passe devant toi.", "Among the champions you faced at least {TOGETHER} times, none has the edge on you."), sure(known), "", 1);
            }
            let mut k = card(if g.len() < 10 { tr!("À confirmer", "To be confirmed") } else { tr!("Duel difficile", "Hard matchup") }, q, tf!("{} : {} de victoires sur {} en face de toi.", "{}: {} win rate over {} facing you.", champ(d, *c), pct0(wr(g)), games(g.len())), sure(known), tr!("Regarde ce duel dans la page Matchups avant de le jouer.", "Check this matchup on the Matchups page before playing it."), 2);
            k.icon = ss(img_champ(d, *c));
            k
        }
        10 => {
            let l: Vec<&Fact> = f.iter().filter(|x| x.at15.is_some_and(|a| a.gold >= 300.0)).collect();
            if l.len() < MIN_GROUP {
                return few(q, &tf!("au moins {MIN_GROUP} parties avec 300 or d'avance à 15 minutes", "at least {MIN_GROUP} games with a 300 gold lead at 15 minutes"), l.len());
            }
            let fine = wr(&l) >= 0.65;
            card(if fine { tr!("Oui", "Yes") } else { tr!("À travailler", "Needs work") }, q, tf!("Avec au moins 300 or d'avance sur ton adversaire à 15 minutes, tu gagnes {} du temps ({}). Repère : 65%.", "With at least a 300 gold lead over your opponent at 15 minutes, you win {} of the time ({}). Benchmark: 65%.", pct0(wr(&l)), vd(&l)), sure(l.len()), if fine { "" } else { tr!("Transforme ton avance en tour, puis aide une autre voie.", "Turn your lead into a tower, then help another lane.") }, good(fine))
        }
        _ => {
            let half = (f.len() / 2).min(20);
            if half < MIN_GROUP {
                return few(q, &tf!("au moins {} parties", "at least {} games", MIN_GROUP * 2), f.len());
            }
            let (now, old): (Vec<&Fact>, Vec<&Fact>) = (f[..half].iter().collect(), f[half..half * 2].iter().collect());
            let gap = wr(&now) - wr(&old);
            let note = |l: &[&Fact]| avg(l.iter().filter_map(|x| x.note.map(|n| n as f64)));
            let notes = note(&now).zip(note(&old)).map(|(a, b)| tf!(" Note moyenne : {}, contre {} avant.", " Average grade: {}, vs {} before.", a.round(), b.round())).unwrap_or_default();
            let (tag, tone) = if gap >= 0.1 { (tr!("Oui, en hausse", "Yes, going up"), 1) } else if gap <= -0.1 { (tr!("En baisse pour l'instant", "Going down for now"), 2) } else { ("Stable", 0) };
            card(tag, q, tf!("Tes {half} dernières parties : {} de victoires. Les {half} d'avant : {}.{notes}", "Your last {half} games: {} win rate. The {half} before: {}.{notes}", pct0(wr(&now)), pct0(wr(&old))), sure(half * 2), "", tone)
        }
    }
}

pub fn coach(f: &[Fact], d: &DD, out: &mut AnData) {
    let (query, pick) = ASK.with(|x| x.borrow().clone());
    out.ask_box = true;
    out.asks_title = ss(tr!("Pose une question", "Ask a question"));
    let mut cards: Vec<AnCard> = pick.map(|i| answer(i, f, d)).into_iter().collect();
    if !query.trim().is_empty() {
        let hits = find(&query);
        cards = if hits.is_empty() {
            vec![card(tr!("Rien trouvé", "Nothing found"), tr!("Aucune question ne correspond", "No question matches"), tr!("Essaie un mot comme mort, champion ou heure.", "Try a word like death, champion or time."), "", "", 4)]
        } else {
            hits.into_iter().take(3).map(|i| answer(i, f, d)).collect()
        };
    }
    out.cards = ms(cards);
    out.asks = ms(QUESTIONS.iter().enumerate().map(|(i, q)| AnCard { title: ss(q.0), key: ss(format!("ask-pick:{i}")), tone: if pick == Some(i) { 3 } else { 0 }, ..Default::default() }).collect());
}

fn save(b: &slint::SharedPixelBuffer<slint::Rgba8Pixel>, at: i64) -> Result<String, String> {
    let dir = std::env::var("KAIRO_SNAP").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::var("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Pictures"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let day = chrono::DateTime::from_timestamp_millis(at).unwrap_or_default().with_timezone(&chrono::Local).format("%Y-%m-%d %Hh%M");
    image::save_buffer(dir.join(tf!("Kairo La bande {day}.png", "Kairo Squad {day}.png")), b.as_bytes(), b.width(), b.height(), image::ColorType::Rgba8).map(|_| tf!("Image enregistrée dans {}", "Image saved to {}", dir.display())).map_err(|e| e.to_string())
}

fn share(a: &mut App, to_file: bool) {
    use slint::winit_030::{winit, WinitWindowAccessor};
    use slint::ComponentHandle;
    let Some((at, data)) = NIGHT.with(|n| n.borrow().clone()) else { return };
    let win = match crate::BandeShareWindow::new() {
        Ok(w) => w,
        Err(e) => return a.toast(tf!("Image impossible : {e}", "Image failed: {e}")),
    };
    win.global::<crate::Api>().on_img(|u, _| crate::images::img(&u));
    win.set_b(data);
    crate::OVERLAY_NEXT.store(true, std::sync::atomic::Ordering::SeqCst);
    win.window().set_position(slint::PhysicalPosition::new(-20000, -20000));
    let _ = win.show();
    crate::OVERLAY_NEXT.store(false, std::sync::atomic::Ordering::SeqCst);
    win.window().with_winit_window(|w: &winit::window::Window| w.set_cursor_hittest(false).ok());
    a.toast(tr!("Préparation de l'image…", "Preparing the image…"));
    let keep = RefCell::new(Some(win));
    slint::Timer::single_shot(std::time::Duration::from_millis(900), move || {
        let Some(win) = keep.borrow_mut().take() else { return };
        win.global::<crate::Api>().set_rev(1);
        let shot = win.window().take_snapshot().map_err(|e| e.to_string());
        let _ = win.hide();
        with_app(|a| {
            let done = shot.and_then(|b| if to_file { save(&b, at) } else { crate::page_profile::copy_rgba(b.width() as usize, b.height() as usize, b.as_bytes()).map(|_| tr!("Image copiée, colle-la sur Discord", "Image copied, paste it on Discord").into()) });
            a.toast(done.unwrap_or_else(|e| tf!("Image impossible : {e}", "Image failed: {e}")));
        });
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "bande-copy" || key == "bande-save" {
        share(a, key == "bande-save");
        return true;
    }
    if let Some(q) = key.strip_prefix("ask:") {
        ASK.with(|x| x.borrow_mut().0 = q.chars().take(ASK_MAX).collect());
    } else if let Some(i) = key.strip_prefix("ask-pick:").and_then(|x| x.parse::<usize>().ok()) {
        ASK.with(|x| {
            let mut x = x.borrow_mut();
            x.1 = (x.1 != Some(i)).then_some(i);
        });
    } else {
        return false;
    }
    crate::analyses::render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Arc;

    const HOUR: i64 = 3_600_000;

    fn game(i: i64, at: i64, win: bool, allies: &[&str]) -> Fact {
        let mut players = vec![json!({"participantId": 1, "teamId": 100, "championId": 1, "stats": {"win": win, "deaths": 4, "totalDamageTaken": 10000, "visionScore": 60, "kills": 3}})];
        let mut ids = vec![json!({"participantId": 1, "player": {"puuid": "moi", "gameName": "Moi"}})];
        for (k, a) in allies.iter().enumerate() {
            let id = k + 2;
            players.push(json!({"participantId": id, "teamId": 100, "championId": id, "stats": {"win": win, "totalDamageTaken": 40000, "visionScore": 20, "kills": 3}}));
            ids.push(json!({"participantId": id, "player": {"puuid": a, "gameName": a}}));
        }
        let g: Game = serde_json::from_value(json!({"gameId": i, "gameCreation": at, "gameDuration": 1800, "mapId": 11, "participants": players, "participantIdentities": ids})).unwrap();
        bilan::fact(&g, "moi", Some(Arc::new(g.clone())), &[])
    }

    #[test]
    fn night_is_the_last_session_with_friends() {
        let t = 1_700_000_000_000;
        let f = vec![game(9, t + 48 * HOUR, true, &["x"]), game(3, t + 2 * HOUR, true, &["ami", "x"]), game(2, t + HOUR, false, &["ami"]), game(1, t, true, &["ami"])];
        let n = night(&f, "moi").unwrap();
        assert_eq!((n.at, n.games, n.wins, n.span), (t, 3, 2, 9000));
        assert_eq!(n.stars.iter().map(|s| (s.name.as_str(), s.title)).collect::<Vec<_>>(), vec![("Moi", "Les yeux de l'équipe"), ("ami", "Le mur")]);
        assert!(n.stars[1].text.ends_with("sur 3 parties"));
        assert!(night(&f[1..3], "moi").is_none());
        assert_eq!(mates(&f, "moi").iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["ami"]);
    }

    #[test]
    fn best_trio_needs_three_games() {
        let f: Vec<Fact> = (0..4).map(|i| game(i, i * HOUR, i > 0, &["a", "b"])).collect();
        let m = mates(&f, "moi");
        let cards = works(&seen(&f, &m), &m, &DD::default());
        assert_eq!((cards[0].title.as_str(), cards[0].text.as_str()), ("Toi, a et b", "75% de victoires (3 V - 1 D)."));
        assert!(works(&seen(&f[..2], &m), &m, &DD::default()).is_empty());
    }

    #[test]
    fn questions_are_found_without_accents() {
        assert_eq!(find("MOURIR"), vec![3]);
        assert_eq!(find("à quelle heure ?")[0], 2);
        assert_eq!(find("champions classee")[0], 1);
        assert!(find("banane").is_empty() && find("").is_empty());
        for (i, q) in QUESTIONS.iter().enumerate() {
            assert_eq!(find(q.0.get())[0], i, "{}", q.0);
        }
    }

    #[test]
    fn answers_give_the_number_of_games() {
        let f: Vec<Fact> = (0..12).map(|i| game(i, (100 - i) * 24 * HOUR, i < 6, &[])).collect();
        let d = DD::default();
        assert_eq!(answer(3, &f, &d).text, "4,0 par partie en moyenne. 4,0 dans tes victoires. 4,0 dans tes défaites.");
        assert_eq!(answer(11, &f, &d).tag, "Oui, en hausse");
        for i in 0..QUESTIONS.len() {
            assert!(answer(i, &f, &d).proof.contains("partie"), "{i}");
            assert_eq!(answer(i, &f[..2], &d).tag, "Pas assez de parties");
        }
    }
}
