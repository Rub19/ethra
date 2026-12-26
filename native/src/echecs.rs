use crate::text::{ago, fr, pct0};
use crate::lang::Tr;
use crate::{good, ms, ss, stat, GsData, GsGame, GsLine, GsList, GsMode, JeuxSpell};
use serde_json::{json, Value};

const DRAWS: [&str; 7] = ["agreed", "repetition", "stalemate", "insufficient", "50move", "timevsinsufficient", "draw"];

type Tip = (Tr, Tr, Tr);

const TIPS: [(Tr, u32, &[Tip]); 4] = [
    (Tr("Contre les bots", "Against bots"), 0xb9d18b, &[
        (Tr("Avant de jouer", "Before you move"), Tr("Regarde ce qui est en prise", "Look for free pieces"), Tr("À chaque coup, cherche d'abord les pièces adverses sans défense, puis les tiennes. Un bot facile donne souvent une pièce : il suffit de la voir.", "On every move, look for undefended enemy pieces first, then your own. An easy bot often gives a piece away: you just have to see it.")),
        (Tr("Le piège à éviter", "The trap to avoid"), Tr("Ne compte pas sur l'erreur", "Don't hope for a mistake"), Tr("Un bot ne se fatigue pas et ne stresse pas. Joue le coup qui reste bon même si l'adversaire répond bien.", "A bot doesn't get tired or nervous. Play the move that stays good even if the reply is good.")),
        (Tr("Quand tu mènes", "When you're ahead"), Tr("Échange les pièces", "Trade pieces"), Tr("Avec une pièce de plus, échange les autres pièces mais garde tes pions. Moins il en reste, plus ton avance compte.", "With an extra piece, trade the other pieces but keep your pawns. The fewer pieces left, the more your lead counts.")),
        (Tr("Bon niveau", "Right level"), Tr("Prends un bot un peu plus fort que toi", "Pick a bot slightly stronger than you"), Tr("Vise environ 100 à 200 points de plus que ton classement. Monte d'un cran quand tu gagnes 3 parties sur 5.", "Aim for about 100 to 200 points above your rating. Move up when you win 3 games out of 5.")),
        (Tr("Bot fort", "Strong bot"), Tr("Garde une position solide", "Keep it solid"), Tr("Un moteur fort calcule mieux que tout le monde. Évite les échanges de coups compliqués, protège ton roi et cherche à tenir longtemps : c'est là que tu apprends.", "A strong engine calculates better than anyone. Avoid messy tactics, keep your king safe and try to hold on: that's where you learn.")),
        (Tr("Après la partie", "After the game"), Tr("Reprends au moment de ton erreur", "Restart from your mistake"), Tr("Reviens juste avant le coup qui a tout changé et rejoue la suite contre le même bot. Une erreur comprise vaut dix parties rapides.", "Go back to just before the move that changed everything and replay it against the same bot. One understood mistake is worth ten quick games.")),
    ]),
    (Tr("Ouvertures", "Openings"), 0x6ab0ff, &[
        (Tr("Les 10 premiers coups", "The first 10 moves"), Tr("Centre, pièces, roque", "Center, pieces, castle"), Tr("Avance un pion au centre, sors cavaliers et fous, puis roque. Ne sors pas ta dame trop tôt : elle se fait attaquer et tu perds du temps.", "Push a center pawn, bring out knights and bishops, then castle. Don't bring your queen out early: she gets chased and you lose time.")),
        (Tr("Avec les blancs", "As White"), Tr("La partie italienne", "The Italian Game"), Tr("1. e4 e5 2. Cf3 Cc6 3. Fc4. Simple et naturelle : tes pièces visent f7, le point faible des noirs, et tu roques vite.", "1. e4 e5 2. Nf3 Nc6 3. Bc4. Simple and natural: your pieces aim at f7, Black's weak spot, and you castle quickly.")),
        (Tr("Avec les blancs", "As White"), Tr("Le système de Londres", "The London System"), Tr("d4, Ff4, e3, Cf3 et c3 : presque les mêmes coups contre tout. Idéal pour apprendre une seule ouverture.", "d4, Bf4, e3, Nf3 and c3: nearly the same moves against anything. Great if you want to learn a single opening.")),
        (Tr("Avec les noirs", "As Black"), Tr("La Caro-Kann", "The Caro-Kann"), Tr("1. e4 c6 2. d4 d5. Très solide : ton fou de case blanche sort facilement et ton roi reste à l'abri.", "1. e4 c6 2. d4 d5. Very solid: your light-squared bishop gets out easily and your king stays safe.")),
    ]),
    (Tr("Milieu de partie", "Middlegame"), 0xff9f5a, &[
        (Tr("À chaque coup", "Every move"), Tr("Échecs, prises, menaces", "Checks, captures, threats"), Tr("Regarde dans cet ordre ce que tu peux faire, puis ce que l'adversaire peut faire. Ça évite la plupart des grosses erreurs.", "In that order, check what you can do, then what your opponent can do. It prevents most big mistakes.")),
        (Tr("Tactiques", "Tactics"), Tr("Apprends la fourchette et le clouage", "Learn forks and pins"), Tr("La fourchette attaque deux pièces à la fois. Le clouage bloque une pièce devant une plus précieuse. Dix problèmes par jour suffisent pour progresser.", "A fork attacks two pieces at once. A pin freezes a piece in front of a more valuable one. Ten puzzles a day are enough to improve.")),
        (Tr("Sans idée ?", "No plan?"), Tr("Améliore ta pire pièce", "Improve your worst piece"), Tr("Trouve la pièce qui ne sert à rien et donne-lui une bonne case. Les tours aiment les colonnes sans pion.", "Find the piece that does nothing and give it a good square. Rooks love files with no pawns.")),
        (Tr("Temps", "Clock"), Tr("Garde du temps pour la fin", "Save time for the end"), Tr("Joue vite les coups évidents et réfléchis quand la position change : prise, échec ou menace.", "Play obvious moves quickly and think when the position changes: a capture, a check or a threat.")),
    ]),
    (Tr("Finales", "Endgames"), 0xc79bff, &[
        (Tr("À savoir par cœur", "Learn by heart"), Tr("Mat avec la dame ou la tour", "Mate with queen or rook"), Tr("Repousse le roi adverse vers un bord, puis approche ton roi. Avec la dame, vérifie à chaque coup que l'adversaire peut encore jouer : sinon c'est pat, donc nulle.", "Push the enemy king to an edge, then bring your king closer. With a queen, check each time that your opponent still has a legal move: otherwise it's stalemate, a draw.")),
        (Tr("Le roi", "The king"), Tr("Sors ton roi", "Use your king"), Tr("Quand il reste peu de pièces, le roi devient une pièce forte. Amène-le vers le centre et vers les pions.", "Once few pieces are left, the king becomes a strong piece. Bring it to the center and toward the pawns.")),
        (Tr("Pions", "Pawns"), Tr("Pousse le pion passé", "Push the passed pawn"), Tr("Un pion sans pion adverse devant lui ni sur les colonnes voisines doit avancer. Place ta tour derrière lui.", "A pawn with no enemy pawns ahead of it or on the files next to it should advance. Put your rook behind it.")),
        (Tr("Roi contre roi", "King versus king"), Tr("Prends l'opposition", "Take the opposition"), Tr("Place ton roi en face de l'autre, avec une case entre les deux, quand c'est à lui de jouer. Il doit reculer et ton pion passe.", "Put your king opposite the other one with one square between them when it's their turn. It has to give way and your pawn gets through.")),
    ]),
];

