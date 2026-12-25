# Overlays : concurrents, règles de Riot, idées

Recherche du 24 décembre 2026. La colonne Kairo vient de la lecture du code (`native/src/overlay.rs`, `ov_extra.rs`, `page_misc.rs`, `page_valo.rs`), pas d'un souvenir.

Fiabilité des sources :

- **Page officielle lue** : pages Riot, OP.GG, et fiches Overwolf de Porofessor, Mobalytics et Valorant Tracker.
- **Extrait seulement** : le site de Blitz refuse la lecture automatique. Ce qui le concerne vient des extraits du moteur de recherche.
- **Pas trouvé** : U.GG refuse aussi la lecture. Sa liste d'overlays en jeu n'est pas confirmée, donc « ? » veut dire « pas vérifié », pas « absent ».

## 1. Ce que Riot interdit ou accepte

### Toutes les applications

| Règle | Source |
|---|---|
| Pas d'information volontairement cachée par le jeu, pas d'action à la place du joueur, pas de conclusion tirée pour lui pendant la partie (« play the game first, then analyze and reflect later »), pas d'alerte sur les ultimes globaux | [Support Riot, 10 février 2025][tpa] |
| Ne pas enlever de décision au joueur. On peut en signaler une importante et donner plusieurs choix | [Règles générales][general] |
| Pas de calcul de MMR ou d'ELO | [Règles générales][general] |
| Ne pas identifier ni analyser un joueur que le jeu cache volontairement | [LoL][lol], [TFT][tft], [VALORANT][valo] |
| Produit enregistré et examiné sur le portail développeur, chaque nouveauté aussi | [Règles générales][general] |
| Pas de publicité en jeu, au chargement ni dans le client | [Règles générales][general] |
| Lecture de la mémoire du jeu bloquée depuis le 6 octobre 2026 pour les applications inconnues. Délai jusqu'en avril 2027 pour les outils connus. Ce blocage ne fait pas bannir à lui seul | [Support Riot, 29 septembre 2026][memoire] |

### League of Legends ([règles][lol])

- Accepté : overlay avec des **données fixes, connues avant la partie**.
- Refusé : information propre à la partie que le joueur ne connaîtrait pas, application qui dicte les décisions, suivi automatique **ou manuel** des ultimes ennemis.
- Refusé partout, site compris : taux de victoire des augments et des objets d'Arena.

### Teamfight Tactics ([règles][tft])

- Accepté : statistiques connues avant la partie, y compris sur les augments.
- Refusé : conseil calculé d'après la partie en cours, suivi des plateaux adverses, prédiction, champions ou synergies les plus joués d'un joueur ou du salon.

### VALORANT ([règles][valo])

- Accord de chaque joueur obligatoire, par la connexion Riot (RSO). Sans accord, ses données ne doivent pas être montrées à d'autres, **overlay compris**.
- Refusé : voir les statistiques d'un adversaire avant le match, donnée en direct qui améliore le jeu immédiatement, overlay fixe qui couvre une partie de la carte.

### Mode streamer

Il sert à « ne pas permettre aux applications tierces de récupérer le Riot ID » ([support Riot, 10 février 2026][anonyme]).

## 2. Comparatif

Oui : trouvé. ? : pas vérifié. — : non cité par la source.

### League of Legends

| Fonction | Kairo | Blitz (extraits) | [OP.GG][opgg] | [Porofessor][poro] | [Mobalytics][moba] | U.GG |
|---|---|---|---|---|---|---|
| Retour des dragons, Nashor, Héraut, larves | Oui | Oui, dragons | — | Oui | — | ? |
| Retour des camps de jungle ennemis ou alliés | Non, volontaire | Oui | Oui | Oui | Oui | ? |
| Retour des inhibiteurs | Oui, minicarte | Oui | Oui | — | — | ? |
| Trajet de jungle | Oui, premier tour | Oui | Oui, minicarte | — | — | ? |
| Stats en direct comparées | Oui, adversaire ou moyenne | Oui | Oui, moyenne du rang | Oui | — | ? |
| Écart d'or ou d'objets | Oui, avec Tab | Oui | Oui | Oui | Oui | ? |
| Objet suivant et or manquant | Oui, coupé de base | — | Oui, build | — | Oui | ? |
| Compétence à monter | Oui, coupé de base | Oui | Oui | — | — | ? |
| Analyse au chargement | Oui | Oui | Oui | Oui, avant la partie | — | ? |
| Niveau des augments ARAM | Oui, S / A / B | Oui | Oui | — | — | ? |
| Soins de l'ARAM | Oui | Oui | Oui | — | — | ? |
| Balises de contrôle de l'équipe, objets de soin adverses | Non | — | Oui | — | — | ? |
| Alerte de pic de puissance | Non | — | — | — | Oui | ? |
| Rappel de changer de relique | Non | Oui | — | — | — | ? |
| **Objectif personnel suivi en direct** | **Oui, nouveau** | — | — | — | — | ? |
| **Note personnelle sur le duel en cours** | **Oui, nouveau** | — | — | — | — | ? |
| **Build fixe au choix** | **Oui, nouveau** | — | — | — | — | ? |
| Déplacer, redimensionner, choisir quand afficher | Oui | ? | ? | ? | ? | ? |

