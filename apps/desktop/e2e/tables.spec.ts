//! Suite E2E des tableaux Markdown dans le chat : Chrome réel, jamais jsdom.
//!
//! Reproduit le défaut vu sur la release 2.3.7 : un tableau à trois colonnes
//! dans une conversation étroite voyait sa première colonne écrasée jusqu'à
//! couper chaque mot (« Éta/pe », « Pa/qu/et »). Cause : `overflow-wrap:
//! anywhere` hérité de `.markdown` (min-content = 1 caractère) combiné à
//! `table { width: 100% }`.
//!
//! Garde-fous vérifiés : aucun mot d'en-tête ni de la première colonne n'est
//! coupé, le conteneur défile horizontalement au lieu de rétrécir les
//! colonnes, et la page ne déborde pas.

import { expect, test, type Page } from "@playwright/test";

const E2E_MODEL = "deepseek-ai/deepseek-v4.1-flash-1017";

// Tableau calqué sur celui de la capture d'écran (3 colonnes, cellules
// longues avec identifiants et empreintes insécables).
const TABLE = [
  "| Étape | Résultat | Preuve |",
  "| --- | --- | --- |",
  "| Paquet | `glm-desktop-2.3.7-1-x86_64.pkg.tar.zst` — 18 188 161 o, sha256 `e88e009b…83be43`, contenu vérifié | `sha256sum -c` → 2/2 Réussi |",
  "| AppImage | `GLM-Desktop_2.3.7_amd64.AppImage` — 117 357 048 o | bundlée à 20:44 après liaison du binaire release |",
  "| SHA256SUMS | `pkg/SHA256SUMS` | trois lignes, format 2.3.6 reproduit |",
  "| Git | `main` poussé (`0e43211..c6ef588`) | GLM Desktop 2.3.7 |",
].join("\n");

async function openSeededApp(page: Page) {
  await page.goto("/?e2e=1");
  await page.waitForSelector(".app-shell");
  await page.evaluate(() => {
    const e2e = (window as unknown as { __glmE2E?: { seed: () => void } }).__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.seed();
  });
  await expect(page.locator(".composer")).toBeVisible();
}

/** Injecte la conversation contenant le tableau dans le store du chat. */
async function seedTableMessage(page: Page, content: string) {
  await page.evaluate(
    ({ model, markdown }) => {
      const e2e = (
        window as unknown as {
          __glmE2E?: { chat: { setState: (state: unknown) => void } };
        }
      ).__glmE2E;
      if (!e2e) throw new Error("Point d'entrée E2E absent");
      const now = Date.now();
      e2e.chat.setState({
        status: "idle",
        stream: null,
        error: null,
        messages: [
          {
            id: "e2e-table-1",
            sessionId: "e2e-session-0",
            role: "user",
            content: "Récapitulatif de la release 2.3.7 en tableau.",
            reasoning: null,
            model: null,
            tokensIn: null,
            tokensOut: null,
            createdAt: now - 2000,
            seq: 1,
          },
          {
            id: "e2e-table-2",
            sessionId: "e2e-session-0",
            role: "assistant",
            content: markdown,
            reasoning: null,
            model,
            tokensIn: null,
            tokensOut: null,
            createdAt: now - 1000,
            seq: 2,
          },
        ],
      });
    },
    { model: E2E_MODEL, markdown: content },
  );
  await expect(page.locator(".markdown .table-scroll table")).toBeVisible();
}

/**
 * Mesure en page : nombre de lignes occupées par le texte de chaque cellule
 * (une cellule dont un mot est coupé en produit au moins deux) et largeurs.
 */
async function measureCells(page: Page) {
  return page.evaluate(() => {
    const cells = Array.from(
      document.querySelectorAll<HTMLTableCellElement>(".markdown .table-scroll th, .markdown .table-scroll td"),
    );
    const linesOf = (cell: HTMLTableCellElement) => {
      const range = document.createRange();
      range.selectNodeContents(cell);
      const tops = new Set<number>();
      for (const rect of Array.from(range.getClientRects())) {
        if (rect.width > 0 && rect.height > 0) tops.add(Math.round(rect.top));
      }
      return tops.size;
    };
    const wrapper = document.querySelector<HTMLElement>(".table-scroll")!;
    const table = wrapper.querySelector("table")!;
    return {
      cells: cells.map((cell) => ({
        tag: cell.tagName.toLowerCase(),
        text: (cell.textContent ?? "").trim(),
        lines: linesOf(cell),
        width: cell.getBoundingClientRect().width,
        // Contenu plus large que la cellule = débordement visuel (texte qui
        // sort du cadre), ce qu'on ne veut jamais.
        overflow: cell.scrollWidth - cell.clientWidth,
      })),
      wrapper: {
        clientWidth: wrapper.clientWidth,
        scrollWidth: wrapper.scrollWidth,
        overflowX: getComputedStyle(wrapper).overflowX,
      },
      tableWidth: table.getBoundingClientRect().width,
      doc: {
        scrollWidth: document.documentElement.scrollWidth,
        clientWidth: document.documentElement.clientWidth,
      },
    };
  });
}

/** Largeur d'un mot rendu dans la police de la cellule (mesure indépendante). */
async function wordWidth(page: Page, text: string) {
  return page.evaluate((word) => {
    const probe = document.createElement("span");
    const cell = document.querySelector<HTMLTableCellElement>(
      ".markdown .table-scroll th, .markdown .table-scroll td",
    )!;
    const style = getComputedStyle(cell);
    probe.style.cssText = `position:absolute;visibility:hidden;white-space:nowrap;font:${style.font};font-size:${style.fontSize};font-weight:${style.fontWeight};`;
    probe.textContent = word;
    document.body.appendChild(probe);
    const width = probe.getBoundingClientRect().width;
    probe.remove();
    return width;
  }, text);
}

