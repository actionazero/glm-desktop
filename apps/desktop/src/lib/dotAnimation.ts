/**
 * Ordonnanceur unique des animations d'avatars.
 *
 * Les animations CSS infinies sur les SVG internes des avatars saturaient
 * WebKitGTK (~45 % CPU au repos, gel/crash). On pilote donc des transitions
 * HTML courtes et espacées avec un seul intervalle global : respiration des
 * avatars au repos, clignement des yeux, et animation rapide uniquement
 * lorsqu'un avatar `thinking`/`speaking` est présent.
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

  // Respiration douce : transition de 0,5 s toutes les 4,5 s (faible duty
  // cycle pour laisser WebKitGTK au repos entre deux mouvements).
  let inhale = canAnimate();
  body.classList.toggle("dots-inhale", inhale);
  const breathTimer = window.setInterval(() => {
    if (!canAnimate()) {
      if (inhale) {
        inhale = false;
        body.classList.remove("dots-inhale");
      }
      return;
    }
    inhale = !inhale;
    body.classList.toggle("dots-inhale", inhale);
  }, 4500);

  // Clignement bref toutes les 5 s (uniquement quand il y a des avatars).
  let blinkTimer = 0;
  const blinkTimerId = window.setInterval(() => {
    if (!canAnimate() || !body.querySelector(".dot")) return;
    body.classList.add("dots-blink");
    window.clearTimeout(blinkTimer);
    blinkTimer = window.setTimeout(() => body.classList.remove("dots-blink"), 100);
  }, 5000);

  // États actifs : petite oscillation rapide seulement si un avatar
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
    window.clearInterval(breathTimer);
    window.clearInterval(blinkTimerId);
    window.clearTimeout(blinkTimer);
    window.clearInterval(tickTimer);
    body.classList.remove("dots-inhale", "dots-blink", "dots-tick");
  };
}
