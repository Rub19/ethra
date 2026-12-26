<!-- ░░ HEADER ░░ -->
<div align="center">
  <img src="https://capsule-render.vercel.app/api?type=waving&color=0:0d1117,50:38BDF8,100:0d1117&height=110&section=header" width="100%" />

  <h1>Kairo</h1>
  <p><strong>Tracker de jeux gratuit et open source pour Windows — League of Legends, VALORANT &amp; TFT</strong></p>

  <img src="https://readme-typing-svg.demolab.com?font=JetBrains+Mono&size=14&pause=1400&color=38BDF8&center=true&vCenter=true&width=480&lines=League+of+Legends+%7C+VALORANT+%7C+TFT;Builds+auto%2C+overlays+en+jeu+%26+tier+lists;Aucune+cle+API+Riot+requise+%E2%80%94+Tauri+%26+Rust" alt="Kairo" />

  <br/><br/>

  <p>
    <a href="https://kairo.ethone.dev">
      <img src="https://img.shields.io/badge/Site-kairo.ethone.dev-0d1117?style=for-the-badge&logo=googlechrome&logoColor=38BDF8&labelColor=161b22" alt="Site de Kairo" />
    </a>
    <a href="https://github.com/Rub19/kairo/releases/latest/download/Kairo-Setup.exe">
      <img src="https://img.shields.io/badge/Télécharger-Kairo-0d1117?style=for-the-badge&logo=windows&logoColor=38BDF8&labelColor=161b22" alt="Télécharger Kairo" />
    </a>
    <a href="https://github.com/Rub19/kairo/releases">
      <img src="https://img.shields.io/badge/GitHub-Releases-0d1117?style=for-the-badge&logo=github&logoColor=38BDF8&labelColor=161b22" alt="Releases" />
    </a>
    <img src="https://img.shields.io/badge/Tauri-Rust%20%2B%20TS-0d1117?style=for-the-badge&logo=tauri&logoColor=38BDF8&labelColor=161b22" alt="Tauri" />
  </p>

  <p>
    <img src="https://skillicons.dev/icons?i=tauri,rust,ts,vite,html,css" alt="Stack" />
  </p>
</div>

<br/>

## Aperçu

<div align="center">
  <img src="docs/readme/equipement.jpg" alt="Équipement VALORANT dans Kairo" width="860" />
</div>

<br/>

<div align="center">
  <img src="docs/readme/augments.jpg" alt="Tier des augments en jeu" width="560" />
  <img src="docs/readme/minuteurs.jpg" alt="Minuteurs en jeu" width="240" />
</div>

<br/>

## Téléchargement

- **Site officiel : [kairo.ethone.dev](https://kairo.ethone.dev)**
- **[Kairo pour Windows (installeur x64)](https://github.com/Rub19/kairo/releases/latest/download/Kairo-Setup.exe)** · [Toutes les versions](https://github.com/Rub19/kairo/releases)

> L'installeur n'est pas signé : Windows SmartScreen peut afficher « Windows a protégé votre ordinateur ». Clique sur **Informations complémentaires → Exécuter quand même**.

<br/>

## Fonctionnalités

| Domaine | Détails |
| :--- | :--- |
| **Profil &amp; Historique** | Rangs, historique détaillé avec badges, page dédiée par partie (notes, courbe CS / or / XP, carte de partage) et champions joués |
| **Tier list &amp; Builds méta** | Runes, objets, ordre des compétences et counters via OP.GG (Faille de l'invocateur et ARAM) |
| **Partie en cours &amp; Import** | Rang, winrate et mains dès la sélection des champions ; import automatique des runes, sorts et item set |
| **Overlays en jeu** | Timers et alertes d'objectifs, ordre des compétences, benchmark de lane, valeur des objets et stats *(mode fenêtré sans bordure requis)* |
| **VALORANT** | Rang d'acte et peak rank, historique (ACS, ADR, HS%, first kills), page de match par manche, rangs en sélection d'agents *(les profils masqués restent masqués)* |
| **Personnalisation** | Avatar au choix parmi la bibliothèque ETHONE ou image locale |

<br/>

## Comment ça marche

Aucune clé API Riot n'est nécessaire : l'application communique directement avec les clients locaux installés sur ton PC.

- **Client LoL (LCU)** : profils, historique, rangs, sélection des champions, import des runes / sorts / item sets.
- **Live Client Data API (`127.0.0.1:2999`)** : overlays temps réel en partie.
- **OP.GG** : tier lists et builds méta.
- **Data Dragon / CommunityDragon** : images et données statiques.
- **Client Riot local (VALORANT)** : profil, rangs, historique et partie en cours ; assets via `valorant-api.com`.

<br/>

## Développement

```bash
npm install
npm run tauri dev
```

Générer un installeur et une mise à jour signée dans `release/` *(nécessite la clé `~/.tauri/kairo-updater.key`)* :

```bash
npm run release -- "Notes de version"
```

---

*Kairo n'est pas approuvé par Riot Games et ne reflète pas les opinions de Riot Games ni de quiconque officiellement impliqué dans la production ou la gestion des propriétés de Riot Games. League of Legends, VALORANT et Teamfight Tactics sont des marques de Riot Games, Inc.*

## Schéma des données

```mermaid
flowchart LR
    L[Client LoL<br/>LCU] --> K((Kairo))
    G[Live Client Data<br/>127.0.0.1:2999] --> K
    V[Client Riot<br/>VALORANT] --> K
    O[OP.GG] --> K
    D[Data Dragon<br/>CommunityDragon] --> K
    K --> P[Profil et historique]
    K --> Ov[Overlays en jeu]
```

<br/>

<!-- ░░ FOOTER ░░ -->
<div align="center">
  <br/>
  <img src="https://capsule-render.vercel.app/api?type=waving&color=0:0d1117,50:38BDF8,100:0d1117&height=80&section=footer" width="100%" />
</div>