const CATS: [&str; 4] = ["", "ouvertures", "milieu", "finales"];

pub fn tips(cat: &str) -> (Vec<(&'static str, &'static str)>, Vec<JeuxSpell>) {
    let i = CATS.iter().position(|c| *c == cat).unwrap_or(0);
    let cats = CATS.iter().zip(&TIPS).map(|(k, t)| (*k, t.0.get())).collect();
    let (_, color, list) = &TIPS[i];
    (cats, list.iter().map(|(kind, name, text)| JeuxSpell { kind: ss(kind), name: ss(name), text: ss(text), color: slint::Color::from_argb_encoded(0xff000000 | color), ..Default::default() }).collect())
}

fn opening(slug: &str) -> String {
    let slug = slug.rsplit('/').next().unwrap_or_default();
    let mut words = vec![];
    for w in slug.split('-').take_while(|w| !w.is_empty() && *w != "with" && !w.starts_with(|c: char| c.is_ascii_digit())) {
        words.push(w.split("...").next().unwrap_or(w));
        if ["Attack", "Defense", "Game", "Opening", "Gambit", "System"].contains(words.last().unwrap()) {
            break;
        }
    }
    words.join(" ")
}

fn end_kind(end: &str) -> &'static str {
    match end {
        "timeout" | "outoftime" => "temps",
        "checkmated" | "mate" => "mat",
        _ => "",
    }
}

