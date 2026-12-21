# Refonte LoL de Kairo natif

Branche `refonte-lol`, partie de `claude/rust-natif-2addd3`. Base : Kairo natif (Rust + Slint).
Objectif de Rub19 : les mêmes fonctions qu'Invade (invade.lol, app Tauri installée sur son PC), une organisation proche, mais une DA et un logo propres à Kairo. On ne reprend ni le nom, ni le logo, ni les illustrations d'Invade.
Références : `C:\Claude\refs\invade` (captures envoyées par Rub19). Invade a été parcouru page par page le 17 décembre 2026.

Légende : [ ] à faire, [~] existe déjà dans Kairo et sera refait, [x] fait et vérifié.

## Cadre de l'app

- [~] Barre latérale : Accueil, Profil, Partie en direct (pastille quand une partie tourne), Collection, Méta, Matchups, Favoris, Clips, Overlays, Paramètres dépliables, compte en bas (avatar, Riot ID, rang).
- [~] Onglets en haut comme un navigateur (fait : historique par onglet, +, fermer, Ctrl+T, Ctrl+W, Ctrl+Tab ; reste : épingler, ouvrir un lien dans un nouvel onglet) : champions, joueurs et clips s'ouvrent dans un onglet, précédent et suivant, bouton +, épingler et fermer.
- [x] Recherche globale Ctrl+K : joueurs, champions, pages.
- [~] Icônes d'en-tête (fait : favori, thème de Noël) : infos, Discord, X, signaler un bug, thème clair ou sombre.
- [x] Thème de saison (Noël : neige, guirlande, poro jusqu'au 31 décembre), désactivable.
- [ ] Mascotte dans les états vides (chez nous, une mascotte Kairo à nous, pas le poro d'Invade).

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
- [ ] Carte Clips (dernier clip ou « Activer »).
- [ ] Carte Favoris.
- [x] Carte Champions (3 plus joués, % et KDA).
- Reste pour l'Accueil : temps de jeu et dernière session quand rien aujourd'hui, comparaison du score à un rang ou un rôle, KP dans les courbes (il faut le détail de chaque partie), score de chaque partie dans l'historique.

## Profil (le mien et celui des autres)

- [~] En-tête : icône, Riot ID, copier, Mettre à jour, Mon profil, Partager le profil.
- [~] Onglet Parties : filtres (Tout, Solo/Duo, Normale, Autre, par rôle), tous les champions, tri par date, regroupement par jour avec bilan du jour.
- [ ] Onglet Champions : 3 grandes cartes avec illustration, tableau (parties, % avec barre, KDA, CS/min, dégâts/min, temps de jeu).
- [ ] Onglet À joué avec : avec les amis contre seul, cartes d'amis (illustration, duo, %, écart de score, champions).
- [~] Colonne de droite : rang Solo/Duo et Flex, rôles favoris, champions récents ou maîtrise, rôles en barres, coéquipiers récents.

## Détail d'une partie

- [~] Tableau des scores : runes, sorts, KDA, KP, dégâts, or, CS, vision, objets, score en jauge, étiquettes (Lane gagnée, Le plus encaissé, Meilleure vision, ACE, MVP), écart à 15 min.
- [x] Analyse : KDA, participation, part des dégâts, dégâts, CS, or, vision, objectifs, morts, comparés à ton adversaire direct et à la moyenne de la partie, avec points forts et points à travailler.
- [~] Or : courbe de chaque joueur, onglets Or, XP, CS, avance de l'équipe, objectifs sur l'axe.
- [x] Chronologie : kills, dragons, Nashor, Héraut, larves, tours, inhibiteurs et tes achats, avec filtres. Reste : phases de jeu et escarmouches regroupées.
- [~] Build : ordre du build, ordre d'achat avec minutes, ventes, runes, objets.
- [x] Après-partie : la partie comparée à tes 20 dernières, avec objectifs pour la suite.
- [x] LP gagnés ou perdus sur chaque partie classée Solo/Duo (rang noté au début et à la fin de chaque partie).

## Partie en direct

- [~] Sélection des champions : deux équipes en grandes illustrations, chrono, « À vous de choisir ».
- [ ] Picks conseillés par le modèle (rôle, joueur typique ou moi), % de victoire, étiquettes Contre, Synergie, Lane, Scaling.
- [ ] Fiche du pick conseillé : radar Contre, Lane, Scaling, Méta, Synergie, comparaison avec le 2e, raisons.
- [ ] Onglet Scouting : chaque joueur, rang, champion, nombre de parties, one-trick, autofill, première fois, profil privé.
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
- [ ] Mes builds : nouveau build, importer un lien.
- [ ] One-tricks du champion.
- [ ] Compétences : sorts avec délais, coûts, portées, stats de base par niveau, conseils.
- [ ] ARAM : build et optimisations ARAM.

## Matchups

- [~] Choix d'un champion et d'un adversaire, rôle (pas de filtre de rang : le guide OP.GG n'en a pas).
- [x] Répartition des matchups (nuage de portraits de difficile à favorable), compte favorable, équilibré, difficile, le plus dur, le plus facile.
- [x] Fiche du duel : avantage en lane, solo kills, conseil, runes, sorts, objets, montée des sorts.
- [~] Tableau Fort contre (victoire, parties, sélection faits ; or, XP et CS à 15 min, KP et mes parties manquent) : parties, sélection, or, XP et CS à 15 min, KP, mes parties.

## Favoris, Collection, Clips

- [~] Favoris : champion, build, matchup, partie (étoile dans l'en-tête, page Favoris avec joueurs épinglés). Reste : clip, et une carte Favoris sur l'Accueil.
- [x] Collection : skins et balises lus dans le client (inventaire) et le catalogue CommunityDragon. Compte façon Invade (76 sur 1 971, skins « Classic » exclus), raretés, Possédés / Manquants / Tout, recherche, champion, gamme, rareté, groupes (année d'achat, rareté, champion, gamme, aucun), tri, 3 tailles, Récents, fiche agrandie avec flèches et clavier. Reste : prix, date de sortie et chromas dans la fiche, filtre Disponibilité des balises, onglet League Classic.
- [x] Wrapped de l'année : voir la section Wrapped.
- [x] Clips : page Clips qui renvoie vers Ethone Clip (installé, lancé, bouton pour l'ouvrir). L'enregistrement, les réglages, le lecteur et le partage sont dans Ethone Clip, complété pour faire tout ce que fait Invade.

## Overlays en jeu

- [~] Sélection des champions : runes et build, conseil de draft.
- [ ] Écran de chargement : rang et forme pour chaque carte de joueur.
- [~] En jeu : Objectifs (timers, dragons), Performances (CSM, CS, GPM, KP, KDA, niveau comparés à une cible, tendance ou flèche), Ordre d'achat, Prochaine compétence (couleur), Timers de la minicarte, Scouting sur Alt+X.
- [ ] Tab : or du tableau des scores.
- [ ] ARAM du chaos : augments, optimisations.
- [ ] Éditeur : aperçu sur fond de jeu, placer à l'écran, aimantation, position par défaut, échelle, quand il s'affiche (toujours, sur Tab, sur une touche), opacité, tout cacher (Alt+H), tout réinitialiser.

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
- [~] Discord Rich Presence (réglage enregistré seulement, aucune connexion à Discord : pas de bibliothèque dans le projet) : inactif, draft, en jeu, résultat.

## Données (ce qu'Invade garde)

Base SQLite locale : joueurs, comptes, rangs dans le temps, maîtrise, parties, joueurs de chaque partie, timelines compressées, builds perso, collection, parties de l'année pour le Wrapped. Réglages en JSON : `champ-select`, `overlay`, `recording`, `discord`.
