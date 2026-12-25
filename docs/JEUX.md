# Quel jeu ajouter à Kairo ?

Étude faite le 24 décembre 2026. Les adresses ont été essayées ce jour-là, avec de simples lectures, sans clé et sans donnée personnelle.

**Recommandation : Dota 2.** C'est le deuxième jeu de Steam, sa source s'utilise sans clé, et elle donne les héros, les winrates et les stats d'un joueur. Il est codé dans cette branche.

Rocket League en direct est codé aussi, depuis le 25 décembre 2026 (`native/src/rocket.rs`). Ensuite : PUBG, si tu acceptes de créer une clé gratuite.

## Combien de joueurs

Chiffres officiels de Valve, relevés le 24 décembre 2026 à 16 h 41 UTC ([adresse](https://api.steampowered.com/ISteamChartsService/GetGamesByConcurrentPlayers/v1/)). « Pic » est le pic du jour. Ils ne comptent que Steam : un jeu présent aussi sur Battle.net, Epic ou console a plus de joueurs que ça.

| Rang Steam | Jeu | Sortie sur Steam | En jeu | Pic |
|---|---|---|---|---|
| 1 | Counter-Strike 2 (déjà dans Kairo) | 2012 | 1 017 671 | 1 255 940 |
| 2 | **Dota 2** | 2013 | 757 455 | 774 351 |
| 3 | PUBG | 2017 | 429 168 | 891 468 |
| 4 | Path of Exile 2 | 11 décembre 2026 | 421 871 | 477 631 |
| 7 | Deadlock (déjà dans Kairo) | pas encore | 136 096 | 199 740 |
| 10 | Apex Legends (déjà dans Kairo) | 2020 | 103 082 | 200 389 |
| 14 | Slay the Spire 2 | 5 mars 2026 | 78 682 | 119 800 |
| 15 | AION 2 | 5 octobre 2026 | 77 341 | 90 110 |
| 22 | Rainbow Six Siege | 2015 | 56 945 | 93 345 |
| 23 | Marvel Rivals (déjà dans Kairo) | 2024 | 56 088 | 78 842 |
| 33 | Delta Force | 2024 | 47 614 | 79 214 |
| 36 | Overwatch | 2023 | 41 311 | 49 779 |
| 42 | ARC Raiders | 30 octobre 2025 | 34 026 | 43 335 |
| 61 | WARDOGS | 10 septembre 2026 | 25 811 | 37 787 |
| 64 | Battlefield 6 | 10 octobre 2025 | 24 952 | 33 380 |
| 91 | Rocket League | 2015 | 17 252 | 30 095 |
| hors des 100 premiers | THE FINALS | 2023 | 10 032 | non relevé |
| hors des 100 premiers | Marathon | 2026 | 7 691 | non relevé |

## Jouable maintenant, avec une source autorisée

| Jeu | Source et conditions | Clé | Limites | Ce que Kairo peut montrer | Difficulté |
|---|---|---|---|---|---|
| **Dota 2** | [OpenDota](https://docs.opendota.com/), projet libre fait pour servir d'autres apps ([conditions](http://blog.opendota.com/2014/08/01/faq/), [offre gratuite](http://blog.opendota.com/2018/04/17/changes-to-the-api/)). Textes et images : le site officiel de Valve | Non | 60 demandes par minute et 3 000 par jour, par connexion ([lu ici](https://api.opendota.com/api/metadata)) | Héros, sorts, winrates par rang, objets des pros, stats et parties d'un joueur | Facile |
| **Rocket League**, en direct | [Stats API officielle](https://www.rocketleague.com/en/developer/stats-api) : le jeu envoie lui-même le score sur ce PC, comme Counter-Strike 2 | Non | Pendant la partie seulement. Ni rang, ni historique | Score, buts, arrêts, puis un historique gardé par Kairo | Moyenne, demande le jeu pour essayer |
| **PUBG** | [API officielle](https://documentation.pubg.com/en/) | Oui, gratuite | [10 demandes par minute](https://documentation.pubg.com/en/rate-limits.html) au départ, plus sur dossier | Stats, saisons, parties d'un joueur | Moyenne, passe par le site Kairo |
| **Clash Royale** | [API officielle](https://developer.clashroyale.com/) et [règles des fans](https://supercell.com/en/fan-content-policy/) : gratuit pour tous, avec la mention « non officiel » | Oui, liée à une adresse internet fixe | Impossible depuis le PC des joueurs, il faut un serveur | Cartes, joueurs, combats | Moyenne, et c'est un jeu de téléphone |
| **osu!** | [API officielle](https://osu.ppy.sh/docs/index.html) | Oui, compte et application à créer | 60 demandes par minute. La page demande aux agents IA de ne pas utiliser l'API | Rang, scores, cartes | Moyenne, à faire par une personne |
| **Minecraft** | Adresses publiques de Mojang ([limites](https://minecraft.wiki/w/Mojang_API)) | Non | 200 demandes en 2 minutes | Skin et versions du jeu, aucune stat | Facile, mais peu utile |

## Vu dans la liste public-apis

[public-apis](https://github.com/public-apis/public-apis), rubrique « Games & Comics », relue le 25 décembre 2026. Seules les sources utiles à Kairo sont notées.

| Source | Clé | Décision |
|---|---|---|
| [Chess.com](https://www.chess.com/news/view/published-data-api) et [Lichess](https://lichess.org/api) | Non | **Ajoutés** : classement, cadences, dernières parties (`native/src/echecs.rs`) |
| [GamerPower](https://www.gamerpower.com/api-read) | Non | **Ajouté** : jeux offerts. Gratuit même pour un usage commercial, avec un lien vers le site |
| [DotaSense](https://dotasense.com/cheat-sheet) | Non | À étudier : temps des objectifs de Dota 2, avec les sources de Valve. Conditions pas encore lues |
| [CheapShark](https://www.cheapshark.com/api) | Non | Possible : prix des jeux PC. Loin du suivi de stats |
| [Unicum](https://unicum.gg/docs) | Non | À étudier : joueurs de World of Tanks. Le site bloque la lecture automatique de sa page |
| [TETR.IO](https://tetr.io/about/api/) | Non | **Ajouté** : rang, records et derniers duels (`native/src/tetrio.rs`) |
| [Brawl Stars](https://developer.brawlstars.com), [Clash of Clans](https://developer.clashofclans.com) | Oui | Comme Clash Royale : il faut un serveur à adresse fixe |
| [PandaScore](https://developers.pandascore.co/) | Oui | Possible plus tard : calendrier e-sport |
| [Battle.net](https://develop.battle.net/documentation/guides/getting-started) | Oui | Diablo III, Hearthstone, StarCraft II, WoW. Pas Overwatch |
| API Skins, WOK (CS2) | Oui | Prix de skins, sources non officielles : à éviter sans lire leurs conditions |

## À surveiller

| Jeu | Pourquoi attendre |
|---|---|
| **League of Legends: New Dawn** | Grosse refonte annoncée le 14 novembre 2026 pour 2027, avec un nouveau client. Riot en montrera plus en janvier et dira ensuite [ce qui change pour les apps](https://developer.riotgames.com/devrel-update-december-2026.html). Kairo dépend du client actuel : c'est le sujet le plus important de cette liste. |
| **Riftbound** (cartes, Riot) | [Règles claires](https://developer.riotgames.com/docs/riftbound) : créateur de decks et bibliothèque de cartes permis, winrates interdits. Il faut une clé acceptée à la main, et Riot parle de milliers de demandes en attente et de plus d'un an de délai. Ce n'est pas un jeu PC à suivre. |
| **Path of Exile 2** | Énorme depuis sa version 1.0 du 11 décembre 2026. API officielle, mais [les nouvelles inscriptions sont fermées](https://www.pathofexile.com/developer/docs). |
| **Marathon** | Bungie a une [API publique](https://github.com/Bungie-net/api), mais elle ne couvre que Destiny. Peu de joueurs sur Steam. |
| **WARDOGS** | Sorti le 10 septembre 2026, déjà dans l'app Tracker.gg. Aucune API officielle trouvée. |
| **THE FINALS** | Une [API de fans](https://github.com/leonlarsson/the-finals-api) donne le classement sans clé, mais sans conditions d'utilisation écrites. Le classement seul ne suffit pas pour un suivi. |
| **Time Takers** (NC) | Pas sorti, dernier [essai sur Steam du 12 au 15 novembre 2026](https://www.invenglobal.com/articles/26907/nc-sets-second-time-takers-steam-playtest-for-november). OP.GG a déjà une page. Pas de date, pas d'API trouvée. |
| **Injustice 3** | Combat, [annoncé pour le 27 avril 2027](https://www.newgamenetwork.com/most-anticipated-games-2027/). Aucune API annoncée. |

Je n'ai trouvé aucun jeu compétitif prévu pour début 2027 avec une source de données annoncée.

## À éviter, avec la raison

| Jeu | Raison |
|---|---|
| **2XKO** (Riot) | Riot a annoncé le 20 août 2026 [la fin du développement à la fin de 2026](https://www.riotgames.com/en/news/2xko-active-development-ends-december-2026). L'historique demande en plus une clé de production et la connexion Riot, et les [statistiques des parties classées sont interdites](https://developer.riotgames.com/docs/2xko). |
| **Overwatch** | Pas d'API officielle. La plus connue, [OverFast](https://github.com/TeKrop/overfast-api), marche très bien, mais elle copie les pages de Blizzard. Le [contrat de Blizzard](https://www.blizzard.com/en-us/legal/fba4d00f-c7e4-4883-b8b9-1b4500a402ea/blizzard-end-user-license-agreement) interdit la collecte de données non autorisée. |
| **Rainbow Six Siege** | Pas d'API officielle trouvée. Les outils existants se connectent avec un compte Ubisoft ou vendent une clé. |
| **Rocket League**, rangs et historique | Aucune source officielle ouverte. Les autres viennent de sites qui en copient d'autres. |
| **ARC Raiders** | Pas d'API d'Embark trouvée. Les sources de fans demandent la clé personnelle de chaque joueur, ou préviennent qu'elles peuvent casser. |
| **Battlefield 6, Delta Force, AION 2** | Aucune API officielle ouverte trouvée. Recherche moins poussée que pour les autres. |

## Ce que font les autres

Relevé le 24 décembre 2026.

- **OP.GG** ([page d'accueil](https://op.gg/)) : 17 jeux. Marqués « nouveau » : Time Takers et GTA 6. En bêta : Roblox, Pokémon Pokopia, Marvel Rivals, ARC Raiders, Slay the Spire 2, Counter-Strike 2, Fortnite, Diablo 4.
- **Tracker.gg** : l'[app PC](https://www.overwolf.com/app/tracker_network-tracker.gg), version 0.26.0 du 22 décembre 2026, couvre Battlefield 6, Fortnite, Siege, Roblox, WARDOGS et Deadlock. L'[app mobile](https://play.google.com/store/apps/details?id=network.tracker.app) cite aussi GTA 6, en base de données.
- **Blitz** ([menu du site](https://blitz.gg/fr/sign-in)) : League, TFT, VALORANT, Counter-Strike 2, Deadlock, Fortnite, Apex et Marvel Rivals. Ce sont exactement les huit jeux de Kairo.
- **Mobalytics** ([liste des jeux](https://mobalytics.gg/gamebase/games)) : surtout des guides, dont Path of Exile 2, Diablo 4, Borderlands 4, Marathon et 2XKO. Le site refuse la lecture automatique : la liste vient d'un moteur de recherche et peut dater de l'été.

Aucun des quatre ne met Dota 2 en avant dans ce que j'ai pu lire. Kairo se démarquerait donc avec lui.

## Adresses essayées

| Adresse | Réponse |
|---|---|
| `api.opendota.com/api/heroStats` | 200, 128 héros, sans clé |
| `api.opendota.com/api/players/{numéro}` et `/wl`, `/heroes`, `/totals`, `/counts`, `/recentMatches` | 200, essayé avec un joueur du classement public |
| `api.opendota.com/api/search?q=` | 200 |
| `www.dota2.com/datafeed/herodata?language=french` | 200, textes en français. `robots.txt` n'interdit rien, mais Valve ne documente pas cette adresse |
| `overfast-api.tekrop.fr/heroes/stats` | 200, écartée (voir plus haut) |
| `api.the-finals-leaderboard.com/v1/leaderboard/s1/crossplay` | 200 |
| `api.mojang.com`, `piston-meta.mojang.com` | 200 |
| `api.pubg.com/status` | 200, le reste demande une clé |
| `api.clashroyale.com/v1/cards` | 403, clé demandée |
| `osu.ppy.sh/api/v2` | 403, clé demandée |

## Points faibles de Dota 2 à connaître

- Les parties d'un joueur ne sont visibles que s'il a coché « Rendre disponibles les données des matchs publics » dans Dota 2.
- La limite d'OpenDota compte par connexion : deux joueurs dans la même maison la partagent. Une page de stats fait 6 demandes, plus la liste des héros, gardée 6 heures.
- La fiche des héros vient d'une adresse que Valve utilise pour son propre site, sans la documenter. Si elle change, les fiches tombent, mais la liste et les stats restent.
- OpenDota est fait par des bénévoles et ne garantit pas d'être toujours en ligne.
