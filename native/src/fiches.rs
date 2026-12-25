use crate::{ms, opt, ss, store, App, JeuxCard, JeuxData};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const KEY: &str = "rw-fiches";
const MAX: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub id: i64,
    pub game: String,
    pub name: String,
}

fn all() -> Vec<Sheet> {
    store::load(KEY).unwrap_or_default()
}

pub fn file(id: &str) -> Option<PathBuf> {
    let id: i64 = id.parse().ok()?;
    Some(store::data_dir().join("fiches").join(format!("{id}.jpg")))
}

pub fn is(view: &str) -> bool {
    ["v-fiches", "c-fiches", "v-fiches-fiche", "c-fiches-fiche"].contains(&view)
}

fn game(view: &str) -> &'static str {
    if view.starts_with("v-") { "valo" } else { "cs2" }
}

fn found<'a>(list: &'a [Sheet], game: &str, q: &str) -> Vec<&'a Sheet> {
    let q = crate::text::fold(q);
    list.iter().rev().filter(|s| s.game == game).filter(|s| { let name = crate::text::fold(&s.name); q.split_whitespace().all(|w| name.contains(w)) }).collect()
}

pub fn page(view: &str, id: i64, q: &str, armed: bool) -> JeuxData {
    let list = all();
    let mut out = JeuxData { title: ss(tr!("Mes fiches", "My sheets")), ..Default::default() };
    if view.ends_with("-fiche") {
        let Some(s) = list.iter().find(|s| s.id == id) else {
            out.error = ss(tr!("Cette fiche n'existe plus.", "This sheet no longer exists."));
            return out;
        };
        out.title = ss(&s.name);
        out.rename = true;
        out.picture = ss(format!("fiche:{id}"));
        out.actions = ms(vec![opt("fiche-sup", if armed { tr!("Confirmer : supprimer la fiche", "Confirm: delete this sheet") } else { tr!("Supprimer", "Delete") }, armed)]);
        return out;
    }
    let mine = game(view);
    if !list.iter().any(|s| s.game == mine) {
        out.empty = ss(tr!("Aucune fiche pour l'instant", "No sheets yet"));
        out.error = ss(tr!("Ajoute une capture d'écran de ton lineup ou de ta grenade, puis écris comment la lancer. Kairo en garde une copie sur ce PC.", "Add a screenshot of your lineup or grenade, then write how to throw it. Kairo keeps a copy on this PC."));
        out.button = ss(tr!("Ajouter une capture", "Add a screenshot"));
        out.key = ss("fiche-plus");
        return out;
    }
    out.text = ss(tr!("Tes lineups et tes grenades. Écris la carte dans le titre pour les retrouver.", "Your lineups and grenades. Put the map in the title to find them again."));
    out.search = true;
    out.actions = ms(vec![opt("fiche-plus", tr!("Ajouter une capture", "Add a screenshot"), false)]);
    out.cards = ms(found(&list, mine, q).into_iter().map(|s| JeuxCard { image: ss(format!("fiche:{}", s.id)), title: ss(&s.name), color: slint::Color::from_argb_encoded(0xff262d44), route: ss(format!("go:{view}-fiche/{}", s.id)), ..Default::default() }).collect());
    out
}

fn keep(from: &Path, to: &Path) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|e| e.to_string())?;
    let im = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let im = if im.width() > 1920 || im.height() > 1920 { im.resize(1920, 1920, image::imageops::FilterType::Triangle) } else { im };
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    im.to_rgb8().save_with_format(to, image::ImageFormat::Jpeg).map_err(|e| e.to_string())
}

pub fn picked() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("KAIRO_FICHE") {
        return Some(p.into());
    }
    if crate::net::readonly() {
        return None;
    }
    rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp"]).pick_file()
}

pub fn action(a: &mut App, key: &str) -> bool {
    let view = a.page();
    if !is(&view) {
        return false;
    }
    let id = a.jeux.id();
    if key == "fiche-plus" {
        let Some(from) = picked() else { return true };
        let mut list = all();
        if list.len() >= MAX {
            a.toast(tf!("{MAX} fiches au plus : supprimes-en une d'abord", "{MAX} sheets at most: delete one first"));
            return true;
        }
        let id = list.iter().map(|s| s.id + 1).max().unwrap_or(1).max(crate::text::now_ms());
        match file(&id.to_string()).ok_or_else(String::new).and_then(|to| keep(&from, &to)) {
            Ok(()) => {
                list.push(Sheet { id, game: game(&view).into(), name: from.file_stem().map(|n| n.to_string_lossy().chars().take(120).collect()).unwrap_or_default() });
                store::save(KEY, &list);
                a.go(&format!("{}-fiche/{id}", view.trim_end_matches("-fiche")));
            }
            Err(e) => a.toast(tf!("Image illisible : {e}", "Can't read the image: {e}")),
        }
        return true;
    }
    if let Some(name) = key.strip_prefix("fiche-nom:") {
        let mut list = all();
        if let Some(s) = list.iter_mut().find(|s| s.id == id).filter(|_| !name.trim().is_empty()) {
            s.name = name.trim().chars().take(300).collect();
            store::save(KEY, &list);
            crate::page_jeux::render(a);
        }
        return true;
    }
    if key != "fiche-sup" {
        return false;
    }
    if !a.jeux.arm() {
        crate::page_jeux::render(a);
        return true;
    }
    let mut list = all();
    list.retain(|s| s.id != id);
    store::save(KEY, &list);
    if let Some(p) = file(&id.to_string()) {
        let _ = std::fs::remove_file(p);
    }
    a.toast(tr!("Fiche supprimée", "Sheet deleted"));
    a.go(view.trim_end_matches("-fiche"));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_are_found_by_words() {
        let s = |id, game: &str, name: &str| Sheet { id, game: game.into(), name: name.into() };
        let list = [s(1, "cs2", "Mirage fumée fenêtre"), s(2, "valo", "Ascent Sova A"), s(3, "cs2", "Mirage molotov A")];
        let ids = |g: &str, q: &str| found(&list, g, q).iter().map(|x| x.id).collect::<Vec<_>>();
        assert_eq!((ids("cs2", ""), ids("cs2", "fenetre MIRAGE"), ids("valo", "mirage")), (vec![3, 1], vec![1], vec![]));
    }

    #[test]
    fn screenshots_are_copied_small() {
        let dir = std::env::temp_dir().join(format!("kairo-fiches-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("a.png"), dir.join("copie").join("b.jpg"));
        image::RgbaImage::new(2560, 1440).save(&from).unwrap();
        keep(&from, &to).unwrap();
        let im = image::open(&to).unwrap();
        assert_eq!((im.width(), im.height()), (1920, 1080));
        std::fs::write(&from, "non").unwrap();
        assert!(keep(&from, &to).is_err());
        assert!(file("../x").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
