use crate::history::toggle_pin;
use crate::lol::*;
use crate::{ms, ss, store, App, FavData, FavItem, FavSection};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const KEY: &str = "rw-favs";

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Fav {
    pub kind: String,
    pub route: String,
    pub title: String,
    pub sub: String,
    pub icon: String,
}

pub fn all() -> Vec<Fav> {
    store::load(KEY).unwrap_or_default()
}

pub fn toggle(list: &mut Vec<Fav>, f: Fav) -> bool {
    match list.iter().position(|x| x.route == f.route) {
        Some(i) => {
            list.remove(i);
            false
        }
        None => {
            list.insert(0, f);
            true
        }
    }
}

pub fn offer(a: &mut App, f: Option<Fav>) {
    a.here = f;
    sync(a);
    crate::tabs::render(a);
}

pub fn sync(a: &App) {
    let d = a.data();
    d.set_fav_show(a.here.is_some());
    d.set_fav_on(a.here.as_ref().is_some_and(|h| all().iter().any(|x| x.route == h.route)));
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "fav-here" {
        let Some(h) = a.here.clone() else { return true };
        let mut list = all();
        let on = toggle(&mut list, h.clone());
        store::save(KEY, &list);
        a.toast(if on { tf!("{} ajouté aux favoris", "{} added to favorites", h.title) } else { tf!("{} retiré des favoris", "{} removed from favorites", h.title) });
        sync(a);
    } else if let Some(r) = key.strip_prefix("unfav:") {
        let mut list = all();
        list.retain(|x| x.route != r);
        store::save(KEY, &list);
        render(a);
        home(a);
    } else if let Some(id) = key.strip_prefix("unfav-c:") {
        crate::page_builds::toggle_fav(id.parse().unwrap_or(0));
        render(a);
    } else if let Some(p) = key.strip_prefix("unpin:") {
        let mut list: Vec<Value> = store::load("rw-pinned").unwrap_or_default();
        toggle_pin(&mut list, p, "");
        store::save("rw-pinned", &list);
        render(a);
    } else {
        return false;
    }
    true
}

pub fn open(a: &mut App) {
    render(a);
    let gen = a.gen;
    crate::spawn(async move {
        if let Ok(d) = ddragon().await {
            crate::on_ui(move |a| {
                a.d = Some(d);
                if a.gen == gen {
                    render(a);
                }
            });
        }
    });
}

fn item(icon: String, title: String, sub: String, route: String, remove: String) -> FavItem {
    FavItem { icon: ss(icon), title: ss(title), sub: ss(sub), route: ss(route), remove: ss(remove) }
}

fn sections(a: &App) -> Vec<(&'static str, Vec<FavItem>)> {
    let favs = all();
    let mut sections = vec![];
    if let Some(d) = a.d.as_ref() {
        let champs: Vec<FavItem> = crate::page_builds::fav_champs().into_iter().filter_map(|id| d.champs.get(&id).map(|c| item(img_champ(d, id), c.name.clone(), c.tags.join(", "), format!("champion/{id}"), format!("unfav-c:{id}")))).collect();
        sections.push(("Champions", champs));
    }
    let pinned: Vec<Value> = store::load("rw-pinned").unwrap_or_default();
    sections.push((
        tr!("Joueurs épinglés", "Pinned players"),
        pinned
            .iter()
            .filter_map(|p| {
                let puuid = p["puuid"].as_str()?;
                Some(item(String::new(), p["name"].as_str().unwrap_or_default().into(), tr!("Joueur", "Player").into(), format!("profil/{puuid}"), format!("unpin:{puuid}")))
            })
            .collect(),
    ));
    for (kind, title) in [("build", "Builds"), ("matchup", "Matchups"), ("match", tr!("Parties", "Games"))] {
        sections.push((title, favs.iter().filter(|f| f.kind == kind).map(|f| item(f.icon.clone(), f.title.clone(), f.sub.clone(), f.route.clone(), format!("unfav:{}", f.route))).collect()));
    }
    sections
}

pub fn home(a: &App) {
    a.data().set_home_favs(ms(sections(a).into_iter().flat_map(|s| s.1).take(5).collect()));
}

pub fn render(a: &mut App) {
    if a.page() != "favoris" {
        return;
    }
    let sections = sections(a);
    let empty = sections.iter().all(|s| s.1.is_empty());
    a.data().set_favs(FavData { empty, sections: ms(sections.into_iter().filter(|s| !s.1.is_empty()).map(|(t, items)| FavSection { title: ss(t), items: ms(items) }).collect()) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_adds_then_removes() {
        let f = Fav { kind: "match".into(), route: "match/1/x".into(), ..Default::default() };
        let mut list = vec![];
        assert!(toggle(&mut list, f.clone()));
        assert_eq!(list.len(), 1);
        assert!(!toggle(&mut list, f));
        assert!(list.is_empty());
    }
}
