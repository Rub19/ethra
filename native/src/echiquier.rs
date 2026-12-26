use crate::{ms, opt, ss, App, ChessCell, ChessData};
use std::cell::RefCell;
use std::time::{Duration, Instant};

pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -";
const VALUE: [i32; 7] = [0, 100, 320, 330, 500, 900, 0];
pub const MATE: i32 = 100_000;
const KNIGHT: [(i8, i8); 8] = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];
const KING: [(i8, i8); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub promo: i8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pos {
    pub b: [i8; 64],
    pub white: bool,
    castle: u8,
    ep: i8,
    quiet: u16,
}

fn shift(sq: usize, (dr, df): (i8, i8)) -> Option<usize> {
    let (r, f) = ((sq / 8) as i8 + dr, (sq % 8) as i8 + df);
    ((0..8).contains(&r) && (0..8).contains(&f)).then_some((r * 8 + f) as usize)
}

impl Pos {
    pub fn read(fen: &str) -> Option<Pos> {
        let mut parts = fen.split_whitespace();
        let mut b = [0i8; 64];
        let mut at = 0;
        for c in parts.next()?.chars().filter(|c| *c != '/') {
            if let Some(n) = c.to_digit(10) {
                at += n as usize;
                continue;
            }
            let kind = "pnbrqk".find(c.to_ascii_lowercase())? as i8 + 1;
            *b.get_mut(at)? = if c.is_ascii_uppercase() { kind } else { -kind };
            at += 1;
        }
        let white = parts.next()? == "w";
        let castle = parts.next().unwrap_or("-").chars().filter_map(|c| "KQkq".find(c)).map(|i| 1u8 << i).sum();
        let ep = parts.next().filter(|s| s.len() == 2).map_or(-1, |s| {
            let s = s.as_bytes();
            (56 - s[1] as i8) * 8 + s[0] as i8 - 97
        });
        (at == 64).then_some(Pos { b, white, castle, ep, quiet: 0 })
    }

    fn side(&self) -> i8 {
        if self.white { 1 } else { -1 }
    }

    fn attacked(&self, sq: usize, by_white: bool) -> bool {
        let s = if by_white { 1 } else { -1 };
        let is = |o: Option<usize>, k: i8| o.is_some_and(|t| self.b[t] == s * k);
        if is(shift(sq, (s, -1)), 1) || is(shift(sq, (s, 1)), 1) || KNIGHT.iter().any(|d| is(shift(sq, *d), 2)) || KING.iter().any(|d| is(shift(sq, *d), 6)) {
            return true;
        }
        KING.iter().enumerate().any(|(i, d)| {
            let slider = if i < 4 { 4 } else { 3 };
            let mut at = sq;
            while let Some(t) = shift(at, *d) {
                if self.b[t] != 0 {
                    return self.b[t] == s * slider || self.b[t] == s * 5;
                }
                at = t;
            }
            false
        })
    }

    fn king(&self, white: bool) -> usize {
        self.b.iter().position(|p| *p == if white { 6 } else { -6 }).unwrap_or(0)
    }

    pub fn check(&self) -> bool {
        self.attacked(self.king(self.white), !self.white)
    }

    fn raw(&self, only_takes: bool) -> Vec<Move> {
        let s = self.side();
        let mut out = Vec::with_capacity(48);
        for from in 0..64 {
            let p = self.b[from] * s;
            if p <= 0 {
                continue;
            }
            let mut add = |to: usize, promo: i8| out.push(Move { from: from as u8, to: to as u8, promo });
            match p {
                1 => {
                    let last = |t: usize| t / 8 == if self.white { 0 } else { 7 };
                    let mut put = |t: usize| {
                        if last(t) {
                            [5, 2, 4, 3].into_iter().for_each(|k| add(t, k));
                        } else {
                            add(t, 0);
                        }
                    };
                    if let Some(t) = shift(from, (-s, 0)).filter(|t| self.b[*t] == 0) {
                        if !only_takes || last(t) {
                            put(t);
                        }
                        if !only_takes && from / 8 == if self.white { 6 } else { 1 } {
                            if let Some(t) = shift(t, (-s, 0)).filter(|t| self.b[*t] == 0) {
                                put(t);
                            }
                        }
                    }
                    for df in [-1, 1] {
                        if let Some(t) = shift(from, (-s, df)).filter(|t| self.b[*t] * s < 0 || *t as i8 == self.ep) {
                            put(t);
                        }
                    }
                }
                2 | 6 => {
                    for d in if p == 2 { KNIGHT } else { KING } {
                        if let Some(t) = shift(from, d).filter(|t| self.b[*t] * s < 0 || (self.b[*t] == 0 && !only_takes)) {
                            add(t, 0);
                        }
                    }
                }
                _ => {
                    for (i, d) in KING.iter().enumerate() {
                        if (p == 4 && i > 3) || (p == 3 && i < 4) {
                            continue;
                        }
                        let mut at = from;
                        while let Some(t) = shift(at, *d) {
                            if self.b[t] == 0 {
                                if !only_takes {
                                    add(t, 0);
                                }
                                at = t;
                                continue;
                            }
                            if self.b[t] * s < 0 {
                                add(t, 0);
                            }
                            break;
                        }
                    }
                }
            }
        }
        if !only_takes {
            let (home, bits) = if self.white { (60, self.castle & 3) } else { (4, self.castle >> 2) };
            let free = |l: &[usize]| l.iter().all(|x| self.b[*x] == 0);
            let safe = |l: &[usize]| l.iter().all(|x| !self.attacked(*x, !self.white));
            if self.b[home] == 6 * s {
                if bits & 1 > 0 && self.b[home + 3] == 4 * s && free(&[home + 1, home + 2]) && safe(&[home, home + 1]) {
                    out.push(Move { from: home as u8, to: home as u8 + 2, promo: 0 });
                }
                if bits & 2 > 0 && self.b[home - 4] == 4 * s && free(&[home - 1, home - 2, home - 3]) && safe(&[home, home - 1]) {
                    out.push(Move { from: home as u8, to: home as u8 - 2, promo: 0 });
                }
            }
        }
        out
    }

    pub fn play(&self, m: Move) -> Pos {
        let mut n = self.clone();
        let (from, to, s) = (m.from as usize, m.to as usize, self.side());
        let p = self.b[from];
        n.quiet = if p.abs() == 1 || self.b[to] != 0 { 0 } else { self.quiet + 1 };
        n.b[to] = if m.promo > 0 { m.promo * s } else { p };
        n.b[from] = 0;
        n.ep = -1;
        if p.abs() == 1 {
            if m.to as i8 == self.ep {
                n.b[(m.to as i8 + 8 * s) as usize] = 0;
            }
            if from.abs_diff(to) == 16 {
                n.ep = ((from + to) / 2) as i8;
            }
        }
        if p.abs() == 6 && from.abs_diff(to) == 2 {
            let (a, b) = if to > from { (to + 1, to - 1) } else { (to - 2, to + 1) };
            n.b[b] = n.b[a];
            n.b[a] = 0;
        }
        for (sq, keep) in [(60, 12), (4, 3), (63, 14), (56, 13), (7, 11), (0, 7)] {
            if from == sq || to == sq {
                n.castle &= keep;
            }
        }
        n.white = !self.white;
        n
    }

    pub fn legal(&self) -> Vec<Move> {
        self.raw(false).into_iter().filter(|m| self.play(*m).left_safe()).collect()
    }

    fn left_safe(&self) -> bool {
        !self.attacked(self.king(!self.white), self.white)
    }

    fn bare(&self) -> bool {
        let l: Vec<i8> = self.b.iter().map(|p| p.abs()).filter(|p| *p != 0 && *p != 6).collect();
        l.is_empty() || (l.len() == 1 && (l[0] == 2 || l[0] == 3))
    }

    fn eval(&self) -> i32 {
        let heavy: i32 = self.b.iter().map(|p| p.unsigned_abs() as usize).filter(|p| *p != 1).map(|p| VALUE[p]).sum();
        let late = heavy < 2600;
        let mut total = 0;
        for (sq, p) in self.b.iter().enumerate().filter(|(_, p)| **p != 0) {
            let s = i32::from(p.signum());
            let (r, f) = (if s > 0 { 7 - sq / 8 } else { sq / 8 } as i32, (sq % 8) as i32);
            let center = 6 - (2 * r - 7).abs().max((2 * f - 7).abs());
            let place = match p.abs() {
                1 => [0, 0, 4, 12, 20, 40, 80, 0][r as usize] * if late { 2 } else { 1 } + if (3..5).contains(&f) && r >= 3 { 34 } else { 0 },
                2 => center * 7 - if r == 0 { 14 } else { 0 },
                3 => center * 3 - if r == 0 { 12 } else { 0 },
                4 => if r == 6 { 18 } else { center },
                5 => center,
                _ if late => center * 8,
                _ => if r > 0 { -20 * r } else if !(3..6).contains(&f) { 24 } else { 0 },
            };
            total += s * (VALUE[p.unsigned_abs() as usize] + place);
        }
        if late && total.abs() > 300 {
            let (w, b) = (self.king(true), self.king(false));
            let lost = if total > 0 { b } else { w };
            let edge = (2 * (lost / 8) as i32 - 7).abs().max((2 * (lost % 8) as i32 - 7).abs());
            let gap = (w / 8).abs_diff(b / 8).max((w % 8).abs_diff(b % 8)) as i32;
            total += total.signum() * (edge * 8 - gap * 6);
        }
        total * i32::from(self.side())
    }
}

struct Search {
    end: Instant,
    nodes: u32,
    stop: bool,
}

impl Search {
    fn sort(p: &Pos, l: &mut [Move]) {
        l.sort_by_key(|m| {
            let got = VALUE[p.b[m.to as usize].unsigned_abs() as usize];
            -(if got > 0 { got * 10 - VALUE[p.b[m.from as usize].unsigned_abs() as usize] + 10_000 } else { 0 } + VALUE[m.promo as usize])
        });
    }

    fn late(&mut self) -> bool {
        self.nodes += 1;
        if self.nodes % 512 == 0 && Instant::now() >= self.end {
            self.stop = true;
        }
        self.stop
    }

    fn calm(&mut self, p: &Pos, mut a: i32, b: i32) -> i32 {
        let now = p.eval();
        if now >= b || self.late() {
            return now;
        }
        a = a.max(now);
        let mut l = p.raw(true);
        Self::sort(p, &mut l);
        for m in l {
            let n = p.play(m);
            if n.left_safe() {
                a = a.max(-self.calm(&n, -b, -a));
                if a >= b {
                    break;
                }
            }
        }
        a
    }

    fn deep(&mut self, p: &Pos, depth: i32, ply: i32, mut a: i32, b: i32) -> i32 {
        if self.late() || p.quiet >= 100 || p.bare() {
            return 0;
        }
        let check = p.check();
        let depth = if check { depth + 1 } else { depth };
        if depth <= 0 || ply > 40 {
            return self.calm(p, a, b);
        }
        let mut l = p.raw(false);
        Self::sort(p, &mut l);
        let mut best = -MATE * 2;
        for m in l {
            let n = p.play(m);
            if !n.left_safe() {
                continue;
            }
            best = best.max(-self.deep(&n, depth - 1, ply + 1, -b, -a));
            a = a.max(best);
            if a >= b || self.stop {
                break;
            }
        }
        if best == -MATE * 2 { if check { ply - MATE } else { 0 } } else { best }
    }
}

pub fn search(p: &Pos, past: &[Pos], max: i32, time: Duration) -> Vec<(Move, i32)> {
    let mut s = Search { end: Instant::now() + time, nodes: 0, stop: false };
    let mut l = p.legal();
    Search::sort(p, &mut l);
    let mut out: Vec<(Move, i32)> = l.into_iter().map(|m| (m, 0)).collect();
    for depth in 1..=max {
        let mut now = vec![];
        let mut a = -MATE * 2;
        for (m, _) in &out {
            let n = p.play(*m);
            let again = past.iter().filter(|x| x.b == n.b && x.white == n.white).count() >= 2;
            let v = if again { 0 } else { -s.deep(&n, depth - 1, 1, -MATE * 2, if depth < 3 { MATE * 2 } else { -a }) };
            if s.stop {
                break;
            }
            a = a.max(v);
            now.push((*m, v));
        }
        if s.stop && depth > 1 {
            break;
        }
        for (m, _) in out.iter().skip(now.len()) {
            now.push((*m, -p.play(*m).eval()));
        }
        now.sort_by_key(|x| -x.1);
        out = now;
        if s.stop || out.first().is_none_or(|x| x.1.abs() > MATE - 100) {
            break;
        }
    }
    out
}

fn bot(p: &Pos, past: &[Pos], level: u8, seed: u64) -> Option<(Move, i32)> {
    let (depth, time, slack) = [(1, 300, 160), (2, 700, 45), (12, 1200, 0)][level.min(2) as usize];
    let l = search(p, past, depth, Duration::from_millis(time));
    let best = l.first()?.1;
    let near = l.iter().take_while(|x| x.1 >= best - slack).count().clamp(1, 6);
    l.get(if slack == 0 { 0 } else { seed as usize % near }).copied()
}

pub fn square(sq: u8) -> String {
    format!("{}{}", (b'a' + sq % 8) as char, 8 - sq / 8)
}

pub fn piece(k: i8) -> &'static str {
    match k.abs() {
        1 => tr!("le pion", "the pawn"),
        2 => tr!("le cavalier", "the knight"),
        3 => tr!("le fou", "the bishop"),
        4 => tr!("la tour", "the rook"),
        5 => tr!("la dame", "the queen"),
        _ => tr!("le roi", "the king"),
    }
}