fn own_tips(games: &[&Value]) -> Vec<GsLine> {
    let line = |title: &str, sub: String, tone: i32| GsLine { title: ss(title), sub: ss(sub), tone, ..Default::default() };
    let lost: Vec<&&Value> = games.iter().filter(|g| g["result"] == 2).collect();
    let by = |k: &str| lost.iter().filter(|g| g["end"] == k).count();
    let mut out = vec![];
    if lost.len() >= 3 && by("temps") * 3 >= lost.len() {
        out.push(line(tr!("Tu perds au temps", "You lose on time"), tf!("{} défaites sur {}. Essaie une cadence avec des secondes ajoutées, comme 3+2.", "{} losses out of {}. Try a time control with added seconds, like 3+2.", by("temps"), lost.len()), 2));
    }
    if lost.len() >= 3 && by("mat") * 3 >= lost.len() {
        out.push(line(tr!("Protège ton roi", "Protect your king"), tf!("{} défaites sur {} par mat. Roque tôt et garde les pions devant ton roi.", "{} losses out of {} by checkmate. Castle early and keep the pawns in front of your king.", by("mat"), lost.len()), 2));
    }
    let mut all: std::collections::BTreeMap<&str, (usize, usize)> = Default::default();
    for g in games {
        if let Some(o) = g["opening"].as_str().filter(|o| !o.is_empty()) {
            let e = all.entry(o).or_default();
            *e = (e.0 + 1, e.1 + usize::from(g["result"] == 1));
        }
    }
    let often: Vec<_> = all.into_iter().filter(|x| x.1 .0 >= 3).collect();
    let rate = |x: &(&str, (usize, usize))| x.1 .1 as f64 / x.1 .0 as f64;
    if let Some(b) = often.iter().max_by(|x, y| rate(x).total_cmp(&rate(y))).filter(|x| rate(x) >= 0.5) {
        out.push(line(tr!("Ta meilleure ouverture", "Your best opening"), tf!("{} : {} victoires sur {}.", "{}: {} wins out of {}.", b.0, b.1 .1, b.1 .0), 1));
    }
    if let Some(b) = often.iter().min_by(|x, y| rate(x).total_cmp(&rate(y))).filter(|x| rate(x) < 0.4) {
        out.push(line(tr!("Ouverture à revoir", "Opening to work on"), tf!("{} : {} victoires sur {}.", "{}: {} wins out of {}.", b.0, b.1 .1, b.1 .0), 2));
    }
    out
}

