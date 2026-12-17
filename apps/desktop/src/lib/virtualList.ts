import { useLayoutEffect, useState, type RefObject } from "react";

/** Les listes plus petites que ce seuil restent rendues intégralement. */
export const VIRTUALIZE_THRESHOLD = 100;

/**
 * Calcule la distance entre le haut du conteneur de défilement et celui de la
 * liste virtualisée, pour que les positions du virtualiseur restent exactes
 * quand la liste est précédée d'un en-tête ou de filtres.
 */
export function useScrollMargin(
  scrollRef: RefObject<HTMLElement | null>,
  listRef: RefObject<HTMLElement | null>,
  enabled: boolean,
  trigger: string | number,
): number {
  const [margin, setMargin] = useState(0);

  useLayoutEffect(() => {
    if (!enabled) return;
    function measure() {
      const scroll = scrollRef.current;
      const list = listRef.current;
      if (!scroll || !list) return;
      const next = Math.max(
        0,
        Math.round(
          list.getBoundingClientRect().top - scroll.getBoundingClientRect().top + scroll.scrollTop,
        ),
      );
      setMargin((current) => (current === next ? current : next));
    }
    measure();
    const observer = typeof ResizeObserver !== "undefined" ? new ResizeObserver(measure) : null;
    if (scrollRef.current) observer?.observe(scrollRef.current);
    if (listRef.current) observer?.observe(listRef.current);
    window.addEventListener("resize", measure);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, [enabled, scrollRef, listRef, trigger]);

  return enabled ? margin : 0;
}
