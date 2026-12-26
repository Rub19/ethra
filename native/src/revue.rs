use crate::echiquier::{cells, search, square, why, Move, Pos, MATE, START};
use crate::{ms, ss, App, RevErr, RevPly, ReviewData};
use serde_json::Value;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const SAVED: &str = "rw-echecs-revue";
const TOP: i32 = 1000;
static GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct Review {
    game: Value,
    list: Vec<Pos>,
    moves: Vec<Move>,
    best: Vec<Option<(Option<Move>, i32)>>,
    at: usize,
}

thread_local! {
    static GAMES: RefCell<Vec<Value>> = const { RefCell::new(vec![]) };
    static NOW: RefCell<Review> = RefCell::new(Review::default());
}

pub fn keep(games: &[&Value]) {
    GAMES.with(|g| *g.borrow_mut() = games.iter().map(|x| (*x).clone()).collect());
}

pub fn route(g: &Value) -> String {
    match (g["at"].as_i64(), g["moves"].as_str()) {
        (Some(at), Some(m)) if m.contains(' ') => format!("e-revue/{at}"),
        _ => String::new(),
    }
}

pub fn clean(pgn: &str) -> String {
    let body = pgn.rsplit_once("]\n\n").map_or(pgn, |x| x.1);
    let (mut out, mut deep) = (String::new(), 0);
    for c in body.chars() {
        match c {
            '{' | '(' => deep += 1,
            '}' | ')' => deep -= 1,
            _ if deep <= 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().filter(|t| !t.starts_with(|c: char| c.is_ascii_digit() || c == '$' || c == '*')).collect::<Vec<_>>().join(" ")
}

const LETTERS: &str = "PNBRQK";

pub fn read(p: &Pos, word: &str) -> Option<Move> {
    let w = word.trim_end_matches(['+', '#', '!', '?']);
    let legal = p.legal();
    let king = legal.iter().filter(|m| p.b[m.from as usize].abs() == 6);
    match w {
        "O-O" | "0-0" => return king.into_iter().find(|m| m.to == m.from + 2).copied(),
        "O-O-O" | "0-0-0" => return king.into_iter().find(|m| m.to + 2 == m.from).copied(),
        _ => {}
    }
    let (w, promo) = w.split_once('=').map_or((w, 0), |(a, b)| (a, b.chars().next().and_then(|c| LETTERS.find(c)).map_or(0, |i| i as i8 + 1)));
    let kind = w.chars().next().and_then(|c| LETTERS.find(c));
    let rest: String = w.chars().skip(usize::from(kind.is_some())).filter(|c| *c != 'x').collect();
    if !rest.is_ascii() || rest.len() < 2 {
        return None;
    }
    let (hint, to) = rest.split_at(rest.len() - 2);
    let kind = kind.map_or(1, |i| i as i8 + 1);
    let mut fit = legal.into_iter().filter(|m| p.b[m.from as usize].abs() == kind && m.promo == promo && square(m.to) == to && hint.chars().all(|c| square(m.from).contains(c)));
    let one = fit.next()?;
    fit.next().is_none().then_some(one)
}

fn write(p: &Pos, m: Move) -> String {
    let kind = p.b[m.from as usize].abs();
    let n = p.play(m);
    let end = if !n.check() { "" } else if n.legal().is_empty() { "#" } else { "+" };
    if kind == 6 && m.from.abs_diff(m.to) == 2 {
        return format!("{}{end}", if m.to > m.from { "O-O" } else { "O-O-O" });
    }
    let from = square(m.from);
    let take = if p.b[m.to as usize] != 0 || (kind == 1 && m.from % 8 != m.to % 8) { "x" } else { "" };
    let letter = |k: i8| letters(&LETTERS[k as usize - 1..k as usize]);
    let twins: Vec<Move> = p.legal().into_iter().filter(|x| x.to == m.to && x.from != m.from && p.b[x.from as usize].abs() == kind).collect();
    let hint = if kind == 1 {
        if take.is_empty() { "" } else { &from[..1] }
    } else if twins.is_empty() {
        ""
    } else if twins.iter().all(|x| x.from % 8 != m.from % 8) {
        &from[..1]
    } else if twins.iter().all(|x| x.from / 8 != m.from / 8) {
        &from[1..]
    } else {
        &from
    };
    let promo = if m.promo > 0 { format!("={}", letter(m.promo)) } else { String::new() };
    format!("{}{hint}{take}{}{promo}{end}", if kind == 1 { String::new() } else { letter(kind) }, square(m.to))
}

fn letters(s: &str) -> String {
    if crate::lang::en() {
        return s.to_string();
    }
    s.chars().map(|c| match c { 'N' => 'C', 'B' => 'F', 'R' => 'T', 'Q' => 'D', 'K' => 'R', c => c }).collect()
}

impl Review {
    fn new(game: Value) -> Self {
        let mut list: Vec<Pos> = Pos::read(START).into_iter().collect();
        let mut moves = vec![];
        for w in game["moves"].as_str().unwrap_or_default().split_whitespace() {
            let p = &list[list.len() - 1];
            let Some(m) = read(p, w) else { break };
            let n = p.play(m);
            list.push(n);
            moves.push(m);
        }
        Review { game, best: vec![None; list.len()], list, moves, at: 0 }
    }

    fn white(&self) -> bool {
        self.game["white"] != false
    }

    fn done(&self) -> usize {
        self.best.iter().flatten().count()
    }

    fn value(&self, i: usize) -> Option<i32> {
        let v = (*self.best.get(i)?)?.1.clamp(-TOP, TOP);
        Some(if self.list[i].white { v } else { -v })
    }

    fn loss(&self, i: usize) -> Option<i32> {
        let (best, _) = (*self.best.get(i)?)?;
        let (a, b) = (self.value(i)?, self.value(i + 1)?);
        if best == self.moves.get(i).copied() {
            return Some(0);
        }
        Some(if self.list[i].white { a - b } else { b - a }.max(0))
    }

    fn mine(&self, i: usize) -> bool {
        self.list[i].white == self.white()
    }

    fn errors(&self) -> Vec<usize> {
        let mut l: Vec<(i32, usize)> = (0..self.moves.len()).filter(|i| self.mine(*i)).filter_map(|i| Some((self.loss(i)?, i))).filter(|x| x.0 > 150).collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.0));
        let mut l: Vec<usize> = l.into_iter().take(6).map(|x| x.1).collect();
        l.sort_unstable();
        l
    }

    fn name(&self, i: usize) -> String {
        format!("{}{} {}", i / 2 + 1, if self.list[i].white { "." } else { "…" }, write(&self.list[i], self.moves[i]))
    }

    fn go(&mut self, key: &str, arg: &str) {
        let end = self.moves.len();
        self.at = match key {
            "debut" => 0,
            "fin" => end,
            "avant" => self.at.saturating_sub(1),
            "apres" => (self.at + 1).min(end),
            "erreur" => {
                let l = self.errors();
                l.iter().map(|i| i + 1).find(|i| *i > self.at).or(l.first().map(|i| i + 1)).unwrap_or(self.at)
            }
            _ => arg.parse().unwrap_or(self.at).min(end),
        };
    }

    fn view(&self) -> ReviewData {
        let g = &self.game;
        let text = |k: &str| g[k].as_str().unwrap_or_default();
        let mut out = ReviewData { title: ss(tf!("Contre {}", "Against {}", g["foe"].as_str().unwrap_or(tr!("un anonyme", "an anonymous player")))), ..Default::default() };
        if self.moves.is_empty() {
            out.error = ss(tr!("Partie introuvable. Ouvre-la depuis Mes stats.", "Game not found. Open it from My stats."));
            return out;
        }
        let score = match g["result"].as_i64() { Some(1) => tr!("Victoire", "Victory"), Some(2) => tr!("Défaite", "Defeat"), _ => tr!("Nulle", "Draw") };
        let side = if self.white() { tr!("avec les blancs", "as white") } else { tr!("avec les noirs", "as black") };
        out.sub = ss([format!("{score} {side}"), text("opening").to_string()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "));
        let (i, n) = (self.at, self.moves.len());
        let p = &self.list[i];
        let last = i.checked_sub(1);
        let hint = last.filter(|k| self.loss(*k).is_some_and(|l| l > 50)).and_then(|k| Some((k, self.best[k]?.0?, self.best[k]?.1)));
        out.cells = ms(cells(p, !self.white(), None, &[], last.map(|k| self.moves[k]).as_ref(), hint.map(|h| h.1).as_ref()));
        out.at = i as i32;
        out.count = n as i32;
        out.step = ss(format!("{i} / {n}"));
        out.played = ss(last.map(|k| self.name(k)).unwrap_or_else(|| tr!("Position de départ", "Starting position").into()));
        if let Some((k, l)) = last.and_then(|k| Some((k, self.loss(k)?))) {
            let own = self.mine(k);
            (out.verdict, out.tone) = match l {
                0..=50 => (ss(if own { tr!("Bon coup.", "Good move.") } else { tr!("Bon coup de ton adversaire.", "Good move by your opponent.") }), if own { 1 } else { 0 }),
                51..=150 => (ss(if own { tr!("Coup moyen.", "So-so move.") } else { tr!("Coup moyen de ton adversaire.", "So-so move by your opponent.") }), 0),
                _ => (ss(if own { tr!("Une erreur.", "A mistake.") } else { tr!("Une erreur de ton adversaire.", "A mistake by your opponent.") }), if own { 2 } else { 1 }),
            };
        }
        if let Some((k, m, v)) = hint {
            out.best = ss(write(&self.list[k], m));
            out.best_text = ss(why(&self.list[k], m, v));
        }
        if let Some(v) = self.best[i].map(|b| b.1) {
            let mate = p.check() && p.legal().is_empty();
            out.score = ss(if mate { tr!("Échec et mat", "Checkmate") } else { crate::echiquier::balance(if p.white { v } else { -v }) });
        }
        let ready = self.done() == self.best.len();
        out.busy = ss(if ready { String::new() } else { tf!("Kairo relit la partie : {} positions sur {}", "Kairo is reading the game: {} positions out of {}", self.done(), self.best.len()) });
        out.plies = ms((0..=n)
            .map(|k| {
                let v = self.value(k);
                RevPly { v: v.map_or(0.5, |v| 0.5 + v as f32 / (2.0 * TOP as f32)), known: v.is_some(), bad: k > 0 && self.mine(k - 1) && self.loss(k - 1).is_some_and(|l| l > 150) }
            })
            .collect());
        if ready {
            let mut sum = [0; 3];
            for l in (0..n).filter(|k| self.mine(*k)).filter_map(|k| self.loss(k)) {
                sum[if l <= 50 { 0 } else if l <= 150 { 1 } else { 2 }] += 1;
            }
            out.ready = true;
            (out.good, out.mid, out.wrong) = (ss(sum[0].to_string()), ss(sum[1].to_string()), ss(sum[2].to_string()));
            out.errs = ms(self
                .errors()
                .into_iter()
                .filter_map(|k| Some(RevErr { key: ss(format!("rv-aller:{}", k + 1)), title: ss(self.name(k)), text: ss(tf!("Il fallait {}", "{} was needed", write(&self.list[k], self.best[k]?.0?))), on: self.at == k + 1 }))
                .collect());
        }
        out
    }
}

pub fn open(a: &mut App, at: Option<String>) {
    let at: i64 = at.and_then(|x| x.parse().ok()).unwrap_or(0);
    let same = |g: &Value| at > 0 && g["at"].as_i64() == Some(at);
    if !NOW.with(|n| same(&n.borrow().game)) {
        let found = GAMES.with(|g| g.borrow().iter().find(|g| same(g)).cloned());
        if let Some(g) = &found {
            crate::store::save(SAVED, g);
        }
        let g = found.or_else(|| crate::store::load::<Value>(SAVED).filter(|g| same(g))).unwrap_or_default();
        NOW.with(|n| *n.borrow_mut() = Review::new(g));
        study();
    }
    render(a);
}

fn study() {
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let list = NOW.with(|n| n.borrow().list.clone());
    if list.len() < 2 {
        return;
    }
    let (list, next) = (Arc::new(list), Arc::new(AtomicUsize::new(0)));
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get() / 3).clamp(1, 3);
    for _ in 0..hands {
        let (list, next) = (list.clone(), next.clone());
        std::thread::spawn(move || loop {
            let i = next.fetch_add(1, Ordering::SeqCst);
            if i >= list.len() || GEN.load(Ordering::SeqCst) != gen {
                return;
            }
            let p = &list[i];
            let found = match search(p, &[], 12, Duration::from_millis(400)).first() {
                Some((m, v)) => (Some(*m), *v),
                None => (None, if p.check() { -MATE } else { 0 }),
            };
            crate::on_ui(move |a| {
                if GEN.load(Ordering::SeqCst) == gen {
                    NOW.with(|n| n.borrow_mut().best[i] = Some(found));
                    if a.page() == "e-revue" {
                        render(a);
                    }
                }
            });
        });
    }
}

fn render(a: &App) {
    a.data().set_review(NOW.with(|n| n.borrow().view()));
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some(what) = key.strip_prefix("rv-") else { return false };
    let (k, arg) = what.split_once(':').unwrap_or((what, ""));
    NOW.with(|n| n.borrow_mut().go(k, arg));
    render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    fn study_now(r: &mut Review, max: i32) {
        for i in 0..r.list.len() {
            let p = &r.list[i];
            r.best[i] = Some(search(p, &[], max, Duration::from_secs(20)).first().map_or((None, if p.check() { -MATE } else { 0 }), |x| (Some(x.0), x.1)));
        }
    }

    #[test]
    fn a_pgn_becomes_plain_moves() {
        let pgn = "[Event \"x\"]\n[Result \"0-1\"]\n\n1. e4 {[%clk 0:02:50]} 1... c5 $1 2. Nf3 (2. c3 d5) 2... d6 0-1\n";
        assert_eq!(clean(pgn), "e4 c5 Nf3 d6");
        assert_eq!(clean("e4 e5"), "e4 e5");
        assert_eq!(route(&json!({"at": 5, "moves": "e4 e5"})), "e-revue/5");
        assert!(route(&json!({"at": 5})).is_empty() && route(&json!({"at": 5, "moves": ""})).is_empty());
    }

    #[test]
    fn written_moves_are_read_back() {
        let line = "e4 c5 Nf3 Nc6 d4 cxd4 Nxd4 Nxd4 Qxd4 d6 e5 Qa5+ Nc3 dxe5 Bb5+ Qxb5 Nxb5 exd4 Nc7+ Kd8 Nxa8 Bf5 Bf4 f6 Bc7+ Kc8 O-O Bxc2 Rac1 d3 Ba5 e5";
        let r = Review::new(json!({"moves": line}));
        assert_eq!(r.moves.len(), line.split(' ').count());
        for (i, w) in line.split(' ').enumerate() {
            assert_eq!(write(&r.list[i], r.moves[i]), letters(w));
        }
        let p = Pos::read("7k/P7/8/8/8/8/8/K7 w - -").unwrap();
        assert_eq!(read(&p, "a8=Q+").map(|m| (write(&p, m), m.promo)), Some(("a8=D+".into(), 5)));
        let twin = Pos::read("4k3/8/8/8/8/8/8/R4RK1 w - -").unwrap();
        assert!(read(&twin, "Rd1").is_none());
        assert_eq!(write(&twin, read(&twin, "Rad1").unwrap()), "Tad1");
        assert!(["", "Z9", "é", "Ke5", "x"].iter().all(|w| read(&p, w).is_none()));
    }

    #[test]
    fn mistakes_are_found_for_the_right_player() {
        let mut r = Review::new(json!({"at": 1, "moves": "f3 e5 g4 Qh4#", "white": true, "result": 2, "foe": "Lui"}));
        assert!(!r.view().ready && r.view().busy.contains("0 positions sur 5"));
        study_now(&mut r, 3);
        assert_eq!(r.errors(), [2]);
        assert_eq!(r.loss(3), Some(0));
        r.go("erreur", "");
        let v = r.view();
        assert_eq!((r.at, v.played.as_str(), v.tone, v.ready), (3, "2. g4", 2, true));
        assert_eq!((v.errs.row_count(), v.plies.row_count(), v.wrong.as_str()), (1, 5, "1"));
        assert!(!v.best.is_empty() && v.cells.iter().any(|c| c.tip));
        r.go("fin", "");
        r.go("apres", "");
        assert_eq!((r.at, r.view().tone, r.view().score.as_str()), (4, 0, "Échec et mat"));
        r.go("debut", "");
        r.go("avant", "");
        assert_eq!(r.at, 0);
        r.go("aller", "99");
        assert_eq!(r.at, 4);
        r.game["white"] = json!(false);
        assert!(r.errors().is_empty());
        assert_eq!(r.view().cells.row_data(0).unwrap().id, 63);
        assert!(!Review::new(Value::Null).view().error.is_empty());
    }
}