pub fn valid(name: &str) -> bool {
    (2..=30).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

pub fn speed(k: &str) -> &'static str {
    match k {
        "bullet" | "ultraBullet" => "Bullet",
        "blitz" => "Blitz",
        "rapid" => tr!("Rapide", "Rapid"),
        "classical" => tr!("Classique", "Classical"),
        "daily" | "correspondence" => tr!("Par correspondance", "Daily"),
        "tactics" | "puzzle" => tr!("Problèmes", "Puzzles"),
        _ => tr!("Variante", "Variant"),
    }
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

pub fn chesscom(player: &Value, stats: &Value, months: &[Value]) -> Value {
    let me = player["username"].as_str().unwrap_or_default().to_lowercase();
    let modes: Vec<Value> = ["rapid", "blitz", "bullet", "daily"]
        .iter()
        .filter_map(|k| {
            let m = &stats[format!("chess_{k}")];
            let r = &m["record"];
            m["last"]["rating"].as_i64().map(|now| json!({"mode": k, "rating": now, "best": m["best"]["rating"], "win": int(&r["win"]), "loss": int(&r["loss"]), "draw": int(&r["draw"])}))
        })
        .collect();
    let mut games: Vec<Value> = months
        .iter()
        .flat_map(|m| m["games"].as_array().into_iter().flatten())
        .filter(|g| g["rules"] == "chess" && g["white"]["result"] != "aborted" && g["black"]["result"] != "aborted")
        .map(|g| {
            let white = g["white"]["username"].as_str().unwrap_or_default().to_lowercase() == me;
            let (mine, foe) = if white { (&g["white"], &g["black"]) } else { (&g["black"], &g["white"]) };
            let end = mine["result"].as_str().unwrap_or_default();
            let result = if end == "win" { 1 } else if DRAWS.contains(&end) { 0 } else { 2 };
            json!({"at": int(&g["end_time"]) * 1000, "mode": g["time_class"], "white": white, "result": result, "rating": mine["rating"], "end": end_kind(end), "opening": opening(g["eco"].as_str().unwrap_or_default()), "foe": foe["username"], "foe_rating": foe["rating"], "pgn": g["pgn"]})
        })
        .collect();
    games.sort_by_key(|g| std::cmp::Reverse(int(&g["at"])));
    let seen: Vec<Value> = games.iter().map(|g| json!({"at": g["at"], "mode": g["mode"], "result": g["result"]})).collect();
    games.truncate(20);
    for g in &mut games {
        g["moves"] = json!(crate::revue::clean(g["pgn"].as_str().unwrap_or_default()));
        g.as_object_mut().map(|o| o.remove("pgn"));
    }
    json!({"seen": seen, "name": player["username"], "avatar": player["avatar"], "title": player["title"], "modes": modes, "games": games})
}

pub fn lichess(user: &Value, lines: &str) -> Value {
    let me = user["id"].as_str().unwrap_or_default();
    let modes: Vec<Value> = ["rapid", "blitz", "bullet", "classical", "correspondence", "puzzle"]
        .iter()
        .filter_map(|k| {
            let m = &user["perfs"][*k];
            (int(&m["games"]) > 0).then(|| json!({"mode": k, "rating": m["rating"], "games": m["games"], "trend": m["prog"]}))
        })
        .collect();
    let games: Vec<Value> = lines
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|g| g["variant"] == "standard" && !["aborted", "created", "started"].contains(&g["status"].as_str().unwrap_or_default()))
        .map(|g| {
            let white = g["players"]["white"]["user"]["id"] == me;
            let (side, other) = if white { ("white", "black") } else { ("black", "white") };
            let (mine, foe) = (&g["players"][side], &g["players"][other]);
            let result = match g["winner"].as_str() {
                Some(w) if w == side => 1,
                Some(_) => 2,
                None => 0,
            };
            json!({"at": g["lastMoveAt"], "mode": g["speed"], "white": white, "result": result, "rating": mine["rating"], "gain": mine["ratingDiff"], "end": end_kind(g["status"].as_str().unwrap_or_default()), "opening": g["opening"]["name"].as_str().map(|n| n.split(':').next().unwrap_or(n)), "foe": foe["user"]["name"], "foe_rating": foe["rating"], "moves": g["moves"]})
        })
        .collect();
    let c = &user["count"];
    json!({"name": user["username"], "title": user["title"], "modes": modes, "games": games, "win": c["win"], "loss": c["loss"], "draw": c["draw"]})
}

