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

Rub19 a donné son accord pour publier la 0.7.2 le 25 décembre 2026. Il ne manque que la clé de signature : sans elle, les Kairo déjà installés refusent la mise à jour.

**Le plus simple** : suivre « signer une version publique » dans le `README.md` du dépôt privé `Rub19/kairo-prive`. Sur le PC qui a la clé, l'enregistrer une fois comme secret chiffré ; GitHub compile et signe ensuite tout seul. Ne jamais mettre le fichier de la clé dans un dépôt, même privé.

**Ou tout faire sur le PC qui a la clé :**

1. Vérifier que `kairo-updater.key` est dans le dossier `.tauri` du compte Windows. Elle n'est pas sur le PC où ce travail a été fait.
2. `git fetch`, puis `git switch refonte-lol` et `git pull`.
3. À la racine : `npm install`, pour l'outil de signature.
4. Dans `native` : `cargo test`.
5. Dans `native` : `powershell -NoProfile -ExecutionPolicy Bypass -File release.ps1 -Notes "…"`. Les textes sont dans `native/CHANGELOG.md`, version 0.7.2. Changer la date en haut du bloc.
6. Essayer l'installeur sur ce PC.
7. Avec l'accord de Rub19, créer la version `v0.7.2` sur GitHub avec les mêmes fichiers que la 0.7.1 : l'installeur, sa signature, `latest.json` et une copie de l'installeur nommée `Kairo-Setup.exe`. Le bouton de téléchargement du site et du README a besoin de cette copie.
8. Vérifier que `releases/latest/download/latest.json` donne bien 0.7.2, puis qu'une 0.7.1 installée se met à jour.

## 2. Mettre le site en ligne

Le site est en ligne depuis le 26 décembre 2026, avec la base `kairo-stats` et les clés. Il reste, dans le dossier `site` :

1. Ouvrir la page admin : il manque le secret `ADMIN_KEY` sur le Worker `kairo`. Tant qu'il n'existe pas, `/admin` reste fermé.
   - Vérifier d'abord s'il est déjà là : `npx wrangler secret list --name kairo`.
   - S'il manque, donner cette commande à Rub19, qui la lance lui-même dans PowerShell. Elle crée un mot de passe au hasard, le copie et l'envoie à Cloudflare sans l'afficher :

     ```powershell
     $k = [guid]::NewGuid().ToString('N'); Set-Clipboard $k; $k | npx wrangler secret put ADMIN_KEY --name kairo
     ```

   - Rub19 colle ensuite le mot de passe dans son gestionnaire de mots de passe, puis essaie https://kairo.ethone.dev/admin.
   - Ne jamais écrire ce mot de passe dans un fichier, un dépôt (même privé) ou une conversation. S'il est perdu, relancer la commande.

Pour une mise à jour : `node tools/test.mjs`, puis `wrangler deploy` avec l'accord de Rub19. Pas de tâche programmée : le compte gratuit en a déjà 5, donc le site efface lui-même les vieux compteurs.

À compléter dans `site/public/legal.js` :

- Le téléphone de l'hébergeur Cloudflare, non trouvé.
- L'identité de l'éditeur, si Kairo rapporte de l'argent un jour.
- Si possible, une relecture par une personne du métier : ces pages réduisent les risques, elles ne les suppriment pas.

## 3. Joueurs VALORANT masqués

Fait : le rang, le niveau, la forme, les stats et les groupes devinés d'un joueur masqué ne s'affichent plus, et Kairo ne les demande plus. Le nom reste caché.

La version personnelle de Rub19 se prépare avec le dépôt privé `Rub19/kairo-prive` : lire son `README.md`. Elle ne se publie pas.

## 4. Autres points à décider, règles de Riot

Détail dans `docs/OVERLAYS.md`. Seul le point 2 a été corrigé.

1. VALORANT : le rang et les stats des autres joueurs de la partie s'affichent sans leur accord, alors que Riot le demande.
2. League : un nom caché par le mode streamer reste caché (« Nom non affiché »). C'est corrigé dans le code, à vérifier avec le vrai client.
3. Vérifier si Kairo est enregistré sur le portail développeur de Riot.

## 5. À vérifier

- Les nouveaux overlays et les rôles ennemis dans une vraie partie de League.
- Les joueurs masqués dans une vraie partie de VALORANT.
- Logo choisi dans Paramètres, Apparence : regarder la barre des tâches et l'icône près de l'heure sur une vraie session Windows.
- Thème de Noël : il s'enlève tout seul le 7 janvier 2027 (`festive` dans `native/src/welcome.rs`). Rien à publier ce jour-là, mais la version 0.7.2 doit être installée avant.
- Échiquier (`native/src/echiquier.rs`) : il ne lit jamais une partie en ligne. Ne pas ajouter d'aide en direct sur Chess.com ou Lichess, c'est de la triche contre un joueur.
- Rush Classé, le jour où la saison 2027 ouvre : la date exacte n'est pas annoncée, `native/src/saison.rs` suppose le 7 janvier 2027. Changer `START` dès que Riot la donne, et vérifier les 15 victoires et l'honneur 3.
- Annonces vocales (`native/src/voix.rs`) : la voix de Windows n'a jamais été écoutée en vraie partie. Coupées par défaut.
- Alerte de boutique Fortnite, sauvegarde et restauration sur un deuxième PC, limite de temps de jeu : à essayer une fois en vrai.
- Rocket League avec le vrai jeu. Le code a été essayé avec un faux jeu, `native/tools/faux_rocket.py`, et le scénario `native/e2e/rocket.txt` (`KAIRO_RL_DIR` indique le faux dossier de réglages). À confirmer : le fichier modifié (`TAStatsAPI.ini` s'il existe, sinon `DefaultStatsAPI.ini`), le port 49123, le fait qu'une mise à jour du jeu ne remette pas le réglage à zéro, et les noms des arènes. La [page officielle](https://www.rocketleague.com/en/developer/stats-api) refuse la lecture automatique : la relire dans un navigateur, conditions d'utilisation comprises, avant de publier.
- L'heure exacte du début de la saison 2027. Le code prend le 7 janvier 2027 à minuit.
- La mémoire, comparée à la 0.7.1. Maximum vu pendant les essais : 245 Mo, en version de développement.
- La tier list par rang : elle demande les chiffres à OP.GG champion par champion. Vérifier que c'est accepté.

## 6. Idées pas commencées

La liste complète, 50 idées triées avec leurs sources : `docs/IDEES.md`.

- Lineups VALORANT et fiche joueur Counter-Strike 2.
- Overlay TFT : fiche de composition choisie avant la partie, recettes d'objets.
- PUBG : la clé est un secret du Worker `kairo` et le site répond. Ne jamais l'écrire dans un dépôt, même privé. Limite de 10 demandes par minute pour tout le monde (4 par joueur, réponse gardée 30 minutes) : demander plus à PUBG.
- Suivre la refonte de League annoncée pour 2027 : elle change le client dont Kairo dépend.