### Teamfight Tactics

| Fonction | Kairo | Blitz (extraits) | [OP.GG][opgg] | [Mobalytics][moba] |
|---|---|---|---|---|
| Compositions en jeu | Non | Oui | Oui | Oui |
| Niveau des augments | Non | Oui | Oui, avec places moyennes | — |
| Surlignage de la boutique | Non | — | Oui | — |
| Recettes d'objets | Non | — | — | Oui |
| Compositions probables des adversaires | Non | Oui, suivi des affrontements | — | Oui |

Kairo n'a **aucun overlay TFT**. Le surlignage de boutique et la prédiction des adversaires sont proches ou au-delà de ce que Riot refuse.

### VALORANT

| Fonction | Kairo | [OP.GG][opgg] | [Valorant Tracker][tracker] | Blitz |
|---|---|---|---|---|
| Rang et stats des joueurs | Oui, équipe puis 10 joueurs avec Tab | Oui | Oui | ? |
| Groupes repérés | Oui | — | Oui | ? |
| Agents conseillés | Oui, à la sélection | Oui | Oui | ? |
| Suivi de visée en direct | Non | Oui | — | ? |
| Bilan de manche | Non | Oui | — | ? |

## 3. Ce que les joueurs reprochent

- **Publicités** : Blitz est surtout critiqué pour ça, 2,3 sur 5 sur Trustpilot selon [iTero][itero]. Porofessor, Mobalytics et Valorant Tracker affichent aussi des publicités, enlevées en payant (fiches Overwolf).
- **Mémoire et lenteur** : iTero a mesuré 800 à 1 000 Mo pour Blitz, environ 1 000 Mo pour Porofessor et 1 400 Mo pour Mobalytics.
- **Pannes** : erreurs et pages introuvables chez Porofessor, blocages chez Mobalytics (iTero).
- **Trop de texte** : le guide de duel de Mobalytics est jugé trop chargé pour un usage courant (iTero).
- **Triche ressentie** : le suivi des ultimes ennemis a provoqué une demande d'interdiction des joueurs ([Dot Esports][dot], extrait). Riot l'interdit maintenant.
- **Esquives sur VALORANT** : des joueurs quittent la sélection après avoir vu les statistiques des autres ([TalkEsport][talk], extrait).

Attention : iTero est un concurrent et l'auteur le dit. Ces chiffres datent de son article de 2025.

À garder pour Kairo : pas de publicité, peu de blocs affichés de base, textes courts, chaque bloc déplaçable.

## 4. Les overlays actuels face aux règles

Lecture du code et des règles, pas un avis juridique. Seul Riot peut trancher. Rien n'a été supprimé.

### À traiter en premier

1. **VALORANT, joueurs de la partie (activé de base).** Montre le rang, le taux de victoire et la forme des 10 joueurs sans leur accord. Contraire au texte sur l'[accord obligatoire][valo]. S'y ajoute l'interdiction de voir les stats adverses avant le match.
2. **VALORANT, joueurs masqués.** Le nom est bien caché, mais le rang, le rang max, le taux de victoire, la forme et le niveau restent affichés (`page_valo.rs`, création de `VLiveRow`). La règle interdit aussi d'**analyser** un joueur caché.
3. **LoL, noms masqués.** Si le client ne donne pas de nom, `refresh_lobby` le cherche avec l'identifiant du joueur, puis `live_names` avec les données de la partie. Le code ne sait pas distinguer un nom simplement absent d'un nom caché par le mode streamer. Le risque est d'afficher un nom que le joueur a voulu cacher. À vérifier avec le vrai client.

### Zone grise

