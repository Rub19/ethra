let first = true;
export const refused = () => localStorage.mesure === "non" || navigator.globalPrivacyControl === true || navigator.doNotTrack === "1";
const send = (x) => { if (!refused()) fetch("/api/vu", { method: "POST", body: JSON.stringify(x), keepalive: true, credentials: "omit" }).catch(() => {}); };
export const vu = (page) => {
  const x = { p: page || "accueil" };
  if (first) {
    first = false;
    x.e = 1;
    try {
      const from = new URL(document.referrer);
      if (from.host !== location.host) x.r = from.hostname;
    } catch {}
  }
  send(x);
};
export const refuse = (no) => { no ? (localStorage.mesure = "non") : localStorage.removeItem("mesure"); };
document.addEventListener("click", (e) => { if (e.target.closest?.('a[href*="Kairo-Setup.exe"]')) send({ t: 1 }); });
if (/^\/app(\.html)?$/.test(location.pathname)) vu("app");
