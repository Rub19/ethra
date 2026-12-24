# Road map de Kairo

[x] fait, [~] en cours ou en partie, [ ] à faire. Le détail page par page reste dans `REFONTE_LOL.md`.

## Les six idées fortes (choisies par Rub19 le 23 décembre 2026)

- [~] **Socle : garder l'historique longtemps.** Un fichier par compte, 1000 parties au lieu de 150.
- [~] **1. Quoi de neuf pour toi.** À chaque patch, ou après une pause, ce qui a changé sur tes champions, avec les chiffres avant et après.
- [~] **2. Revoir ma mort.** Un bouton par mort qui ouvre le replay officiel 15 secondes avant. À vérifier avec le vrai client.
- [~] **3. Carnet de duel.** Ta note et ton bilan reviennent quand tu retombes contre le même champion.
- [~] **4. Un seul objectif.** Tu en choisis un, Kairo le suit et dit s'il t'aide à gagner.
- [~] **5. J'ai le temps ?** Selon ton heure de départ, quel mode de jeu passe.
- [~] **6. La bande.** Le bilan de ton groupe d'amis, avec une image de fin de soirée.

## Payant ailleurs, gratuit dans Kairo

- [x] Pas de pub, builds Master et plus, overlay CS réglable, débriefs, tendances sans limite, rapport de la semaine dans l'app.
- [~] Builds des spécialistes : ce que jouent les meilleurs joueurs d'un champion.
- [~] Objet de support : étape en cours pendant la partie, et minutes de chaque étape après.
- [~] Mental semaine par semaine, évolution mois par mois.
- [~] La bande : analyse à plusieurs.
- [~] Questions au coach, avec des règles fixes, sans IA.
- [ ] Pas prévu : rapport par e-mail et chat avec une vraie IA, car ils coûteraient de l'argent à faire tourner.

## Demandes du 23 décembre au soir

