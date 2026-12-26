# PUBG : ce qu'il reste à faire

Écrit le 26 décembre 2026, pour Rub19 et son autre Claude.

## Où ça en est

- [x] Compte développeur PUBG et clé créés par Rub19 (10 demandes par minute).
- [x] Clé ajoutée sur Cloudflare : secret `PUBG_KEY` du Worker `kairo`.
- [x] Site en ligne : `https://kairo.ethone.dev/api/stats-pubg?name=chocoTaco&plat=steam` répond.
- [x] Phrase sur la marque PUBG dans les mentions légales du site.
- [ ] Page PUBG testée dans l'app, puis envoyée sur GitHub.
- [ ] Version 0.7.2 publiée avec la page PUBG.
- [ ] Demande de hausse de limite envoyée par Rub19.
- [ ] Réponse de PUBG reçue. Il n'y a rien à changer dans le code : la nouvelle limite s'applique à la même clé.

## Règles à garder

- La clé ne va jamais dans un fichier, un dépôt (même privé) ou une conversation. PUBG demande de ne jamais la mettre dans l'app : [API Keys](https://documentation.pubg.com/en/api-keys.html).
- Une seule clé par application. Ne pas en créer plusieurs pour contourner la limite.
- Pas de logo PUBG sans accord écrit. L'image du jeu dans Kairo est un dessin maison.
- Garder la phrase « PUBG, PLAYERUNKNOWN'S BATTLEGROUNDS and all related logos are trademarks of PUBG Corporation or its affiliates. »
- Ne jamais faire payer une fonction qui utilise ces données. Les pubs et les dons sans avantage sont permis.
- Chercher un joueur seulement quand quelqu'un ouvre la page. Pas de recherche en masse.

Sources : [conditions](https://developer.pubg.com/tos), [guide](https://documentation.pubg.com/en/usage.html), [limites](https://documentation.pubg.com/en/rate-limits.html).

## Comment ça marche

1. L'app envoie le pseudo et la plateforme à `site/worker.js`, route `stats-pubg`.
2. `site/pubg.js` fait 4 demandes à PUBG : joueur, saison, depuis les débuts, classé. Une cinquième sert à lire la liste des saisons, gardée 12 heures.
3. La réponse est gardée 30 minutes, comme le conseille le guide de PUBG.
4. `native/src/pubg.rs` lit ensuite les 12 dernières parties directement chez PUBG. Elles ne demandent pas de clé et ne comptent pas dans la limite.

Avec 10 demandes par minute, environ 2 nouveaux joueurs par minute peuvent être servis. Au-delà, Kairo affiche « Trop de demandes d'un coup ».

Test sans PUBG : `python tools/faux_pubg.py 8791` dans `native`, puis `e2e/pubg.txt` avec `KAIRO_PUBG_HOST=http://127.0.0.1:8791`.

## Demander plus de demandes par minute

À envoyer par Rub19, une fois la 0.7.2 publiée : PUBG veut un exemple qui marche. Sur https://developer.pubg.com, ouvrir **My Apps**, puis **I need a higher limit**.

| Question | Réponse |
|---|---|
| Conditions d'utilisation lues et acceptées | Yes, après les avoir lues. Il faut avoir 18 ans ou plus. |
| Règles sur la marque | Yes |
| Règles sur l'argent | Yes, tant que Kairo est gratuit et sans accès payant |
| Pages sur les limites et le guide lues | Yes, après les avoir lues |

Texte à coller :

```text
Kairo (https://kairo.ethone.dev) is a free, open source stats tracker for Windows: https://github.com/Rub19/kairo

How it works: the user types their own player name in the app. The app calls our server, and only our server calls the PUBG API. The key is never stored in the app.

Requests: one player lookup uses 4 requests (player, season stats, lifetime stats, ranked stats). They are only made when a user opens the PUBG page.

Caching: each player is cached for 30 minutes and the season list for 12 hours.

Why we need more: all users share this one key, so 10 RPM only serves about 2 new players per minute. We would like 100 RPM.

Working sample: https://kairo.ethone.dev/api/stats-pubg?name=chocoTaco&plat=steam
```

S'ils demandent le nombre d'utilisateurs, donner le vrai chiffre : il est sur https://kairo.ethone.dev/admin (téléchargements et visites).
