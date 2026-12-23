# Refonte LoL de Kairo natif

Branche `refonte-lol`, partie de `claude/rust-natif-2addd3`. Base : Kairo natif (Rust + Slint).
Objectif de Rub19 : les mêmes fonctions qu'Invade (invade.lol, app Tauri installée sur son PC), une organisation proche, mais une DA et un logo propres à Kairo. On ne reprend ni le nom, ni le logo, ni les illustrations d'Invade.
Références : `C:\Claude\refs\invade` (captures envoyées par Rub19). Invade a été parcouru page par page le 17 décembre 2026.

Légende : [ ] à faire, [~] existe déjà dans Kairo et sera refait, [x] fait et vérifié.

## Cadre de l'app

- [~] Barre latérale : Accueil, Profil, Partie en direct (pastille quand une partie tourne), Collection, Méta, Matchups, Favoris, Clips, Overlays, Paramètres dépliables, compte en bas (avatar, Riot ID, rang).
- [x] Onglets en haut comme un navigateur : historique par onglet, +, fermer, Ctrl+T, Ctrl+W, Ctrl+Tab. Clic droit sur un onglet : épinglé (petit, à gauche, ne se ferme plus par erreur), clic droit encore pour le détacher. Clic du milieu ou Ctrl + clic sur un champion ou un joueur : il s'ouvre dans un nouvel onglet en arrière-plan (parcours e2e/details.txt, 42 étapes). Reste : les clips dans un onglet.
- [x] Recherche globale Ctrl+K : joueurs, champions, pages.
- [~] Icônes d'en-tête (fait : favori, thème de Noël, infos, Discord, X, signaler un bug ; en `KAIRO_READONLY` elles affichent un message). Reste : les adresses des liens (vides dans `main.rs`, `LINK_*`, à donner par Rub19). Le thème clair se règle dans Paramètres > Apparence.
- [x] Thème de saison (Noël : neige, guirlande, poro jusqu'au 31 décembre), désactivable.
- [x] Mascotte dans les états vides : petite braise Kairo dessinée en Path (`Mascot` dans `theme.slint`), affichée par `Empty`.

## Premier lancement

- [x] Premier lancement en 5 étapes : compte trouvé dans le client (ou Riot ID à taper), runes/sorts/item set, overlays, Ethone Clip, « Tout est prêt ». « Passer », Échap, et « Revoir » dans les Paramètres.
- [x] Fenêtre de bienvenue au lancement : grande illustration du champion le plus joué, icône, Riot ID, rang et LP, « C'est moi », « Pas vous ? ».
- [ ] Runes : aperçu de la sélection des champions avec import des runes, sorts d'invocateur, champions conseillés.
- [ ] Overlays : aperçu en jeu avec cases Objectifs, Performances, Ordre d'achat, Prochaine compétence, Timers de la minicarte, et onglets En jeu, Tab, Alt+X, Écran de chargement, ARAM.
- [ ] Clips : enregistrer mes parties, qualité, garder (temps forts, les deux, partie entière), moments, raccourci, stockage.
- [ ] Fin : « Tout est prêt », entrer dans Kairo.

## Accueil

- [x] Filtres de file : toutes, Solo/Duo, Flex, Normale, ARAM. « 20 dernières parties ».
- [x] Bandeau Wrapped de l'année avec « Regarder » (en décembre et janvier).
- [x] Carte de rang : emblème, rang, LP, barre, V/D et %, courbe des LP sur 30 jours avec les derniers écarts, rang Flex en dessous.
- [~] Session du jour (ou dernière session) : V, D, LP gagnés, nombre de parties, temps.
- [~] Performances : score Kairo sur 100 en jauge, V/D et % comparés à un rang et un rôle, courbes CS/min, KP, vision/min, KDA, or/min avec l'écart à la cible.
- [~] Historique court avec score de partie en jauge et place (MVP, 4e…).
- [x] Carte Clips : état d'Ethone Clip (lancé, fermé, absent), dernier clip et nombre de clips lus sur l'agent (`STATUS`), bouton « Ouvrir mes clips » ou « Activer ».
- [x] Carte Favoris : les 5 premiers favoris (champions, joueurs épinglés, builds, matchups, parties).
- [x] Carte Champions (3 plus joués, % et KDA).
- Reste pour l'Accueil : comparaison du score à un rang ou un rôle, KP dans les courbes (il faut le détail de chaque partie), score de chaque partie dans l'historique.

## Profil (le mien et celui des autres)

- [~] En-tête : icône, Riot ID, copier, Mettre à jour, Mon profil, Partager le profil.
- [~] Onglet Parties : filtres (Tout, Solo/Duo, Normale, Autre, par rôle), tous les champions, tri par date, regroupement par jour avec bilan du jour.
- [~] Onglet Champions : tableau par champion (parties, victoire, KDA, CS/min, dégâts, LP gagnés) trié au clic sur les colonnes. 3 grandes cartes avec illustration, barre de victoires et temps de jeu.
- [~] Onglet À joué avec : joueurs croisés au moins deux fois dans les parties gardées, parties ensemble, victoire, allié ou adversaire, clic vers leur profil. Reste : avec les amis contre seul, cartes d'amis (illustration, écart de score, champions).
- [~] Colonne de droite : rang Solo/Duo et Flex, rôles favoris, champions récents ou maîtrise, rôles en barres, coéquipiers récents.

## Détail d'une partie

- [~] Tableau des scores : runes, sorts, KDA, KP, dégâts, or, CS, vision, objets, score en jauge, étiquettes (Lane gagnée, Le plus encaissé, Meilleure vision, ACE, MVP), écart à 15 min.
- [x] Analyse : KDA, participation, part des dégâts, dégâts, CS, or, vision, objectifs, morts, comparés à ton adversaire direct et à la moyenne de la partie, avec points forts et points à travailler.
- [~] Or : courbe de chaque joueur, onglets Or, XP, CS, avance de l'équipe, objectifs sur l'axe.
- [x] Chronologie : kills, dragons, Nashor, Héraut, larves, tours, inhibiteurs et tes achats, avec filtres. Onglet Combats : combats d'au moins 3 kills regroupés (15 s, 4 000 unités), rôle du joueur, objectif pris dans la minute.
- [~] Build : ordre du build, ordre d'achat avec minutes, ventes, runes, objets.
- [x] Après-partie : la partie comparée à tes 20 dernières, avec objectifs pour la suite.
- [x] LP gagnés ou perdus sur chaque partie classée Solo/Duo (rang noté au début et à la fin de chaque partie).

## Partie en direct

- [~] Sélection des champions : deux équipes en grandes illustrations, chrono, « À vous de choisir ».
- [x] Picks conseillés (rôle du joueur, bannis exclus, % de victoire estimé, étiquettes Contre, Synergie, Lane, Scaling), calculés avec OP.GG et tes 20 dernières parties. OP.GG ne donne que quelques contres par champion : « – » quand il n'y a pas de donnée. Scaling estimé selon la classe du champion.
- [x] Fiche du pick conseillé : radar Contre, Lane, Scaling, Méta, Synergie, comparaison avec le 2e, raisons.
- [x] Onglet Scouting : chaque joueur, rang, forme récente, champions favoris, parties sur le champion, one-trick, autofill, première fois, profil masqué.
- [~] En jeu : tableau des scores en direct (équipe, kills, temps, or d'équipe, objectifs, prochains dragon et Nashor), KDA, CS, objets, or, écart avec le vis-à-vis.

## Méta

- [~] Champions : tier list par rôle et rang, taux de sélection ≥ 0,5 %, regrouper par tier, colonnes victoire, pick, ban, parties, tendance, récents, patch.
- [x] Objets : présence, victoire, coût, champions qui le prennent le plus, filtre par rôle (calculé sur les 6 champions les plus joués par rôle). Reste : acheté en Ne, filtre par classe.
- [x] Runes : clés de voûte avec présence, victoire et champions, filtre par rôle.
- [x] Duos : tireur et support, tier, victoire, parties (synergies OP.GG des 8 tireurs les plus joués).
- [x] One-tricks : choix du champion et de la région (EUW, EUNE, NA, KR, BR), rang, LP, parties, victoire, KDA.
- [x] Stats : records du patch (victoire, pick, ban, KDA, parties) et meilleur champion par rôle. Reste : dégâts, farm, objectifs, vision (OP.GG ne les donne pas par champion).
- [x] Patch : plus fortes hausses et baisses de place depuis le patch précédent. Reste : notes de patch (buffs, nerfs) et courbe sur 14 jours, sans source fiable pour l'instant.

## Fiche champion

- [~] En-tête : illustration, tier, rang par rôle, victoire, sélection, bannissement, parties, rôle, rang, favori.
- [~] Build : le plus joué ou patch précédent, runes, sorts, ordre des compétences, départ, bottes, core, 4e objet, « Utiliser à la prochaine partie », Personnaliser.
- [~] Fort contre, Faible contre, Meilleurs avec.
- [x] Mes builds : tes runes, sorts et objets sur ce champion, tirés de tes parties gardées, avec parties, victoire et KDA de chaque build. Reste : nouveau build, importer un lien.
- [x] One-tricks du champion : classement OP.GG par région (EUW, EUNE, NA, KR, BR).
- [x] Compétences : passif et sorts avec délais, coûts, portées et description, stats de base par niveau, ordre de montée conseillé, conseils (Data Dragon).
- [x] ARAM : build ARAM OP.GG et augments de l'ARAM du chaos (scores de performance et de popularité).

## Matchups

- [~] Choix d'un champion et d'un adversaire, rôle (pas de filtre de rang : le guide OP.GG n'en a pas).
- [x] Répartition des matchups (nuage de portraits de difficile à favorable), compte favorable, équilibré, difficile, le plus dur, le plus facile.
- [x] Fiche du duel : avantage en lane, solo kills, conseil, runes, sorts, objets, montée des sorts.
- [~] Tableau Fort contre (victoire, parties, sélection faits ; or, XP et CS à 15 min, KP et mes parties manquent) : parties, sélection, or, XP et CS à 15 min, KP, mes parties.

## Favoris, Collection, Clips

- [~] Favoris : champion, build, matchup, partie (étoile dans l'en-tête, page Favoris avec joueurs épinglés, carte sur l'Accueil). Reste : clip.
- [x] Collection : skins et balises lus dans le client (inventaire) et le catalogue CommunityDragon. Compte façon Invade (76 sur 1 971, skins « Classic » exclus), raretés, Possédés / Manquants / Tout, recherche, champion, gamme, rareté, groupes (année d'achat, rareté, champion, gamme, aucun), tri, 3 tailles, Récents, fiche agrandie avec flèches et clavier. Fiche : prix en RP et date de sortie (catalogue de la boutique du client, lu seulement), chromas de CommunityDragon (ceux possédés entourés). Vu avec un catalogue de test seulement. Reste : vérifier prix et date avec le vrai client, filtre Disponibilité des balises, onglet League Classic.
- [x] Wrapped de l'année : voir la section Wrapped.
- [x] Clips : page Clips qui renvoie vers Ethone Clip (installé, lancé, bouton pour l'ouvrir). L'enregistrement, les réglages, le lecteur et le partage sont dans Ethone Clip, complété pour faire tout ce que fait Invade.

## Overlays en jeu

- [~] Sélection des champions : runes et build, conseil de draft.
- [x] Écran de chargement : 10 grandes cartes, noms dès le début (ceux que le client laisse vides sont retrouvés, « Nom masqué » sinon), rang, et jusqu'à 4 stats au choix parmi 8.
- [~] En jeu : objectifs en haut au centre, stats de performance au choix (6 au plus) comparées au joueur d'en face, à ta moyenne ou à une cible, prochain achat, marque sur le sort à monter. Placement calé sur la taille de l'interface du jeu, mesurée sur un seul réglage. Reste : timers de la minicarte, Scouting sur Alt+X.
- [x] Tab : cartes des 10 joueurs alignées sur le tableau des scores, valeur des objets de chaque équipe et écart poste par poste.
- [~] ARAM du chaos : lettre S, A ou B posée en bas de chaque carte, selon le champion joué, et retour des soins sur la minicarte. Lecture de l'écran, demandée par Rub19. À confirmer dans une vraie partie.
- [x] Éditeur : une page par overlay, aperçu du jeu, déplacement avec magnétisme, taille, opacité, moment d'affichage, annuler, remettre par défaut.

## Sans le jeu

- [x] Accueil et profil LoL et VALORANT avec le Riot ID seul (`src/public.rs`, données OP.GG converties au format du client). Le client reste prioritaire quand il est ouvert. Limites : 20 parties LoL et 10 parties VALORANT par recherche, pas de RR ni de détail des manches.
- [x] Collection LoL et VALORANT gardée sur le disque, mise à jour au lancement du jeu.

## Analyses (d'après LegendsTracker)

- [x] Page `analyses` : résumé, débrief, patterns, progression, champions, ADN, stats, duo, contres (`src/analyses.rs`, calculs dans `src/bilan.rs`, `ui/analyses.slint`). Règles fixes, sans IA.
- [x] Historique par jour, note sur 100, badges. Détail de partie : Phase de lane, Morts, Macro.
- [x] Build adapté à la partie (`src/build_live.rs`), lettres des champions en ARAM (`src/aram.rs`, pas posées sur le client lui-même), skins par champion, nouveautés du patch (`news` dans `src/meta_tabs.rs`).
- [x] Acceptation automatique après 2 secondes (`accept_match` dans `src/page_builds.rs`). Pas essayée avec une vraie file.
- [x] Outils du menu sur le site seulement (`site/public/outils.js`) : comparer, créer une tier list, tester un build, stratégie, chiffres de la méta, styles de jeu.
- [ ] Accepter depuis le téléphone, comme League Companion.

## Autres jeux (tous ceux de Blitz)

- [x] Accueil par jeu : bannière, joueurs en ligne sur Steam, meilleurs héros, actualités (`src/page_jeux.rs`, `src/jeux_plus.rs`, `ui/jeux.slint`).
- [x] Marvel Rivals : winrate, présence et bannissements par rang, lus dans la page officielle `marvelrivals.com/heroes_data`. Si NetEase change cette page, la lecture est à revoir.
- [x] Apex Legends : légendes par classe et armes, d'après le wiki Fandom (CC BY-SA, source affichée). Pas d'images : le wiki les refuse aux applications.
- [x] Deadlock : fiche par héros (duels, meilleurs objets). CS2 : skins et caisses. Fortnite : boutique, nouveautés, carte. TFT : decks, objets, augments.
- [ ] Profils de joueurs Apex, Marvel Rivals, CS2 et Fortnite : clé d'API nécessaire.
- [ ] Overlays en jeu pour ces jeux.

## Wrapped

- [x] Story verticale (10 cartes) : intro, parties et jour le plus chargé, top 3 à deviner puis révélation, champions, rôle favori, duo, meilleure partie avec score, heure de jeu, carte finale. Copier l'image, enregistrer en PNG, clavier, barre de progression. Lit tout l'historique de l'année dans le client. Reste : rang de l'année (le client ne garde pas l'historique des rangs).

## Paramètres

- [x] Paramètres en sous-pages, ouverts depuis « Paramètres » dépliable dans la barre latérale (routes `reglages/<sous-page>`).
- [~] Général (fait : démarrage, zone de notification, League, premier lancement, raccourcis, version ; reste : langue, diagnostic) : langue, lancer à l'ouverture de session, ouvrir la fenêtre ou rester en arrière-plan, ce que Kairo lit et envoie, revoir l'écran d'accueil, mises à jour, diagnostic.
- [~] Apparence (fait : sombre ou clair, zoom de 90 à 125 %, animations réduites, thème de saison ; reste : thèmes de région, thème perso, sons) : thèmes de région (sombres et clairs) et thème perso, thème de saison, taille de l'interface, onglets, sons des onglets.
- [x] Compte : compte League ouvert dans le client, Riot ID enregistré (modifier, oublier).
- [x] Enregistrement (état d'Ethone Clip et bouton, les réglages sont dans Ethone Clip) : parties auto, contenu à garder, modes, moments, objectifs, secondes avant et après, raccourcis.
- [x] Vidéo et audio (idem, ouvre la page Capture d'Ethone Clip) : résolution, images par seconde, qualité, codec H.264 ou HEVC, curseur, son du jeu, son du PC, micro, pistes séparées.
- [~] En jeu : cartes de chaque overlay avec interrupteur et réglages.
- [~] Apps d'IA (fait : résumé des stats à copier pour une IA ; reste : serveur MCP) : serveur MCP local pour Claude et autres apps, ce qu'elles peuvent lire, activité.
- [~] Données : ce qui est gardé sur l'ordinateur, base, vider les autres joueurs, statistiques anonymes, rapports de plantage.
- [x] Discord Rich Presence : `src/discord.rs`, application Discord « Kairo », connexion et affichage acceptés par Discord. Désactivé par défaut.

## Données (ce qu'Invade garde)

Base SQLite locale : joueurs, comptes, rangs dans le temps, maîtrise, parties, joueurs de chaque partie, timelines compressées, builds perso, collection, parties de l'année pour le Wrapped. Réglages en JSON : `champ-select`, `overlay`, `recording`, `discord`.

## Direct des autres jeux et maîtrise d'agent

- [x] VALORANT, maîtrise d'un agent (`v-maitrise/<agent>`) : portraits de l'acte et récompenses des 6 paliers.
- [x] Deadlock, partie en direct (`d-direct`) : parties publiques de deadlock-api.com, la sienne en premier si elle y est.
- [~] Counter-Strike 2, partie en direct (`c-direct`, `src/cs2.rs`) : Game State Integration de Valve, fichier écrit seulement après un clic. Essayé avec de fausses données, jamais avec le vrai jeu.

- [x] Partie VALORANT, onglet Temps forts : stats par mi-temps et prolongations, manches à 3 éliminations ou plus, aces, manches gagnées seul (ignorées si quelqu'un a été ressuscité), couteau. Un clic ouvre la manche.

## Six idées et fonctions payantes ailleurs (23 décembre 2026)

- [x] Accueil : Quoi de neuf pour toi (`src/neuf.rs`), Un seul objectif et J'ai le temps ? (`src/suivi.rs`).
- [x] Analyses : onglets Suivi, La bande et Coach (`src/suivi.rs`, `src/bande.rs`, `ui/bande.slint`).
- [x] Matchups et écran de chargement : carnet de duel.
- [x] Builds des spécialistes (`src/otp.rs`). OP.GG ne donne que la rune principale : les petites runes ne sont pas inventées.
- [~] Objet de support pendant et après la partie : jamais essayé en vraie partie.
- [~] Revoir ma mort (`src/replay.rs`) : jamais essayé avec le vrai client. `game.cfg` n'est modifié qu'après un clic, avec une copie.
- [x] Un fichier d'historique par compte dans `games/`, 1000 parties.
