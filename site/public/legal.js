import { refuse, refused } from "/mesure.js";

const CONTACT = "rubens@ethone.dev";
const DATE = "24 décembre 2026";

export default ({ h, later }) => {
  const head = (title, sub) => h`<h1>${title}</h1><p class="sub">${sub} Mis à jour le ${DATE}.</p>`;
  const contact = h`<a href="mailto:${CONTACT}">${CONTACT}</a>`;
  const choice = () => {
    later(() => {
      const b = document.querySelector("[data-mesure]"), s = document.querySelector("[data-etat]");
      const own = () => localStorage.mesure === "non";
      const paint = () => {
        s.textContent = own() ? "Tu n'es pas compté sur ce navigateur." : refused() ? "Ton navigateur demande à ne pas être suivi : tu n'es pas compté." : "Tes visites comptent dans les totaux.";
        b.textContent = own() ? "Me compter à nouveau" : "Ne pas me compter";
        b.hidden = refused() && !own();
      };
      b.onclick = () => { refuse(!own()); paint(); };
      paint();
    });
    return h`<p data-etat role="status"></p><p><button class="btn small" type="button" data-mesure>Ne pas me compter</button></p>`;
  };

  const confidentialite = async () => ["Confidentialité", h`<div class="text">${head("Confidentialité", "Pas de compte, pas de publicité, pas de revente de données.")}
<h2>Qui est responsable</h2><p>L'éditeur de Kairo, présenté dans les <a href="/mentions-legales">mentions légales</a>. Pour toute question ou demande sur tes données, écris à ${contact}.</p>
<h2>Les totaux de visites</h2><p>Kairo compte les visites pour savoir quelles pages servent. À chaque page ouverte, le serveur ajoute 1 à des totaux par jour : le type de page, le pays, téléphone ou ordinateur, le site d'où tu viens et les clics sur Télécharger.</p><p>Ces totaux ne contiennent ni ton adresse IP, ni un identifiant, ni le nom du joueur que tu regardes. Ils sont effacés après 25 mois et ne sont donnés à personne.</p>${choice()}
<h2>Quand tu cherches un joueur</h2><p>Le pseudo, le tag et la région sont envoyés au service qui a les statistiques : OP.GG pour League of Legends, et Steam, Fortnite-API, Apex Legends Status, PUBG ou RivalsTracker quand l'app demande un autre jeu. La réponse est gardée de 2 à 30 minutes en mémoire, pour ne pas redemander la même chose.</p><p>Base légale : l'intérêt légitime d'afficher des statistiques de jeu déjà publiques. Si tu ne veux plus que ton profil s'affiche ici, demande-le par ${contact}. Pour le retirer à la source, vois avec le service ou l'éditeur du jeu.</p>
<h2>Ton adresse IP</h2><p>Comme pour tout site, elle est nécessaire pour t'envoyer les pages. Cloudflare, notre hébergeur, la traite pour la sécurité et le bon fonctionnement. Kairo s'en sert un court instant pour limiter les abus, sans l'enregistrer.</p><p>Les images de jeu viennent directement de Riot Games, de CommunityDragon et d'OP.GG, et la page de l'app interroge GitHub. Ces services voient donc aussi ton adresse IP. Certains sont situés hors de l'Union européenne, notamment aux États-Unis.</p>
<h2>L'app Windows</h2><p>Ton historique, tes réglages, tes notes et le résumé de ton année sont enregistrés sur ton PC. Pour préparer ce résumé, l'app met à jour deux fois par jour les jeux dont tu as déjà ouvert les stats. L'app interroge les clients de jeu installés et les services de statistiques, comme OpenDota pour Dota 2 ou PUBG pour le détail des parties, et demande à GitHub s'il existe une mise à jour. Pour certains jeux, elle passe par notre serveur, avec les mêmes règles que ce site.</p>
<h2>Tes droits</h2><p>Tu peux demander l'accès, la correction ou l'effacement des données qui te concernent, ou t'opposer à leur utilisation. Si la réponse ne te convient pas, tu peux saisir la <a href="https://www.cnil.fr/fr/plaintes">CNIL</a>.</p></div>`];

  const cookies = async () => ["Cookies", h`<div class="text">${head("Cookies", "Aucun cookie pour les visiteurs.")}
<h2>Pourquoi il n'y a pas de bandeau</h2><p>Kairo n'utilise ni publicité, ni outil de suivi, ni cookie de mesure d'audience. Il n'y a donc rien à accepter.</p>
<h2>Ce que ton navigateur garde</h2><p>Seulement tes choix, pour que le site reste comme tu l'as réglé. Ils restent dans ton navigateur jusqu'à ce que tu les effaces.</p>
<table class="tbl"><thead><tr><th>Nom</th><th>À quoi ça sert</th></tr></thead><tbody><tr><td>theme</td><td>Thème clair ou sombre</td></tr><tr><td>region</td><td>Ta dernière région de recherche</td></tr><tr><td>kairo-ma-tier-list</td><td>La tier list que tu as créée</td></tr><tr><td>mesure</td><td>Ton refus d'être compté dans les totaux</td></tr></tbody></table>
<p>Pour tout effacer, vide les données du site dans les réglages de ton navigateur.</p>
<h2>Le seul cookie</h2><p>« __Host-kairo_admin » est posé uniquement quand l'administrateur se connecte à sa page privée. Il dure 8 heures.</p>
<h2>Les autres services</h2><p>Les images viennent de services extérieurs, cités dans la page <a href="/confidentialite">Confidentialité</a>.</p></div>`];

  const mentions = async () => ["Mentions légales", h`<div class="text">${head("Mentions légales", "Qui fait Kairo, et avec quoi.")}
<h2>Éditeur</h2><p>Kairo est édité par un particulier, connu sous le pseudo Rub19, à titre non professionnel. La loi française du 21 juin 2004 (LCEN) lui permet de ne pas publier son identité ici.</p><p>Contact : ${contact}.</p>
<h2>Hébergeur</h2><p>Cloudflare, Inc., 101 Townsend Street, San Francisco, CA 94107, États-Unis. <a href="https://www.cloudflare.com">cloudflare.com</a></p><p>L'app et son code sont hébergés par GitHub, Inc.</p>
<h2>Marques et images</h2><p>Kairo a été créé selon la politique « Legal Jibber Jabber » de Riot Games, avec des éléments qui appartiennent à Riot Games. Riot Games n'approuve pas et ne sponsorise pas ce projet.</p><p>League of Legends, VALORANT et Teamfight Tactics sont des marques de Riot Games, Inc. PUBG, PLAYERUNKNOWN’S BATTLEGROUNDS and all related logos are trademarks of PUBG Corporation or its affiliates.</p><p>Les autres jeux et leurs marques appartiennent à leurs éditeurs. Kairo n'est lié à aucun d'eux.</p>
<h2>Statistiques</h2><p>Les chiffres viennent de services extérieurs et peuvent contenir des erreurs ou du retard. Ils sont donnés à titre d'information, sans garantie.</p>
<h2>Signaler un contenu</h2><p>Si un contenu porte atteinte à tes droits, écris à ${contact} en donnant l'adresse de la page.</p>
<h2>Données personnelles</h2><p>Tout est expliqué dans <a href="/confidentialite">Confidentialité</a> et <a href="/cookies">Cookies</a>.</p></div>`];

  return { confidentialite, cookies, "mentions-legales": mentions };
};
