use crate::lol::img_champ;
use crate::{nav, ss, store, App, Theme, TopTab, GEAR, PROFIL, VERSUS};
use slint::ComponentHandle;

pub const MAX: usize = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot {
    pub stack: Vec<String>,
    pub at: usize,
    pub pinned: bool,
}

pub fn saved(first: &str) -> (Vec<Slot>, usize) {
    let (list, tab) = store::load::<(Vec<(String, bool)>, usize)>("rw-tabs").unwrap_or_default();
    restore(list, tab, first)
}

fn restore(list: Vec<(String, bool)>, tab: usize, first: &str) -> (Vec<Slot>, usize) {
    let mut tabs: Vec<Slot> = list.into_iter().filter(|t| !t.0.is_empty()).take(MAX).map(|(r, pinned)| Slot { stack: vec![r], at: 0, pinned }).collect();
    let Some(t) = tabs.get_mut(tab) else { return (vec![], 0) };
    t.stack = vec![first.to_string()];
    (tabs, tab)
}

fn save(a: &mut App) {
    if a.tabs.is_empty() {
        a.tabs.push(Slot { stack: a.stack.clone(), at: a.at, pinned: false });
        a.tab = 0;
    } else {
        a.tabs[a.tab].stack = a.stack.clone();
        a.tabs[a.tab].at = a.at;
    }
}

pub fn openable(route: &str) -> bool {
    ["champion/", "profil/", "v-profil/", "v-agent/", "v-carte/", "v-match/"].iter().any(|p| route.strip_prefix(p).is_some_and(|x| !x.is_empty()))
}

pub fn open_at(pinned: &[bool], active: usize) -> usize {
    (active + 1).max(pinned.iter().filter(|p| **p).count())
}

pub fn pin_to(pinned: &[bool], i: usize) -> usize {
    let before = pinned.iter().enumerate().filter(|(j, p)| **p && *j != i).count();
    before.min(pinned.len().saturating_sub(1))
}

fn flags(a: &App) -> Vec<bool> {
    a.tabs.iter().map(|t| t.pinned).collect()
}

pub fn open_new(a: &mut App, route: &str) {
    save(a);
    if a.tabs.len() >= MAX {
        a.toast(tf!("{MAX} onglets au plus : ferme-en un pour en ouvrir un autre", "{MAX} tabs at most: close one to open another"));
        return;
    }
    let i = open_at(&flags(a), a.tab);
    a.tabs.insert(i, Slot { stack: vec![route.to_string()], at: 0, pinned: false });
    render(a);
}

fn home(game: &str) -> &'static str {
    match game {
        "valo" => "v-accueil",
        g => crate::page_jeux::home(g).unwrap_or("accueil"),
    }
}

fn load(a: &mut App, i: usize) {
    a.tab = i;
    a.stack = a.tabs[i].stack.clone();
    a.at = a.tabs[i].at;
    let page = a.page();
    let owner = if let Some(g) = crate::page_jeux::game_of(&page) { g } else if page.starts_with("v-") { "valo" } else if page.starts_with("t-") { "tft" } else if page == "reglages" || page == "nouveautes" { "" } else { "lol" };
    if !owner.is_empty() && owner != a.game {
        a.game = owner.to_string();
        store::set("rw-game", owner.to_string());
        a.ui.global::<Theme>().set_game(ss(owner));
        a.data().set_game(ss(owner));
        crate::page_misc::render_games(a);
    }
    a.after_nav();
}

