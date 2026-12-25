# Ce qui manque

État du 25 décembre 2026. Tout est sur GitHub dans `refonte-lol`. Aucune version n'est publiée et le site n'est pas à jour en ligne.

## À faire avant le 6 janvier 2027

La saison 2026 de League finit le 6 janvier 2027 à 23 h 59. Pour garder le rang 2026 d'un joueur, il faut que la nouvelle version soit publiée avant, et qu'il ouvre Kairo avec League lancé avant cette date.

1. Copier la clé de signature `kairo-updater.key` depuis l'autre PC vers `C:\Users\storm\.tauri\`. Ne jamais la mettre sur GitHub.
2. Publier la version.

## L'app

Tout est réuni dans `refonte-lol` : saison 2027, Dota 2, tier list par rang, builds personnels, sensibilité et viseurs, visée VALORANT, rôles ennemis, objectif et carnet de duel en overlay. Les tests passent et chaque page a été regardée à l'écran avec de fausses données.

Pas encore fait :

- Essayer les nouveaux overlays et les rôles ennemis dans une vraie partie de League.
- Vérifier l'heure exacte du début de la saison 2027. Le code prend le 7 janvier 2027 à minuit.
- Comparer la mémoire avec la 0.7.1 : les grandes images sont gardées plus nettes. Maximum vu pendant les essais : 245 Mo.
- Tier list par rang : les chiffres sont demandés à OP.GG champion par champion. Vérifier que ces demandes sont acceptées par OP.GG.

## Mettre le site en ligne

Le site avec la page admin et les pages légales n'est pas encore sur kairo.ethone.dev.

1. `wrangler login`
2. Dans `site` : `wrangler d1 create kairo-stats`, puis mettre l'identifiant reçu à la place de `A_REMPLACER` dans `wrangler.jsonc`.
3. `wrangler d1 migrations apply kairo-stats --remote`
4. `wrangler secret put ADMIN_KEY`, avec une clé d'au moins 16 caractères choisie par toi.
5. `wrangler deploy`

À compléter dans les pages légales :

- Une adresse e-mail de contact. Pour l'instant, la page renvoie vers GitHub, qui est public.
- Le téléphone de l'hébergeur Cloudflare, non trouvé.
- Ton identité, si Kairo rapporte de l'argent un jour.
- Une relecture par une personne du métier. Ces pages réduisent les risques, elles ne garantissent pas l'absence de problème.

## À décider : règles de Riot

L'étude `docs/OVERLAYS.md` signale des points déjà présents dans Kairo. Rien n'a été changé.

1. VALORANT : le rang et les stats des 10 joueurs sont affichés sans leur accord, alors que Riot le demande.
2. VALORANT : le nom d'un joueur masqué est caché, mais ses stats restent visibles.
3. League : un nom caché par le mode streamer pourrait être retrouvé et affiché. À vérifier avec le vrai client.
4. Vérifier si Kairo est enregistré sur le portail développeur de Riot.

## Idées pas commencées

- Lineups VALORANT et fiche joueur Counter-Strike 2 : aucun code.
- Overlay TFT : fiche de composition choisie avant la partie, recettes d'objets.
- Rocket League en direct, puis PUBG (clé gratuite à créer).
- Suivre la refonte de League annoncée pour 2027 : elle change le client dont Kairo dépend.
