# Kairo

Tracker de jeux gratuit et open source, inspiré de Blitz / tracker.gg. App desktop Windows (Rust). Jeux supportés : League of Legends, VALORANT, Teamfight Tactics, Counter-Strike 2, Deadlock, Fortnite, Apex Legends, Marvel Rivals, Dota 2, Rocket League, les échecs (Chess.com, Lichess), TETR.IO et Slay the Spire 2.

**Site officiel : [kairo.ethone.dev](https://kairo.ethone.dev)**

## Télécharger

**[⬇ Kairo pour Windows (installeur)](https://github.com/Rub19/kairo/releases/latest/download/Kairo-Setup.exe)**

Toutes les versions : [Releases](https://github.com/Rub19/kairo/releases). L'installeur n'est pas signé : Windows SmartScreen peut afficher « Windows a protégé votre ordinateur », clique sur « Informations complémentaires » puis « Exécuter quand même ».

## Fonctionnalités

- **Profil** : rangs, historique détaillé avec badges, page de chaque partie (notes, courbe CS / or / XP, carte de partage), champions joués.
- **Tier list** et **builds méta** (runes, objets, ordre des compétences, counters) via OP.GG, Faille et ARAM.
- **Partie en cours** : rang, winrate et mains de chaque joueur dès la sélection des champions.
- **Import auto** des runes, sorts et item set en sélection.
- **Overlays en jeu** : timers et alertes d'objectifs, ordre des compétences, benchmark de lane, valeur des objets, stats.
- **VALORANT** : rang de l'acte et meilleur rang, historique avec ACS / ADR / HS% / first kills, page de match avec manches et tableau des scores, rangs de tous les joueurs dès la sélection des agents (les joueurs masqués restent masqués).
- **Avatar** au choix parmi la bibliothèque ETHONE ou ta propre photo.

## Comment ça marche

Aucune clé API Riot nécessaire : comme Blitz, l'app parle au client League installé sur ton PC.

- **Client LoL (LCU)** : profils, historique, rangs, champ select, import runes / sorts / item sets.
- **Live Client Data API** (`127.0.0.1:2999`) : overlays en jeu.
- **OP.GG** : tier list et builds méta.
- **Data Dragon / CommunityDragon** : images et données statiques.
- **Client Riot (VALORANT)** : profil, rangs, historique et partie en cours via le client Riot local ; images et données via valorant-api.com.

Overlays : mets le jeu en **mode fenêtré sans bordure**.

## Développer

```bash
npm install
npm run tauri dev
```

Installeur et mise à jour signée : `npm run release -- "Notes de version"` (sortie dans `release/`). Il faut la clé de signature dans `~/.tauri/kairo-updater.key`.

Kairo n'est pas approuvé par Riot Games et ne reflète pas les opinions de Riot Games ni de quiconque officiellement impliqué dans la production ou la gestion des propriétés de Riot Games. League of Legends, VALORANT et Teamfight Tactics sont des marques de Riot Games, Inc.