pub fn close_index(len: usize, active: usize, closed: usize) -> usize {
    if closed < active {
        active - 1
    } else if closed == active {
        closed.min(len.saturating_sub(2))
    } else {
        active
    }
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "tab-new" {
        save(a);
        if a.tabs.len() >= MAX {
            a.toast(tf!("{MAX} onglets au plus : ferme-en un pour en ouvrir un autre", "{MAX} tabs at most: close one to open another"));
            return true;
        }
        a.tabs.push(Slot { stack: vec![home(&a.game).to_string()], at: 0, pinned: false });
        load(a, a.tabs.len() - 1);
    } else if key == "tab-next" || key == "tab-prev" {
        save(a);
        let n = a.tabs.len();
        let i = if key == "tab-next" { (a.tab + 1) % n } else { (a.tab + n - 1) % n };
        if i != a.tab {
            load(a, i);
        }
    } else if key == "tab-reopen" {
        let Some(t) = a.closed.pop() else {
            a.toast(tr!("Aucun onglet fermé à rouvrir", "No closed tab to reopen"));
            return true;
        };
        save(a);
        if a.tabs.len() >= MAX {
            a.closed.push(t);
            a.toast(tf!("{MAX} onglets au plus : ferme-en un pour en ouvrir un autre", "{MAX} tabs at most: close one to open another"));
            return true;
        }
        a.tabs.push(t);
        load(a, a.tabs.len() - 1);
    } else if key == "tab-close-current" {
        let t = a.tab;
        return action(a, &format!("tab-close:{t}"));
    } else if let Some(i) = key.strip_prefix("tab-close:").and_then(|x| x.parse::<usize>().ok()) {
        save(a);
        if i >= a.tabs.len() {
            return true;
        }
        if a.tabs[i].pinned {
            a.toast(tr!("Onglet épinglé : clic droit dessus pour le détacher, puis ferme-le", "Pinned tab: right-click it to unpin it, then close it"));
            return true;
        }
        a.closed.push(a.tabs[i].clone());
        if a.closed.len() > MAX {
            a.closed.remove(0);
        }
        if a.tabs.len() == 1 {
            a.tabs[0] = Slot { stack: vec![home(&a.game).to_string()], at: 0, pinned: false };
            load(a, 0);
            return true;
        }
        let next = close_index(a.tabs.len(), a.tab, i);
        let was_active = i == a.tab;
        a.tabs.remove(i);
        if was_active {
            load(a, next);
        } else {
            a.tab = next;
            render(a);
        }
    } else if let Some(i) = key.strip_prefix("tab-pin:").and_then(|x| x.parse::<usize>().ok()) {
        save(a);
        if i >= a.tabs.len() {
            return true;
        }
        let active = a.tab;
        let to = pin_to(&flags(a), i);
        let mut t = a.tabs.remove(i);
        t.pinned = !t.pinned;
        let on = t.pinned;
        let to = if on { to } else { flags(a).iter().filter(|p| **p).count() };
        a.tabs.insert(to, t);
        a.tab = if active == i {
            to
        } else {
            let a0 = if active > i { active - 1 } else { active };
            if a0 >= to { a0 + 1 } else { a0 }
        };
        a.toast(if on { tr!("Onglet épinglé : il reste à gauche et ne se ferme plus par erreur", "Pinned tab: it stays on the left and can't be closed by mistake") } else { tr!("Onglet détaché", "Tab unpinned") });
        render(a);
    } else if let Some(r) = key.strip_prefix("tab-open:") {
        open_new(a, r);
    } else if let Some(i) = key.strip_prefix("tab:").and_then(|x| x.parse::<usize>().ok()) {
        save(a);
        if i < a.tabs.len() && i != a.tab {
            load(a, i);
        }
    } else {
        return false;
    }
    true
}

