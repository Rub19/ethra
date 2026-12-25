# Reprise de Kairo

État du 25 décembre 2026. Tout le code est sur GitHub, branche `refonte-lol`. Aucune version n'est publiée et le site en ligne n'est pas à jour.

Pour Rub19 : une fois sur l'autre PC, dis à Claude « ouvre `docs/RESTE-A-FAIRE.md` du dépôt Rub19/kairo, branche `refonte-lol`, et branche tout ».

## Consignes pour Claude

- Lire d'abord `HANDOFF-RUST.md` : aucun commentaire dans le code, français simple, commits au nom de Rub19, sans coauteur.
- Demander à Rub19 avant de publier la version et avant de mettre le site en ligne.
- Ne jamais afficher ni envoyer sur GitHub la clé de signature, la clé d'admin ou `site/.dev.vars`.
- Dans les essais, ne rien écrire dans les vrais clients de jeu : `KAIRO_READONLY=1` et `KAIRO_OFFSCREEN=1`.
- Ne jamais recréer un dépôt nommé `ethra` : les anciennes versions de Kairo passent par sa redirection.

## 1. Publier la version, avant le 6 janvier 2027

La saison 2026 de League finit le 6 janvier 2027 à 23 h 59. Le rang 2026 d'un joueur n'est gardé que s'il ouvre la nouvelle version avec League lancé avant cette date.

1. Vérifier que `kairo-updater.key` est dans le dossier `.tauri` du compte Windows. Elle n'est pas sur le PC où ce travail a été fait.
2. `git fetch`, puis `git switch refonte-lol` et `git pull`.
3. À la racine : `npm install`, pour l'outil de signature.
4. Dans `native` : `cargo test`.
5. Dans `native` : `powershell -NoProfile -ExecutionPolicy Bypass -File release.ps1 -Notes "…"`. Les textes sont dans `native/CHANGELOG.md`, version 0.7.2. Changer la date en haut du bloc.
6. Essayer l'installeur sur ce PC.
7. Avec l'accord de Rub19, créer la version `v0.7.2` sur GitHub avec les mêmes fichiers que la 0.7.1 : l'installeur, sa signature, `latest.json` et une copie de l'installeur nommée `Kairo-Setup.exe`. Le bouton de téléchargement du site et du README a besoin de cette copie.
8. Vérifier que `releases/latest/download/latest.json` donne bien 0.7.2, puis qu'une 0.7.1 installée se met à jour.

## 2. Mettre le site en ligne

À faire dans le dossier `site`.

1. `wrangler login`
2. `wrangler d1 create kairo-stats`, puis mettre l'identifiant reçu à la place de `A_REMPLACER` dans `wrangler.jsonc`.
3. `wrangler d1 migrations apply kairo-stats --remote`
4. `wrangler secret put ADMIN_KEY` : Rub19 tape lui-même une clé d'au moins 16 caractères.
5. `node tools/test.mjs`
6. Avec l'accord de Rub19 : `wrangler deploy`
7. Vérifier `/admin`, `/confidentialite`, `/cookies` et `/mentions-legales` sur kairo.ethone.dev.

À compléter dans `site/public/legal.js` :

- Une adresse e-mail de contact, à demander à Rub19. Pour l'instant la page renvoie vers GitHub, qui est public.
- Le téléphone de l'hébergeur Cloudflare, non trouvé.
- L'identité de l'éditeur, si Kairo rapporte de l'argent un jour.
- Si possible, une relecture par une personne du métier : ces pages réduisent les risques, elles ne les suppriment pas.

## 3. Joueurs VALORANT masqués

Fait : le rang, le niveau, la forme, les stats et les groupes devinés d'un joueur masqué ne s'affichent plus, et Kairo ne les demande plus. Le nom reste caché.

La version personnelle de Rub19 se prépare avec le dépôt privé `Rub19/kairo-prive` : lire son `README.md`. Elle ne se publie pas.

## 4. Autres points à décider, règles de Riot

Détail dans `docs/OVERLAYS.md`. Rien n'a été changé sur ces points.

1. VALORANT : le rang et les stats des autres joueurs de la partie s'affichent sans leur accord, alors que Riot le demande.
2. League : un nom caché par le mode streamer pourrait être retrouvé et affiché. À vérifier avec le vrai client.
3. Vérifier si Kairo est enregistré sur le portail développeur de Riot.

## 5. À vérifier

- Les nouveaux overlays et les rôles ennemis dans une vraie partie de League.
- Les joueurs masqués dans une vraie partie de VALORANT.
- Rocket League avec le vrai jeu. Le code a été essayé avec un faux jeu, `native/tools/faux_rocket.py`, et le scénario `native/e2e/rocket.txt` (`KAIRO_RL_DIR` indique le faux dossier de réglages). À confirmer : le fichier modifié (`TAStatsAPI.ini` s'il existe, sinon `DefaultStatsAPI.ini`), le port 49123, le fait qu'une mise à jour du jeu ne remette pas le réglage à zéro, et les noms des arènes. La [page officielle](https://www.rocketleague.com/en/developer/stats-api) refuse la lecture automatique : la relire dans un navigateur, conditions d'utilisation comprises, avant de publier.
- L'heure exacte du début de la saison 2027. Le code prend le 7 janvier 2027 à minuit.
- La mémoire, comparée à la 0.7.1. Maximum vu pendant les essais : 245 Mo, en version de développement.
- La tier list par rang : elle demande les chiffres à OP.GG champion par champion. Vérifier que c'est accepté.

## 6. Idées pas commencées

La liste complète, 50 idées triées avec leurs sources : `docs/IDEES.md`.

- Lineups VALORANT et fiche joueur Counter-Strike 2.
- Overlay TFT : fiche de composition choisie avant la partie, recettes d'objets.
- PUBG (clé gratuite à créer). Étude dans `docs/JEUX.md`.
- Suivre la refonte de League annoncée pour 2027 : elle change le client dont Kairo dépend.
