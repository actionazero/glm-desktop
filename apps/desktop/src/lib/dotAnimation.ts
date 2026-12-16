/**
 * Ordonnanceur unique des animations d'avatars.
 *
 * Les animations CSS infinies sur les SVG internes des avatars saturaient
 * WebKitGTK (~45 % CPU au repos, gel/crash). On pilote donc des transitions
 * courtes avec un seul intervalle global : clignement des yeux, animation de
 * la bouche lorsqu'un avatar `speaking` parle pendant le travail de l'agent,
 * et léger mouvement des états actifs sans zoom avant/arrière. L'avatar au
 * repos ne zoome plus (pas de respiration).
 */
export function startDotAnimation(): () => void {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return () => undefined;
  }
  const body = document.body;
  const reducedMotion =
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reducedMotion) return () => undefined;

  const canAnimate = () => !body.classList.contains("no-animations");

  // Clignement bref toutes les 5 s (uniquement quand il y a des avatars).
  let blinkTimer = 0;
  const blinkTimerId = window.setInterval(() => {
    if (!canAnimate() || !body.querySelector(".dot")) return;
    body.classList.add("dots-blink");
    window.clearTimeout(blinkTimer);
    blinkTimer = window.setTimeout(() => body.classList.remove("dots-blink"), 100);
  }, 5000);

  // Parole : la bouche s'ouvre et se ferme tant qu'un avatar `speaking`
  // est monté (réponse en streaming pendant que l'agent travaille).
  let talk = false;
  const talkTimer = window.setInterval(() => {
    const speaking = body.querySelector(".dot--speaking");
    if (!canAnimate() || !speaking) {
      if (talk) {
        talk = false;
        body.classList.remove("dots-talk");
      }
      return;
    }
    talk = !talk;
    body.classList.toggle("dots-talk", talk);
  }, 160);

  // États actifs : léger déplacement (sans zoom) seulement si un avatar
  // `thinking` ou `speaking` est monté (streaming, chargement).
  let tick = false;
  const tickTimer = window.setInterval(() => {
    const active = body.querySelector(".dot--thinking, .dot--speaking");
    if (!canAnimate() || !active) {
      if (tick) {
        tick = false;
        body.classList.remove("dots-tick");
      }
      return;
    }
    tick = !tick;
    body.classList.toggle("dots-tick", tick);
  }, 900);

  return () => {
    window.clearInterval(blinkTimerId);
    window.clearTimeout(blinkTimer);
    window.clearInterval(talkTimer);
    window.clearInterval(tickTimer);
    body.classList.remove("dots-blink", "dots-talk", "dots-tick");
  };
}
