use crate::store::{get, set, settings};
use crate::{ms, ss, App, Opt};

const DONE: &str = "rw-onboarded";
const RIOT: &str = "rw-riot-id";
const STEPS: i32 = 5;

pub fn start(a: &mut App, force: bool) {
    if !force && (get(DONE).is_some() || std::env::var("KAIRO_E2E").is_ok() || std::env::var("KAIRO_SCRIPT").is_ok()) {
        return;
    }
    let mut d = a.data().get_onboard();
    d.show = true;
    d.step = 0;
    d.riot = ss(get(RIOT).unwrap_or_default());
    a.data().set_onboard(d);
    render(a);
}

pub fn render(a: &mut App) {
    let mut d = a.data().get_onboard();
    if !d.show {
        return;
    }
    let s = settings();
    let o = |key: &str, label: &str, sub: &str, on: bool| Opt { key: ss(format!("ob-set:{key}")), label: ss(label), sub: ss(sub), on, ..Default::default() };
    d.steps = STEPS;
    match &a.self_ {
        Some(me) => {
            d.detected = true;
            d.name = ss(&me.game_name);
            d.tag = ss(format!("#{}", me.tag_line));
            d.icon = ss(a.d.as_ref().map(|dd| crate::lol::img_icon(dd, me.profile_icon_id)).unwrap_or_default());
        }
        None => d.detected = false,
    }
    d.riot_ok = valid(&d.riot);
    d.riot_game = ["lol", "tft", "valo"].contains(&a.game.as_str());
    d.game = ss(&a.game);
    d.runes = ms(vec![
        o("autoAccept", tr!("Accepter la partie", "Accept the game"), tr!("Dès qu'une partie League est trouvée. Tu as 2 secondes pour refuser.", "As soon as a League game is found. You have 2 seconds to decline."), s.auto_accept),
        o("autoRunes", tr!("Importer les runes", "Import runes"), tr!("Une page « Kairo » dès que tu verrouilles ton champion.", "A \"Kairo\" page as soon as you lock in your champion."), s.auto_runes),
        o("autoSpells", tr!("Importer les sorts", "Import spells"), tr!("Les sorts les plus joués avec ce champion.", "The most played spells with this champion."), s.auto_spells),
        o("autoItems", tr!("Créer l'item set", "Create the item set"), tr!("Ton build dans la boutique en jeu.", "Your build in the in-game shop."), s.auto_items),
    ]);
    d.overlays = ms(vec![
        o("ovEnabled", tr!("Activer les overlays", "Turn on overlays"), tr!("Ctrl Maj O les montre ou les cache, même en jeu.", "Ctrl Shift O shows or hides them, even in game."), s.ov_enabled),
        o("ovLoading", tr!("Écran de chargement", "Loading screen"), tr!("League : les 10 joueurs en grand, avec leur rang.", "League: all 10 players in large, with their rank."), s.ov_loading),
        o("ovTimers", tr!("Timers des objectifs", "Objective timers"), tr!("League : dragon, Nashor et inhibiteurs.", "League: dragon, Baron and inhibitors."), s.ov_timers),
        o("ovValo", tr!("Joueurs de la partie", "Players in the game"), tr!("VALORANT : rang, winrate et forme de chacun.", "VALORANT: everyone's rank, win rate and form."), s.ov_valo),
    ]);
    let (installed, on) = crate::clips::status();
    d.clip_installed = installed;
    d.clip_state = ss(match (installed, on) {
        (_, true) => tr!("Ethone Clip est lancé : tes parties sont déjà enregistrées.", "Ethone Clip is running: your games are already recorded."),
        (true, false) => tr!("Ethone Clip est installé. Ouvre-le pour enregistrer tes parties.", "Ethone Clip is installed. Open it to record your games."),
        _ => tr!("Ethone Clip n'est pas installé. Tu pourras l'ajouter plus tard depuis la page Clips.", "Ethone Clip isn't installed. You can add it later from the Clips page."),
    });
    a.data().set_onboard(d);
}

pub fn valid(id: &str) -> bool {
    id.split_once('#').is_some_and(|(n, t)| (3..=16).contains(&n.trim().chars().count()) && (2..=5).contains(&t.trim().chars().count()))
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "onboard" {
        start(a, true);
        return true;
    }
    if !key.starts_with("ob-") {
        return false;
    }
    let mut d = a.data().get_onboard();
    if let Some(k) = key.strip_prefix("ob-set:") {
        let mut s = settings();
        crate::page_misc::toggle_setting(&mut s, k);
        crate::store::save_settings(&s);
        crate::apply_look(&a.ui);
    } else if let Some(g) = key.strip_prefix("ob-game:") {
        a.switch_game(g);
    } else if let Some(t) = key.strip_prefix("ob-riot:") {
        d.riot = ss(t);
    } else {
        match key {
            "ob-next" if d.step == 1 && !d.detected && !d.riot.is_empty() && !valid(&d.riot) => {}
            "ob-next" if d.step + 1 < STEPS => {
                if d.step == 1 && !d.detected && valid(&d.riot) {
                    crate::public::use_id(a, "lol", d.riot.trim());
                    crate::public::use_id(a, "valo", d.riot.trim());
                }
                d.step += 1;
            }
            "ob-prev" if d.step > 0 => d.step -= 1,
            "ob-done" | "ob-skip" => {
                d.show = false;
                set(DONE, "1".to_string());
                a.reload();
            }
            _ => {}
        }
    }
    a.data().set_onboard(d);
    render(a);
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn riot_id() {
        assert!(super::valid("Rub19#EUW"));
        assert!(!super::valid("Rub19"));
        assert!(!super::valid("ab#EUW"));
        assert!(!super::valid("Rub19#E"));
    }
}