test("un tableau Markdown garde ses colonnes lisibles en conversation étroite", async ({
  page,
}) => {
  // Panneau latéral ouvert : la colonne de chat devient étroite, exactement
  // comme sur la capture où la première colonne s'effondrait.
  await page.setViewportSize({ width: 1024, height: 680 });
  await openSeededApp(page);
  await page.evaluate(() => {
    const e2e = (window as unknown as { __glmE2E?: { app: { setState: (s: unknown) => void } } })
      .__glmE2E;
    if (!e2e) throw new Error("Point d'entrée E2E absent");
    e2e.app.setState({ panelOpen: true });
  });
  await expect(page.locator(".side-panel")).toBeVisible();

  await seedTableMessage(page, TABLE);

  const report = await measureCells(page);

  // 1. Les en-têtes restent sur une seule ligne (fini « Éta/pe »).
  const headers = report.cells.filter((cell) => cell.tag === "th");
  expect(headers.map((cell) => cell.text)).toEqual(["Étape", "Résultat", "Preuve"]);
  for (const header of headers) {
    expect(
      header.lines,
      `en-tête « ${header.text} » coupé sur ${header.lines} lignes`,
    ).toBe(1);
    expect(header.width).toBeGreaterThan(0);
  }

  // 2. Les libellés de la première colonne ne sont jamais coupés en syllabes.
  const firstColumn = report.cells.filter(
    (cell, index) => index % 3 === 0 && cell.tag === "td",
  );
  expect(firstColumn.map((cell) => cell.text)).toEqual([
    "Paquet",
    "AppImage",
    "SHA256SUMS",
    "Git",
  ]);
  for (const cell of firstColumn) {
    expect(
      cell.lines,
      `cellule « ${cell.text} » coupée sur ${cell.lines} lignes`,
    ).toBe(1);
  }

  // 3. La largeur de la première colonne couvre son mot le plus long.
  const longest = "SHA256SUMS";
  const needed = await wordWidth(page, longest);
  const firstWidth = Math.min(...firstColumn.map((cell) => cell.width));
  expect(firstWidth).toBeGreaterThanOrEqual(needed);

  // 4. Le tableau tient dans la colonne étroite : ce sont les colonnes de
  //    détail qui se resserrent, pas la première qui s'effondre.
  expect(report.wrapper.overflowX).toBe("auto");
  expect(report.wrapper.scrollWidth).toBeLessThanOrEqual(report.wrapper.clientWidth + 1);
  expect(report.tableWidth).toBeLessThanOrEqual(report.wrapper.clientWidth + 1);
  expect(report.doc.scrollWidth).toBeLessThanOrEqual(report.doc.clientWidth);

  // 5. Les trois colonnes sont rendues avec une largeur exploitable.
  for (const cell of report.cells) {
    expect(cell.width).toBeGreaterThanOrEqual(24);
  }

  // 6. Le tableau tient dans son conteneur de défilement (largeur finie).
  expect(report.tableWidth).toBeLessThanOrEqual(
    Math.max(report.wrapper.clientWidth, report.wrapper.scrollWidth) + 1,
  );

  if (process.env.E2E_CAPTURE === "1") {
    await page.screenshot({ path: "e2e-artifacts/table-markdown.png" });
  }
});

test("un tableau à jeton très long reste dans le panneau sans casser les libellés", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 680 });
  await openSeededApp(page);

  const wide = [
    "| Étape | Résultat | Preuve |",
    "| --- | --- | --- |",
    "| Empreinte | `3b1c9efdfde7955cd2c2613f0733ae2ed89cee993f312ed64a23f70d244914ad` | archive du tag `v2.3.7` |",
    "| Paquet | `glm-desktop-2.3.7-1-x86_64.pkg.tar.zst` | 18 188 161 o |",
  ].join("\n");

  await seedTableMessage(page, wide);
  const report = await measureCells(page);

  // Les libellés courts restent entiers : seule la cellule de l'empreinte est
  // coupée (jeton trop long), ou le conteneur défile — jamais les deux mots
  // de la première colonne en syllabes.
  for (const header of report.cells.filter((cell) => cell.tag === "th")) {
    expect(header.lines, `en-tête « ${header.text} » coupé`).toBe(1);
  }
  const libelles = report.cells.filter(
    (cell, index) => index % 3 === 0 && cell.tag === "td",
  );
  for (const cell of libelles) {
    expect(cell.lines, `cellule « ${cell.text} » coupée sur ${cell.lines} lignes`).toBe(1);
  }

  // Aucun texte ne déborde de sa cellule.
  for (const cell of report.cells) {
    expect(cell.overflow, `débordement de ${cell.overflow}px dans « ${cell.text} »`).toBeLessThanOrEqual(1);
  }

  // La page ne déborde pas ; le tableau tient dans le conteneur ou défile
  // horizontalement dans celui-ci.
  expect(report.doc.scrollWidth).toBeLessThanOrEqual(report.doc.clientWidth);
  expect(report.tableWidth).toBeLessThanOrEqual(
    Math.max(report.wrapper.clientWidth, report.wrapper.scrollWidth) + 1,
  );
  expect(report.wrapper.scrollWidth).toBeGreaterThanOrEqual(report.wrapper.clientWidth);
});