pub fn why(p: &Pos, m: Move, value: i32) -> String {
    let n = p.play(m);
    let (from, to) = (m.from as usize, m.to as usize);
    let got = p.b[to];
    if n.check() && n.legal().is_empty() {
        return tr!("Échec et mat.", "Checkmate.").into();
    }
    if value > MATE - 100 {
        return tf!("Mat en {} coups.", "Mate in {} moves.", (MATE - value + 1) / 2);
    }
    if m.promo > 0 {
        return tr!("Ton pion devient une dame.", "Your pawn becomes a queen.").into();
    }
    if got != 0 {
        let safe = !n.attacked(to, n.white);
        return if safe { tf!("Prend {}, sans risque.", "Takes {}, for free.", piece(got)) } else { tf!("Prend {}.", "Takes {}.", piece(got)) };
    }
    if p.b[from].abs() == 6 && from.abs_diff(to) == 2 {
        return tr!("Roque : ton roi est à l'abri et ta tour entre en jeu.", "Castling: your king is safe and your rook joins the game.").into();
    }
    if p.check() {
        return tr!("Sort ton roi de l'échec.", "Gets your king out of check.").into();
    }
    if n.check() {
        return tr!("Fait échec et prend l'initiative.", "Gives check and takes the initiative.").into();
    }
    if p.b[from].abs() > 1 && p.attacked(from, !p.white) && !n.attacked(to, n.white) {
        return tf!("Sauve {}, qui était en danger.", "Saves {}, which was in danger.", piece(p.b[from]));
    }
    let s = p.side();
    if let Some(t) = (0..64).filter(|t| n.b[*t] * s < 0 && VALUE[n.b[*t].unsigned_abs() as usize] > VALUE[p.b[from].unsigned_abs() as usize]).find(|t| {
        let mut x = n.clone();
        x.white = p.white;
        x.raw(true).iter().any(|y| y.from == m.to && y.to as usize == *t)
    }) {
        return tf!("Attaque {}.", "Attacks {}.", piece(n.b[t]));
    }
    match p.b[from].abs() {
        1 if (3..5).contains(&(to % 8)) => tr!("Prend de la place au centre.", "Gains space in the center.").into(),
        2 | 3 if from / 8 == if p.white { 7 } else { 0 } => tr!("Sort une pièce et prépare le roque.", "Develops a piece and prepares castling.").into(),
        6 => tr!("Place mieux ton roi.", "Puts your king on a better square.").into(),
        _ => tr!("Améliore ta position.", "Improves your position.").into(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Camp {
    White,
    Black,
    Both,
}

struct Game {
    list: Vec<Pos>,
    moves: Vec<Move>,
    camp: Camp,
    level: u8,
    help: bool,
    sel: Option<u8>,
    tip: Option<(Move, i32)>,
    busy: bool,
    asked: Option<(Move, i32, Move)>,
    loss: Option<i32>,
    gen: u64,
}

impl Game {
    fn new() -> Self {
        Game { list: Pos::read(START).into_iter().collect(), moves: vec![], camp: Camp::White, level: 1, help: true, sel: None, tip: None, busy: false, asked: None, loss: None, gen: 0 }
    }

    fn pos(&self) -> &Pos {
        self.list.last().unwrap()
    }

    fn mine(&self) -> bool {
        match self.camp {
            Camp::White => self.pos().white,
            Camp::Black => !self.pos().white,
            Camp::Both => true,
        }
    }

    fn end(&self) -> Option<String> {
        let p = self.pos();
        let twin = |x: &&Pos| x.b == p.b && x.white == p.white && x.castle == p.castle && x.ep == p.ep;
        if p.legal().is_empty() {
            return Some(if !p.check() {
                tr!("Pat : partie nulle", "Stalemate: draw").into()
            } else if p.white {
                tr!("Échec et mat, les noirs gagnent", "Checkmate, Black wins").into()
            } else {
                tr!("Échec et mat, les blancs gagnent", "Checkmate, White wins").into()
            });
        }
        (p.bare() || p.quiet >= 100 || self.list.iter().filter(twin).count() >= 3).then(|| tr!("Partie nulle", "Draw").into())
    }

    fn play(&mut self, m: Move) {
        if self.mine() {
            (self.asked, self.loss) = (self.tip.map(|t| (t.0, t.1, m)), None);
        }
        let n = self.pos().play(m);
        self.list.push(n);
        self.moves.push(m);
        self.changed();
    }

    fn changed(&mut self) {
        (self.sel, self.tip, self.busy) = (None, None, false);
        self.gen += 1;
    }

    fn back(&mut self) {
        loop {
            if self.moves.pop().is_none() {
                break;
            }
            self.list.pop();
            if self.mine() {
                break;
            }
        }
        (self.asked, self.loss) = (None, None);
        self.changed();
    }

    fn verdict(&self) -> Option<(String, i32)> {
        let ((best, _, done), loss) = (self.asked?, self.loss?);
        let better = format!("{} → {}", square(best.from), square(best.to));
        Some(match loss {
            _ if best == done => (tr!("Ton coup : le meilleur.", "Your move: the best one.").into(), 1),
            ..=50 => (tr!("Ton coup : bon.", "Your move: good.").into(), 1),
            51..=150 => (tf!("Ton coup : moyen. {better} était mieux.", "Your move: so-so. {better} was better."), 0),
            _ => (tf!("Ton coup : une erreur. Il fallait {better}.", "Your move: a mistake. {better} was needed."), 2),
        })
    }

    fn touch(&mut self, sq: u8) {
        if !self.mine() || self.end().is_some() {
            return;
        }
        let p = self.pos();
        let hit = self.sel.and_then(|from| p.legal().into_iter().find(|m| m.from == from && m.to == sq));
        if let Some(m) = hit {
            return self.play(m);
        }
        self.sel = (p.b[sq as usize] * p.side() > 0 && self.sel != Some(sq)).then_some(sq);
    }
}

thread_local!(static GAME: RefCell<Game> = RefCell::new(Game::new()));

pub fn open(a: &mut App) {
    step(a);
}

fn step(a: &mut App) {
    GAME.with(|g| {
        let mut g = g.borrow_mut();
        let mine = g.mine();
        let known = mine && (!g.help || g.tip.is_some());
        if g.busy || known || g.end().is_some() {
            return;
        }
        g.busy = true;
        let (p, past, level, gen) = (g.pos().clone(), g.list.clone(), g.level, g.gen);
        let before = g.asked.filter(|_| g.loss.is_none()).map(|x| x.1);
        std::thread::spawn(move || {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| u64::from(d.subsec_micros()));
            let found = if mine { search(&p, &past, 12, Duration::from_millis(1000)).first().copied() } else { bot(&p, &past, level, seed) };
            let real = if mine { found.map(|x| x.1) } else { before.and_then(|_| Some(search(&p, &past, 12, Duration::from_millis(600)).first()?.1)) };
            let loss = before.zip(real).map(|(b, r)| b + r);
            crate::on_ui(move |a| {
                let kept = GAME.with(|g| {
                    let mut g = g.borrow_mut();
                    if g.gen != gen {
                        return false;
                    }
                    g.busy = false;
                    g.loss = loss.or(g.loss);
                    match found {
                        Some(x) if mine => g.tip = Some(x),
                        Some((m, _)) => g.play(m),
                        None => {}
                    }
                    true
                });
                if kept && a.page() == "e-echiquier" {
                    step(a);
                }
            });
        });
    });
    render(a);
}

fn render(a: &App) {
    a.data().set_chess(GAME.with(|g| view(&g.borrow())));
}

pub fn balance(v: i32) -> &'static str {
    match v {
        v if v.abs() > MATE - 100 => if v > 0 { tr!("Mat forcé pour les blancs", "Forced mate for White") } else { tr!("Mat forcé pour les noirs", "Forced mate for Black") },
        -60..=60 => tr!("Position égale", "Even position"),
        61..=250 => tr!("Petit avantage blanc", "White is slightly better"),
        -250..=-61 => tr!("Petit avantage noir", "Black is slightly better"),
        v if v > 0 => tr!("Gros avantage blanc", "White is winning"),
        _ => tr!("Gros avantage noir", "Black is winning"),
    }
}

pub fn cells(p: &Pos, turned: bool, sel: Option<u8>, goals: &[u8], last: Option<&Move>, tip: Option<&Move>) -> Vec<ChessCell> {
    let order: Vec<u8> = if turned { (0..64).rev().collect() } else { (0..64).collect() };
    let mark = |m: Option<&Move>, sq: u8| m.is_some_and(|m| m.from == sq || m.to == sq);
    order
        .iter()
        .enumerate()
        .map(|(i, &sq)| {
            let k = p.b[sq as usize];
            ChessCell {
                id: i32::from(sq),
                piece: ss(["", "♟", "♞", "♝", "♜", "♛", "♚"][k.unsigned_abs() as usize]),
                name: ss(if k == 0 { square(sq) } else { format!("{} {}", piece(k), square(sq)) }),
                white: k > 0,
                dark: (sq / 8 + sq % 8) % 2 == 1,
                sel: sel == Some(sq),
                goal: goals.contains(&sq),
                last: mark(last, sq),
                tip: mark(tip, sq),
                row: ss(if i % 8 == 0 { (8 - sq / 8).to_string() } else { String::new() }),
                col: ss(if i >= 56 { ((b'a' + sq % 8) as char).to_string() } else { String::new() }),
            }
        })
        .collect()
}

fn view(g: &Game) -> ChessData {
    let p = g.pos();
    let end = g.end();
    let goals: Vec<u8> = g.sel.map(|s| p.legal().into_iter().filter(|m| m.from == s).map(|m| m.to).collect()).unwrap_or_default();
    let last = g.moves.last();
    let tip = g.tip.filter(|_| g.help && end.is_none());
    let mut out = ChessData { cells: ms(cells(p, g.camp == Camp::Black, g.sel, &goals, last, tip.as_ref().map(|t| &t.0))), help: g.help, can_back: !g.moves.is_empty(), over: end.is_some(), bot: g.camp != Camp::Both, ..Default::default() };
    out.title = ss(end.unwrap_or_else(|| match (g.mine(), p.white) {
        (false, _) => tr!("Le bot réfléchit", "The bot is thinking"),
        (_, true) => tr!("Aux blancs de jouer", "White to move"),
        _ => tr!("Aux noirs de jouer", "Black to move"),
    }.into()));
    out.text = ss(if p.check() && !out.over { tr!("Le roi est en échec.", "The king is in check.") } else { "" });
    if let Some((m, v)) = tip {
        out.tip = ss(format!("{} → {}", square(m.from), square(m.to)));
        out.tip_text = ss(why(p, m, v));
        out.score = ss(balance(if p.white { v } else { -v }));
    } else if g.help && g.mine() && !out.over {
        out.tip_text = ss(tr!("Kairo cherche le meilleur coup.", "Kairo is looking for the best move."));
    }
    out.camp = ms(vec![opt("ec-camp:b", tr!("Les blancs", "White"), g.camp == Camp::White), opt("ec-camp:n", tr!("Les noirs", "Black"), g.camp == Camp::Black), opt("ec-camp:2", tr!("Les deux", "Both"), g.camp == Camp::Both)]);
    out.level = ms(vec![opt("ec-niveau:0", tr!("Facile", "Easy"), g.level == 0), opt("ec-niveau:1", tr!("Moyen", "Medium"), g.level == 1), opt("ec-niveau:2", tr!("Fort", "Strong"), g.level == 2)]);
    if let Some((text, tone)) = g.verdict() {
        (out.verdict, out.verdict_tone) = (ss(text), tone);
    }
    let all: Vec<String> = g.moves.iter().map(|m| format!("{}{}", square(m.from), square(m.to))).collect();
    out.moves = ss(all.chunks(2).enumerate().map(|(i, c)| format!("{}. {}", i + 1, c.join(" "))).collect::<Vec<_>>().join("   "));
    out
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some(what) = key.strip_prefix("ec-") else { return false };
    GAME.with(|g| {
        let mut g = g.borrow_mut();
        let (k, arg) = what.split_once(':').unwrap_or((what, ""));
        match k {
            "case" => {
                if let Some(sq) = arg.parse().ok().filter(|x: &u8| *x < 64) {
                    g.touch(sq);
                }
            }
            "camp" => {
                let camp = match arg {
                    "n" => Camp::Black,
                    "2" => Camp::Both,
                    _ => Camp::White,
                };
                *g = Game { camp, level: g.level, help: g.help, gen: g.gen + 1, ..Game::new() };
            }
            "niveau" => g.level = arg.parse().unwrap_or(1),
            "aide" => {
                g.help = !g.help;
                if g.mine() {
                    g.changed();
                }
            }
            "retour" => g.back(),
            "nouvelle" => *g = Game { camp: g.camp, level: g.level, help: g.help, gen: g.gen + 1, ..Game::new() },
            _ => {}
        }
    });
    step(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    fn count(p: &Pos, depth: u32) -> u64 {
        let l = p.legal();
        if depth == 1 { l.len() as u64 } else { l.into_iter().map(|m| count(&p.play(m), depth - 1)).sum() }
    }

    #[test]
    fn every_legal_move_is_found() {
        for (fen, depth, n) in [
            (START, 3, 8902),
            ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -", 3, 97862),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -", 4, 43238),
            ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ -", 3, 62379),
        ] {
            assert_eq!(count(&Pos::read(fen).unwrap(), depth), n, "{fen}");
        }
        assert!(Pos::read("abc").is_none());
    }

    #[test]
    fn the_advice_finds_mates_and_free_pieces() {
        let best = |fen: &str| {
            let p = Pos::read(fen).unwrap();
            let (m, v) = search(&p, &[], 3, Duration::from_secs(20))[0];
            (format!("{}{}", square(m.from), square(m.to)), why(&p, m, v))
        };
        assert_eq!(best("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - -"), ("d1d8".into(), "Échec et mat.".into()));
        assert_eq!(best("4k3/8/8/3q4/8/8/8/3RK3 w - -"), ("d1d5".into(), "Prend la dame, sans risque.".into()));
        assert_eq!(best("3rk3/8/8/8/3Q4/8/8/4K3 b - -").0, "d8d4");
    }

    #[test]
    fn a_game_is_played_and_undone() {
        let sq = |s: &str| (56 - s.as_bytes()[1]) * 8 + s.as_bytes()[0] - 97;
        let mut g = Game { camp: Camp::Both, ..Game::new() };
        for m in ["f2f3", "e7e5", "g2g4", "d8h4"] {
            g.touch(sq(&m[..2]));
            assert!(view(&g).cells.iter().any(|c| c.goal));
            g.touch(sq(&m[2..]));
        }
        assert_eq!(g.end().as_deref(), Some("Échec et mat, les noirs gagnent"));
        assert_eq!(view(&g).moves, "1. f2f3 e7e5   2. g2g4 d8h4");
        g.back();
        assert!(g.end().is_none() && g.moves.len() == 3);
        g.touch(sq("e1"));
        assert!(g.sel.is_none());
        let (good, bad) = (Move { from: sq("d8"), to: sq("h4"), promo: 0 }, Move { from: sq("a7"), to: sq("a6"), promo: 0 });
        g.tip = Some((good, MATE - 1));
        g.play(bad);
        assert!(g.verdict().is_none());
        g.loss = Some(5000);
        assert_eq!(g.verdict(), Some(("Ton coup : une erreur. Il fallait d8 → h4.".into(), 2)));
        g.back();
        assert!(g.verdict().is_none());
        for level in 0..3 {
            assert!(bot(g.pos(), &g.list, level, 3).is_some());
        }
        assert!(Game { list: vec![Pos::read("7k/5Q2/6K1/8/8/8/8/8 b - -").unwrap()], ..Game::new() }.end().unwrap().contains("Pat"));
    }
}
