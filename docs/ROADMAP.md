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
- [x] Publier la 0.7.0 : https://github.com/Rub19/ethra/releases/tag/v0.7.0
- [ ] Mettre le site en ligne (accord de Rub19, inscription sur le portail développeur de Riot).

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

- [ ] VALORANT, Mon compte : boîte de réception, historique des achats, objectifs de saison, missions du jour, passe de combat, et le plus d'options possible.
- [ ] Nouveautés pour LoL et amélioration des autres jeux (CS2, Deadlock, Fortnite, Apex, Marvel Rivals, TFT).
- [ ] Chat avec une IA et recherche de duo, comme LegendsTracker.
- [ ] Tester la mise à jour automatique de la 0.7.0 vers la 0.7.1.