pub fn stats(out: &mut GsData, v: &Value, site: &str) {
    let Some(name) = v["name"].as_str() else { return };
    let modes: Vec<&Value> = v["modes"].as_array().into_iter().flatten().collect();
    let games: Vec<&Value> = v["games"].as_array().into_iter().flatten().collect();
    out.name = ss(match v["title"].as_str() {
        Some(t) => format!("{t} {name}"),
        None => name.to_string(),
    });
    out.avatar = ss(v["avatar"].as_str().unwrap_or_default());
    out.note = ss(if site == "lichess" { tr!("Données publiques de Lichess.", "Public data from Lichess.") } else { tr!("Données publiques de Chess.com.", "Public data from Chess.com.") });
    let of = |k: &str| modes.iter().map(|m| int(&m[k])).sum::<i64>();
    let (win, loss, draw) = if v["win"].is_i64() { (int(&v["win"]), int(&v["loss"]), int(&v["draw"])) } else { (of("win"), of("loss"), of("draw")) };
    let total = win + loss + draw;
    out.sub = ss(tf!("{} parties", "{} games", fr(total)));
    let played = |m: &Value| if m["games"].is_i64() { int(&m["games"]) } else { int(&m["win"]) + int(&m["loss"]) + int(&m["draw"]) };
    let Some(main) = modes.iter().filter(|m| m["mode"] != "puzzle").max_by_key(|m| played(m)) else {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie classée", "No rated games")), ss(tr!("Joue une partie classée, puis reviens ici.", "Play a rated game, then come back here.")));
        return;
    };
    out.big = stat(fr(int(&main["rating"])), tf!("Classement {}", "{} rating", speed(main["mode"].as_str().unwrap_or_default())), 0);
    if total > 0 {
        let wr = win as f64 / total as f64;
        out.stats = ms(vec![stat(pct0(wr), tr!("Victoires", "Wins"), good(win >= loss)), stat(pct0(draw as f64 / total as f64), tr!("Nulles", "Draws"), 0), stat(pct0(loss as f64 / total as f64), tr!("Défaites", "Losses"), 0)]);
    }
    out.modes = ms(modes
        .iter()
        .take(4)
        .map(|m| {
            let note = match (m["best"].as_i64(), m["trend"].as_i64()) {
                (Some(b), _) => tf!("record {}", "best {}", fr(b)),
                (_, Some(t)) if t != 0 => format!("{t:+}"),
                _ => tr!("classement", "rating").into(),
            };
            GsMode { title: ss(speed(m["mode"].as_str().unwrap_or_default())), sub: ss(tf!("{} parties", "{} games", fr(played(m)))), value: ss(fr(int(&m["rating"]))), label: ss(note), bar: (int(&m["rating"]) as f32 / 3000.0).min(1.0), ..Default::default() }
        })
        .collect());
    out.strip = ms(games.iter().filter(|g| g["result"] != 0).map(|g| g["result"] == 1).collect());
    crate::revue::keep(&games);
    out.games = ms(games
        .iter()
        .map(|g| {
            let r = int(&g["result"]);
            GsGame {
                title: ss(tf!("Contre {}", "Against {}", g["foe"].as_str().unwrap_or(tr!("un anonyme", "an anonymous player")))),
                sub: ss(format!("{}, {}", speed(g["mode"].as_str().unwrap_or_default()), ago(int(&g["at"])))),
                kda: ss(fr(int(&g["rating"]))),
                kd: ss(tf!("contre {}", "vs {}", fr(int(&g["foe_rating"])))),
                score: ss(match r { 1 => tr!("Victoire", "Victory"), 2 => tr!("Défaite", "Defeat"), _ => tr!("Nulle", "Draw") }),
                result: r as i32,
                result_text: ss(g["gain"].as_i64().map(|x| format!("{x:+}")).unwrap_or_default()),
                route: ss(crate::revue::route(g)),
                ..Default::default()
            }
        })
        .collect());
    let side = |white: bool| {
        let of: Vec<&&Value> = games.iter().filter(|g| g["white"] == white).collect();
        let (n, w) = (of.len(), of.iter().filter(|g| g["result"] == 1).count());
        (n > 0).then(|| GsLine { title: ss(if white { tr!("Avec les blancs", "As white") } else { tr!("Avec les noirs", "As black") }), sub: ss(tf!("{n} parties", "{n} games")), value: ss(pct0(w as f64 / n as f64)), note: ss(tr!("victoires", "wins")), tone: good(w * 2 >= n), bar: w as f32 / n as f32, ..Default::default() })
    };
    let lines: Vec<GsLine> = [side(true), side(false)].into_iter().flatten().collect();
    let own = own_tips(&games);
    let own = (!own.is_empty()).then(|| GsList { title: ss(tr!("Conseils pour toi", "Tips for you")), note: ss(tr!("Tirés de tes dernières parties.", "From your latest games.")), lines: ms(own) });
    if !lines.is_empty() {
        out.right = ms(own.into_iter().chain([GsList { title: ss(tr!("Blancs ou noirs ?", "White or black?")), note: ss(tr!("Sur tes dernières parties.", "Over your latest games.")), lines: ms(lines) }]).collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    #[test]
    fn tips_come_from_real_losses() {
        assert_eq!(opening("https://www.chess.com/openings/Modern-Defense-with-1-e4-2.d4-d6"), "Modern Defense");
        assert_eq!(opening("https://www.chess.com/openings/Nimzowitsch-Larsen-Attack-Modern-Variation...4.e3"), "Nimzowitsch Larsen Attack");
        assert_eq!(opening(""), "");
        let g = |r: i64, end: &str, o: &str| json!({"result": r, "end": end, "opening": o});
        let all = [g(2, "temps", "A"), g(2, "temps", "A"), g(2, "", "A"), g(1, "", "B"), g(1, "", "B"), g(2, "mat", "B")];
        let l = own_tips(&all.iter().collect::<Vec<_>>());
        assert_eq!(l.iter().map(|x| x.title.to_string()).collect::<Vec<_>>(), ["Tu perds au temps", "Ta meilleure ouverture", "Ouverture à revoir"]);
        assert!(own_tips(&[]).is_empty());
        for c in CATS {
            assert!(tips(c).1.len() >= 4);
        }
    }

    #[test]
    fn both_sites_give_the_same_page() {
        let side = |n: &str, r: i64, end: &str| json!({"username": n, "rating": r, "result": end});
        let months = [json!({"games": [
            {"end_time": 5, "rules": "chess", "time_class": "blitz", "white": side("Moi", 1200, "win"), "black": side("Lui", 1100, "resigned")},
            {"end_time": 9, "rules": "chess", "time_class": "blitz", "white": side("Lui", 1100, "stalemate"), "black": side("Moi", 1201, "stalemate")},
            {"end_time": 9, "rules": "chess960", "time_class": "blitz", "white": side("Lui", 1100, "win"), "black": side("Moi", 1201, "timeout")}
        ]})];
        let a = chesscom(&json!({"username": "moi"}), &json!({"chess_blitz": {"last": {"rating": 1201}, "best": {"rating": 1300}, "record": {"win": 6, "loss": 3, "draw": 1}}}), &months);
        assert_eq!((a["games"][0]["result"].as_i64(), a["games"][1]["result"].as_i64(), a["games"].as_array().unwrap().len()), (Some(0), Some(1), 2));
        let mut out = GsData::default();
        stats(&mut out, &a, "chesscom");
        assert_eq!((out.games.row_count(), out.modes.row_count(), out.strip.row_count(), out.right.row_data(0).unwrap().lines.row_count()), (2, 1, 1, 2));
        assert_eq!(out.stats.row_data(0).unwrap().value, "60%");
        let who = |id: &str, r: i64, d: i64| json!({"user": {"id": id, "name": id}, "rating": r, "ratingDiff": d});
        let line = json!({"variant": "standard", "speed": "rapid", "lastMoveAt": 7, "winner": "black", "players": {"white": who("moi", 1500, -6), "black": who("lui", 1520, 6)}}).to_string();
        let b = lichess(&json!({"id": "moi", "username": "Moi", "perfs": {"rapid": {"games": 4, "rating": 1500, "prog": -6}}, "count": {"win": 1, "loss": 3, "draw": 0}}), &format!("{line}\n\n"));
        let mut out = GsData::default();
        stats(&mut out, &b, "lichess");
        let g = out.games.row_data(0).unwrap();
        assert_eq!((g.result, g.result_text.as_str(), out.name.as_str()), (2, "-6", "Moi"));
        assert!(valid("Magnus-1_x") && !valid("a/../b") && !valid("é é"));
        stats(&mut GsData::default(), &Value::Null, "");
    }
}