- [~] Sélection ARAM façon Blitz : banc, échanges, styles, build, fiches de joueur refaites.
- [~] En ARAM, seulement les overlays ARAM, fond invisible, lettre générale quand un augment est peu joué.
- [~] Overlay de sélection fermé avec Espace ou la croix.
- [~] Suivi du jeu lancé, écran de bienvenue pour chaque jeu.
- [~] Équipement VALORANT rangé comme dans le jeu, logos « Non classé ».
- [~] Changement de compte Riot ou Steam détecté.
- [~] Quatre thèmes : Minuit, Améthyste, Forêt, Sakura.
- [ ] Images plus nettes pour la bienvenue TFT et Fortnite.
- [ ] Builds de pros et objets par style en ARAM (aucune source trouvée pour l'instant).

## Règles à respecter

- Pas de MMR caché, pas de taux de victoire des augments, pas de temps de recharge ennemis, pas de lecture de la mémoire du jeu.
- Jamais de note ou de moquerie sur un joueur. La bande ne donne que des titres positifs.
- `game.cfg` n'est modifié qu'après un clic, jeu fermé, avec une copie de sauvegarde.

## Ensuite

- [ ] Essais en vraie partie : overlays, acceptation automatique, build adapté, lettres ARAM, import dans le client, direct CS2.
- [ ] Plusieurs builds et pages de runes personnels.
- [ ] Overlay de sélection calé sur la fenêtre du client, réglages d'overlay VALORANT dans la page Overlays.
- [ ] Choix du rang dans la tier list.
- [ ] Accepter une partie depuis le téléphone.
- [ ] Langues, thèmes, sons, serveur MCP.
- [x] Publier la 0.7.0 : https://github.com/Rub19/kairo/releases/tag/v0.7.0
- [x] Mettre le site en ligne : https://kairo.ethone.dev

- [x] Overlays : mêmes réglages de base que Blitz, les autres gardés mais coupés (ordre d'achat, compétence, cartes des joueurs, liste des augments), fonds à 50 %, réglages existants mis à jour une seule fois.
- [x] Or avec Tab : flèche verte pour nous, rouge pour eux, montant au milieu du tableau.

### Avant de publier la 0.7.0 (demandes du 23 décembre, 23 h)

- [x] Tableaux : colonnes alignées partout (« Dernières parties » des Analyses et tous les autres).
- [x] Accueil : toutes les files jouées dans le filtre, ARAM et ARAM du chaos compris.
- [x] Historique : les 5 pseudos entiers, badges qui ne passent plus sous la note, colonnes alignées même en ARAM ou sans adversaire connu.
- [x] Historique plus beau : lignes plus hautes, teinte victoire ou défaite, équipes séparées.
- [x] Profil : carte Tendances refaite, avec des chiffres et des barres.
- [x] Tous les tests, puis compilation légère, signature et publication GitHub (accord donné par Rub19 le 23 décembre).
- [ ] Après publication : vérifier que l'auto-update voit la 0.7.0.

## Journal

- 23 décembre 2026, 16 h 30 : reprise après le premier Claude. Relecture d'avant : 15 bugs corrigés (carte de build, overlays, sauvegarde, VALORANT), dans `b083917`. En cours : écrire `otp.rs` et `bande.rs`, brancher les six idées, vérifier le déplacement de l'historique.
- 23 décembre 2026, nuit : demandes du soir codées et testées avec de fausses parties, 166 tests et 11 scénarios. À vérifier en vraie partie.

## Version 0.7.1 (demandée par Rub19 le 23 décembre)

- [ ] Nouveautés pour LoL et amélioration des autres jeux (CS2, Deadlock, Fortnite, Apex, Marvel Rivals, TFT).

### Retours de Rub19 sur la 0.7.0 (24 décembre 2026)

[~] veut dire : écrit et essayé avec de fausses parties, pas encore vérifié dans une vraie partie.

- [~] Overlay VALORANT : à droite au milieu, jamais sur les agents ni la minicarte, plus propre.
- [~] Overlay VALORANT déplaçable à la souris par sa barre du haut, surtout pendant la sélection des agents. La place est gardée.
- [~] Overlay VALORANT : Alt+H le cache pour de bon ; en partie, il s'ouvre seulement quand on garde Tab.
- [~] Partie en direct VALORANT : côté de départ, déroulement de la partie, duos repérés avec les anciennes parties, interface refaite.
- [~] Clic droit sur un joueur : équipement complet, inviter, ajouter en ami.
- [~] Mon compte VALORANT : Groupe, Boutique, missions, objectifs de saison et passe de combat refaits.
- [ ] Mon compte VALORANT : boîte de réception et historique des achats. Aucune source fiable trouvée.
- [~] Fonds nets pour Fortnite, CS2, Apex, Marvel Rivals, Deadlock, et images des skins CS2.
- [~] Stats de joueur : CS2, Fortnite et Apex marchent, Deadlock aussi.
- [x] Stats de joueur Marvel Rivals : marvelrivalsapi.com est en panne, remplacé par rivalstracker.com, sans clé. Relais en ligne.
- [x] Stats pour tout le monde sans clé : relais en ligne sur kairo.ethone.dev, clés posées par Rub19.
- [~] Apex : page Armes avec images et fiches.
- [~] Fiches complètes des héros et légendes, avec rôles et sorts. Celles de Marvel Rivals sont en anglais.
- [~] Section Analyses de League refaite en 5 pages simples, texte légal sorti du menu des jeux.
- [x] Revue de tous les écrans : captures, avis honnête, puis correction des écrans faibles.
- [x] Site : page Objets refaite avec fiches, menus déroulants, icônes, pages adaptées au téléphone. En ligne depuis le 24 décembre.

### Avant de publier la 0.7.1

- [x] Tous les scénarios (18) et les tests internes (194) au vert.
- [ ] Essai en vraie partie VALORANT : déplacer l'overlay, Alt+H, Tab, clic droit sur un joueur.
- [x] Changer le numéro de version, écrire les nouveautés, construire l'installeur, publier : https://github.com/Rub19/kairo/releases/tag/v0.7.1 (24 décembre).
- [ ] Mise à jour automatique de la 0.7.0 vers la 0.7.1.

### Plus tard

- [x] Petits conforts d'usage (QoL) : onglet fermé rouvert (Ctrl Maj T), onglets et fenêtre retrouvés au lancement, retour au même endroit de la page, défilement au clavier, zoom Ctrl + molette, raccourcis AZERTY. Codés après la 0.7.1, pour la version suivante.
- [~] Performances demandées par Rub19 le 24 décembre : fluide et le moins de mémoire vive possible.
  - [x] Ouverture des pages (blocage max) : Champion 248 → 18 ms, Matchups 173 → 13, Overlays 90 → 28, Analyses 72 → 35, Tier list 70 → 42.
  - [x] Accueils des autres jeux affichés sans attendre toutes les sources ; réglages écrits en fond ; neige et animations au repos (à mesurer fenêtre active).
  - [~] Mémoire : images de fond limitées à la largeur de la fenêtre, mémoire rendue à Windows quand Kairo est réduit ou en partie. Codé, pas encore mesuré.
  - [ ] Pistes : `skins.json` lu dans des structures légères (`collection.rs`, `meta_tabs.rs`), cache des matchs VALORANT borné (`valo_api.rs`), rendus groupés de `track` (`page_valo.rs`), `OverlaysView` créée par étapes.
- [~] App en anglais avec un petit drapeau dans la barre du haut : textes traduits et enregistrés (`1e1d5e4`), mais pas encore compilés ni essayés. Reste : compiler, textes oubliés, essais dans les deux langues et vérification des débordements.
- [ ] Version suivante (0.7.2) : numéro, nouveautés, installeur, publication seulement avec l'accord de Rub19.
- [ ] Chat avec une IA : coûte de l'argent à chaque message, à décider par Rub19.
- [ ] Recherche de duo : demande un serveur et une modération.

### Idées trouvées en ligne (24 décembre 2026)

Proposées, pas encore choisies par Rub19. Dans l'ordre d'intérêt.

- [~] **Saison LoL 2027, à publier avant le 6 janvier.** Codé dans `saison.rs`. Fin de la saison 2026 confirmée par Riot : 6 janvier 2027, 23 h 59. Tout le monde repart en Fer IV avec de gros gains de LP. Garder ton rang final 2026 sur le profil, couper la courbe de LP à la remise à zéro au lieu de montrer une chute, et suivre ta remontée. Vérifier que les nouvelles runes et les nouveaux objets s'affichent. Dates à confirmer avec Riot. Source : strafe.com, invenglobal.com.
- [ ] **Rôles ennemis en sélection.** Riot les montrerait pendant les 15 dernières secondes à partir du patch 27.1 : les conseils de sélection s'en serviraient s'ils sont donnés par le client. Source : strafe.com.
- [ ] **Sensibilité et viseur VALORANT.** Convertir sa sensibilité entre VALORANT, CS2 et Apex (un calcul, aucune source à trouver), garder ses codes de viseur. OP.GG et ValoHub le font. Source : op.gg, App Store.
- [ ] **Lineups VALORANT.** Par agent et par carte. Tracker.gg et Strats.gg les ont en jeu. Il faut une source qu'on a le droit d'utiliser.
- [ ] **Visée après la partie.** Tête, corps, jambes par arme et évolution, à partir des parties déjà lues. OP.GG a une revue de visée.
- [ ] **CS2 : fiche des joueurs en partie.** Blitz et Tracker.gg l'ont. À vérifier : les données officielles du jeu ne donnent pas les autres joueurs pendant qu'on joue.
- [ ] **Dire clairement que Kairo ne lit pas la mémoire du jeu.** Depuis le 6 octobre 2026, Riot bloque cet accès aux applications inconnues, et les applications approuvées ont jusqu'en avril 2027. Une phrase sur le site rassurerait. Source : support.riotgames.com.