4. **Ordre d'achat « Selon la partie » (coupé de base).** `build_live.rs` change l'objet conseillé d'après les ennemis et explique pourquoi. C'est une conclusion tirée pendant la partie. Le nouveau réglage « Build fixe » donne une version avec des données fixes. La même analyse sert à la page Partie en direct, que ce réglage ne change pas.
5. **Analyse au chargement et fiche d'un joueur (activées de base).** Les règles LoL citent les statistiques du joueur lui-même comme usage accepté, et refusent une information de partie qu'il ne connaîtrait pas. Les pseudos et rangs adverses, et surtout les groupes devinés avec les anciennes parties, sont donc discutables. Les concurrents le font aussi, ce qui n'est pas une autorisation.
6. **Niveau des augments (activé de base).** Kairo n'affiche aucun taux de victoire, seulement S, A ou B. Le texte vise les taux de victoire. Mais la lettre est posée sur les cartes proposées, lues à l'écran : c'est un conseil lié à la partie.
7. **Timers sur la minicarte (activés de base).** Le retour des inhibiteurs vient des événements officiels. L'interdiction de couvrir la carte est écrite pour VALORANT, pas pour LoL. En revanche, cela contredit la règle du projet « jamais sur la minicarte ».
8. **Compétence à monter (coupée de base).** Donnée fixe, mais un seul choix est montré, et il est posé sur la barre des sorts. Contredit la règle du projet « jamais sur les sorts ».
9. **Enregistrement du produit.** Le dépôt ne dit pas si Kairo est enregistré sur le portail développeur. Les règles générales le demandent.

### Pas de problème trouvé

- **Soins de l'ARAM** : le jeu affiche déjà ces temps en haut du tableau des scores ([wiki LoL][soins]).
- **Dragon, Nashor, Héraut, larves** : temps fixes et événements officiels, connus des deux équipes.
- **Ennemis morts** : temps de retour donné par l'API officielle, coupé de base.
- **Performances et or avec Tab** : calculés avec les scores et les objets visibles au tableau des scores.
- **Aucun suivi** des ultimes, des sorts d'invocateur ni des camps ennemis.
- **Aucune lecture de la mémoire du jeu** : aucun appel de ce type dans `native/src`. Kairo lit l'API locale, le client et, en ARAM, l'image de l'écran.

## 5. Idées, de la plus à la moins intéressante

| Rang | Idée | Règles | État |
|---|---|---|---|
| 1 | Ton objectif en direct : l'objectif choisi avant la partie et ton chiffre actuel | Tes données, déjà visibles en jeu | Codé, coupé de base |
| 2 | Carnet de duel : ta note et ton bilan contre le champion en face | Tes données, connues avant la partie | Codé, coupé de base |
| 3 | Build fixe pour l'ordre d'achat | Donnée fixe, usage cité comme accepté | Codé, au choix |
| 4 | Masquer toutes les stats d'un joueur VALORANT masqué | Rapproche de la règle | À décider |
| 5 | Respecter les noms cachés sur LoL | Rapproche de la règle | À vérifier avec le vrai client |
| 6 | Fiche de composition TFT choisie avant la partie, sans rien lire du plateau | Donnée fixe | Demande un overlay TFT |
| 7 | Recettes d'objets TFT avec une touche | Donnée fixe | Demande un overlay TFT |
| 8 | Bilan de visée VALORANT, après la partie seulement | Analyse après coup, usage voulu par Riot | Hors overlay |

À ne pas faire : ultimes et sorts ennemis, temps des camps adverses, alertes de pic de puissance, prédiction des adversaires TFT, visée VALORANT en direct, taux de victoire des augments.

## Liens

- Riot : [applications tierces][tpa], [mémoire du jeu][memoire], [règles générales][general], [LoL][lol], [TFT][tft], [VALORANT][valo], [mode streamer][anonyme]
- Applications : [OP.GG][opgg], [Porofessor][poro], [Mobalytics][moba], [Valorant Tracker][tracker], [Blitz LoL](https://blitz.gg/lol/overlays), [Blitz TFT](https://blitz.gg/tft/overlays), [U.GG](https://u.gg/app)
- Avis : [iTero][itero], [Dot Esports][dot], [TalkEsport][talk]
- Autre lecture des règles, par Overwolf : [conformité Riot](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games)

[tpa]: https://support.riotgames.com/en-us/riot/events/third-party-applications
[memoire]: https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps
[anonyme]: https://support.riotgames.com/en-us/riot/account/anonymizing-your-riot-id
[general]: https://developer.riotgames.com/policies/general
[lol]: https://developer.riotgames.com/docs/lol
[tft]: https://developer.riotgames.com/docs/tft
[valo]: https://developer.riotgames.com/docs/valorant
[opgg]: https://op.gg/desktop/en/overlays
[poro]: https://www.overwolf.com/app/trebonius-porofessor.gg
[moba]: https://overwolf.com/app/mobalytics
[tracker]: https://www.overwolf.com/app/Tracker_Network-Valorant_Tracker
[itero]: https://www.itero.gg/articles/what-is-the-best-league-of-legends-companion-app-in-2025
[dot]: https://dotesports.com/league-of-legends/news/straight-up-cheating-lol-fans-call-on-riot-to-remove-third-party-apps-ability-to-track-ultimate-cooldowns
[talk]: https://www.talkesport.com/news/valorant/valorant-third-party-apps-ruining-ranked/
[soins]: https://wiki.leagueoflegends.com/en-us/Health_Relic
