# Ce qui manque

État du 24 décembre 2026. Le travail a été arrêté en cours de route. Tout est sur GitHub, rien n'est fusionné entre les branches, aucune version n'est publiée.

## À faire avant le 6 janvier 2027

La saison 2026 de League finit le 6 janvier 2027 à 23 h 59. Pour garder le rang 2026 d'un joueur, il faut que la nouvelle version soit publiée avant, et qu'il ouvre Kairo avec League lancé avant cette date.

1. Copier la clé de signature `kairo-updater.key` depuis l'autre PC vers `C:\Users\storm\.tauri\`. Ne jamais la mettre sur GitHub.
2. Finir la branche `refonte-lol` (voir plus bas).
3. Publier la version.

## Les branches

| Branche | Contenu | État |
|---|---|---|
| `refonte-lol` | Saison 2027, dépôt renommé, page admin, pages légales | Site testé sur ce PC. App : 210 tests sur 211, voir plus bas |
| `idees-valorant` | Sensibilité et viseurs VALORANT, visée après la partie, rôles ennemis en sélection | Code écrit, jamais vu à l'écran |
| `contenu-lol` | Tier list par rang, builds personnels, images plus nettes | Code écrit et compilé, retouché depuis, captures non relues |
| `autres-jeux` | Dota 2, étude `docs/JEUX.md` | Code écrit, jamais vu à l'écran |
| `overlays` | Objectif en direct, carnet de duel, build fixe, étude `docs/OVERLAYS.md` | Code écrit, jamais vu à l'écran |

Une série de tests a fini avec 211 réussis et 0 échec dans une des quatre dernières branches, mais je n'ai pas pu retrouver laquelle. Il faut donc relancer les tests dans chacune.

## `refonte-lol`

- Relancer `cargo test`. Le seul échec était `wide_images_stay_sharp`, un vieux test d'image. Il est corrigé, mais pas relancé.
- Regarder le profil à l'écran avec une fausse remise à zéro (`KAIRO_FAKE_SEASON`). Jamais fait.
- Vérifier l'heure exacte du début de la saison 2027. Riot ne l'avait pas donnée : le code prend le 7 janvier 2027 à minuit.

## Réunir les autres branches

Pour chacune : relire le code, lancer les tests, regarder l'écran, ajouter les textes dans `CHANGELOG.md` et `CHANGELOG.en.md`, puis fusionner dans `refonte-lol`.

- Conflits probables : `main.rs`, `images.rs`, `data.slint`, `page_builds.rs`, `page_misc.rs`, `ethra.po`.
- `wide_images_stay_sharp` peut échouer dans les autres branches tant que la correction de `refonte-lol` n'y est pas.
- Tier list par rang : elle demande les chiffres à OP.GG champion par champion. Vérifier que ça reste rapide et accepté par OP.GG.
- Dota 2 : ajouter OpenDota et Valve à la page de confidentialité du site.

## Mettre le site en ligne

Le site avec la page admin et les pages légales n'est pas encore sur kairo.ethone.dev.

1. `wrangler login`
2. Dans `site` : `wrangler d1 create kairo-stats`, puis mettre l'identifiant reçu à la place de `A_REMPLACER` dans `wrangler.jsonc`.
3. `wrangler d1 migrations apply kairo-stats --remote`
4. `wrangler secret put ADMIN_KEY`, avec une clé d'au moins 16 caractères choisie par toi.
5. `wrangler deploy`

À compléter dans les pages légales :

- Une adresse e-mail de contact. Pour l'instant, la page renvoie vers GitHub, qui est public.
- Le téléphone de l'hébergeur Cloudflare, non trouvé.
- Ton identité, si Kairo rapporte de l'argent un jour.
- Une relecture par une personne du métier. Ces pages réduisent les risques, elles ne garantissent pas l'absence de problème.

## À décider : règles de Riot

L'étude `docs/OVERLAYS.md` (branche `overlays`) signale des points déjà présents dans Kairo. Rien n'a été changé.

1. VALORANT : le rang et les stats des 10 joueurs sont affichés sans leur accord, alors que Riot le demande.
2. VALORANT : le nom d'un joueur masqué est caché, mais ses stats restent visibles.
3. League : un nom caché par le mode streamer pourrait être retrouvé et affiché. À vérifier avec le vrai client.
4. Vérifier si Kairo est enregistré sur le portail développeur de Riot.

## Idées pas commencées

- Lineups VALORANT et fiche joueur Counter-Strike 2 : aucun code trouvé dans `idees-valorant`.
- Overlay TFT : fiche de composition choisie avant la partie, recettes d'objets.
- Rocket League en direct, puis PUBG (clé gratuite à créer).
- Suivre la refonte de League annoncée pour 2027 : elle change le client dont Kairo dépend.