fn label(a: &App, route: &str) -> (String, String, String) {
    let parts: Vec<&str> = route.split('/').collect();
    let page = parts[0];
    let champ = |i: usize| parts.get(i).and_then(|x| x.parse::<i64>().ok()).and_then(|id| a.d.as_ref().and_then(|d| d.champs.get(&id).map(|c| (c.name.clone(), img_champ(d, id)))));
    match page {
        "champion" => champ(1).map(|(n, p)| (n, p, String::new())).unwrap_or(("Champion".into(), String::new(), crate::CHAMPS.into())),
        "matchups" if parts.len() > 1 => champ(1).map(|(n, p)| (format!("{n}, matchups"), p, String::new())).unwrap_or(("Matchups".into(), String::new(), VERSUS.into())),
        "profil" | "v-profil" if parts.len() > 1 => {
            let name = if a.profile.sum.puuid == parts[1] && !a.profile.sum.game_name.is_empty() { a.profile.sum.game_name.clone() } else { tr!("Joueur", "Player").into() };
            (name, String::new(), PROFIL.into())
        }
        "v-agent" => a.valo.d.as_ref().and_then(|d| d.agents.get(*parts.get(1)?)).map(|x| (x.name.clone(), x.icon.clone(), String::new())).unwrap_or(("Agent".into(), String::new(), PROFIL.into())),
        "v-carte" => a.valo.d.as_ref().and_then(|d| d.places.get(*parts.get(1)?)).map(|x| (x.name.clone(), x.icon.clone(), String::new())).unwrap_or((tr!("Carte", "Map").into(), String::new(), crate::MAP.into())),
        "v-equipement" => (tr!("Équipement", "Loadout").into(), String::new(), crate::LAYERS.into()),
        "e-revue" => (tr!("Partie", "Game").into(), String::new(), crate::DECKS.into()),
        "v-maitrise" => (tr!("Maîtrise", "Mastery").into(), String::new(), PROFIL.into()),
        "v-groupe" => (tr!("Groupe", "Party").into(), String::new(), crate::GROUP.into()),
        "v-missions" => ("Missions".into(), String::new(), crate::STAR.into()),
        "v-passe" => (tr!("Passe de combat", "Battle pass").into(), String::new(), crate::CROWN.into()),
        "v-objectifs" => (tr!("Objectifs", "Objectives").into(), String::new(), crate::AIM.into()),
        "d-heros-fiche" => (tr!("Héros", "Hero").into(), String::new(), crate::CHAMPS.into()),
        "o-heros-fiche" => (tr!("Héros", "Hero").into(), String::new(), crate::CHAMPS.into()),
        "r-heros-fiche" => (tr!("Héros", "Hero").into(), String::new(), crate::CHAMPS.into()),
        "a-legendes-fiche" => (tr!("Légende", "Legend").into(), String::new(), crate::CHAMPS.into()),
        "a-armes-fiche" => (tr!("Arme", "Weapon").into(), String::new(), crate::AIM.into()),
        "v-fiches-fiche" | "c-fiches-fiche" => (tr!("Fiche", "Sheet").into(), String::new(), crate::MAP.into()),
        "nouveautes" => (tr!("Nouveautés", "What's new").into(), String::new(), crate::STAR.into()),
        "match" | "v-match" => (tr!("Partie", "Game").into(), String::new(), crate::LIVE.into()),
        "reglages" => {
            let sub = crate::SETTINGS_NAV.iter().find(|x| Some(&x.0) == parts.get(1)).filter(|x| x.0 != "general");
            (sub.map(|x| x.1.get()).unwrap_or(tr!("Paramètres", "Settings")).into(), String::new(), sub.map(|x| x.2).unwrap_or(GEAR).into())
        }
        _ => ["lol", "valo", "tft", "deadlock", "fortnite", "cs2", "apex", "rivals", "dota", "rocket", "echecs", "tetrio"]
            .iter()
            .flat_map(|g| nav(g).iter())
            .find(|x| x.0 == page)
            .map(|x| (x.1.to_string(), String::new(), x.2.to_string()))
            .unwrap_or((page.to_string(), String::new(), String::new())),
    }
}

pub fn render(a: &App) {
    let routes: Vec<String> = if a.tabs.is_empty() {
        vec![a.route()]
    } else {
        a.tabs.iter().enumerate().map(|(i, t)| if i == a.tab { a.route() } else { t.stack[t.at].clone() }).collect()
    };
    let tab = if a.tabs.is_empty() { 0 } else { a.tab };
    let pins = flags(a);
    if !a.tabs.is_empty() {
        let keep = (routes.iter().cloned().zip(pins.iter().copied()).collect::<Vec<_>>(), tab);
        if let Ok(text) = serde_json::to_string(&keep) {
            store::set_later("rw-tabs", text);
        }
    }
    let list = routes
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (title, pic, path) = label(a, r);
            TopTab { title: ss(title), pic: ss(pic), path: ss(path), on: i == tab, pinned: pins.get(i).copied().unwrap_or(false) }
        })
        .collect();
    a.data().set_top_tabs(crate::refill(a.data().get_top_tabs(), list));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_tabs_come_back() {
        let list = vec![("profil".to_string(), true), ("tierlist".to_string(), false)];
        let (tabs, at) = restore(list.clone(), 1, "champions");
        assert_eq!((tabs.len(), at, tabs[0].pinned, tabs[1].stack[0].as_str()), (2, 1, true, "champions"));
        assert_eq!(restore(list, 5, "champions"), (vec![], 0));
        assert_eq!(restore(vec![], 0, "champions"), (vec![], 0));
    }

    #[test]
    fn closing_keeps_a_sane_active_tab() {
        assert_eq!(close_index(3, 2, 0), 1);
        assert_eq!(close_index(3, 1, 1), 1);
        assert_eq!(close_index(3, 2, 2), 1);
        assert_eq!(close_index(3, 0, 2), 0);
        assert_eq!(close_index(2, 0, 0), 0);
    }

    #[test]
    fn new_tabs_open_after_the_pinned_ones() {
        assert_eq!(open_at(&[false, false], 0), 1);
        assert_eq!(open_at(&[true, true, false], 0), 2);
        assert_eq!(open_at(&[true, false, false], 2), 3);
        assert_eq!(pin_to(&[true, false, false], 2), 1);
        assert_eq!(pin_to(&[false, false], 1), 0);
        assert_eq!(pin_to(&[true, true], 0), 1);
        assert!(openable("champion/103/mid") && openable("profil/abc"));
        assert!(!openable("accueil") && !openable("profil/") && !openable("champions"));
    }
}
