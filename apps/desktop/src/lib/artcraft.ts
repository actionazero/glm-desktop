import { invoke } from "@tauri-apps/api/core";
import type {
  ArtCraftApp,
  ArtCraftArtifact,
  ArtCraftTestResult,
  ArtCraftTool,
} from "@glm/shared";
import { inTauri } from "./tauri";

export interface ArtCraftE2EMock {
  apps: ArtCraftApp[];
  artifacts: ArtCraftArtifact[];
  logs: Record<string, string>;
  calls: string[];
  suiteDir: string;
  workspaceDir: string;
}

const CRAFT_APPS: Array<[id: string, name: string, category: string, version: string, roots: boolean]> = [
  ["photocraft", "PhotoCraft", "image", "0.24.6", true],
  ["vectorcraft", "VectorCraft", "vector", "0.25.3", true],
  ["filmcraft", "FilmCraft", "video", "0.21.1", false],
  ["lightcraft", "LightCraft", "photo", "0.23.0", false],
  ["pdfcraft", "PdfCraft", "document", "0.23.2", true],
  ["effectcraft", "EffectCraft", "motion", "0.26.0", false],
  ["anicraft", "AniCraft", "animation", "0.3.0", true],
  ["designcraft", "DesignCraft", "layout", "0.22.0", true],
  ["figcraft", "FigCraft", "design", "0.20.0", true],
  ["texturecraft", "TextureCraft", "texture", "0.7.3", true],
  ["materialcraft", "MaterialCraft", "material", "0.5.0", true],
  ["soundcraft", "SoundCraft", "audio", "0.21.0", true],
  ["wordcraft", "WordCraft", "word", "0.21.0", true],
  ["deckcraft", "DeckCraft", "slides", "0.20.0", true],
  ["cadcraft", "CADCraft", "cad", "0.21.0", true],
  ["gridcraft", "GridCraft", "spreadsheet", "0.20.0", false],
  ["craft-anything", "Craft Anything", "investigation", "0.7.0", false],
];

export const ARTCRAFT_APP_NAMES: Record<string, string> = Object.fromEntries([
  ...CRAFT_APPS.map(([id, name]) => [id, name]),
  ["artcraft-studio", "ArtCraft Studio"],
]);

export function createArtCraftMock(): ArtCraftE2EMock {
  const workspaceDir = "/home/azero/Documents/ArtCraft/GLM-Desktop";
  const apps: ArtCraftApp[] = CRAFT_APPS.map(
    ([id, name, category, version, rootsRequired]) => ({
      id,
      name,
      kind: "craft",
      category,
      status: "installed",
      version,
      appPath: `/usr/bin/${id}`,
      cliPath: `/usr/bin/${id}-cli`,
      desktopPath: `/usr/share/applications/ai.storyteller.${id}.desktop`,
      interface: "mcp",
      rootsRequired,
      toolCount: id === "pdfcraft" ? 217 : 12,
      lastError: null,
      running: false,
      pid: null,
      installUrl: `https://getartcraft.com/apps/${id}`,
      workspaceDir,
      lastChecked: Date.now(),
    }),
  );
  apps.push({
    id: "artcraft-studio",
    name: "ArtCraft Studio",
    kind: "studio",
    category: "studio",
    status: "missing",
    version: null,
    appPath: null,
    cliPath: null,
    desktopPath: null,
    interface: "none",
    rootsRequired: false,
    toolCount: 0,
    lastError: null,
    running: false,
    pid: null,
    installUrl: "https://getartcraft.com/download",
    workspaceDir,
    lastChecked: Date.now(),
  });
  return { apps, artifacts: [], logs: {}, calls: [], suiteDir: "", workspaceDir };
}

function mock(): ArtCraftE2EMock | null {
  if (typeof window === "undefined") return null;
  return (
    (window as unknown as { __glmE2E?: { artcraft?: ArtCraftE2EMock } })
      .__glmE2E?.artcraft ?? null
  );
}

export async function listArtCraftApps(): Promise<ArtCraftApp[]> {
  if (inTauri()) return invoke<ArtCraftApp[]>("artcraft_list");
  return mock()?.apps ?? [];
}

export async function refreshArtCraftApps(): Promise<ArtCraftApp[]> {
  if (inTauri()) return invoke<ArtCraftApp[]>("artcraft_refresh");
  const state = mock();
  if (!state) return [];
  state.calls.push("refresh");
  return state.apps;
}

export async function setArtCraftSuiteDir(path: string): Promise<ArtCraftApp[]> {
  if (inTauri()) {
    return invoke<ArtCraftApp[]>("artcraft_set_suite_dir", { path });
  }
  const state = mock();
  if (!state) return [];
  state.suiteDir = path;
  state.calls.push(`suite:${path}`);
  return state.apps;
}

export async function setArtCraftWorkspaceDir(path: string): Promise<string> {
  if (inTauri()) {
    return invoke<string>("artcraft_set_workspace_dir", { path });
  }
  const state = mock();
  if (!state) return path;
  state.workspaceDir = path || state.workspaceDir;
  state.calls.push(`workspace:${state.workspaceDir}`);
  return state.workspaceDir;
}

export async function openArtCraftApp(appId: string): Promise<ArtCraftApp> {
  if (inTauri()) {
    return invoke<ArtCraftApp>("artcraft_open", { appId });
  }
  const state = mock();
  const app = state?.apps.find((entry) => entry.id === appId);
  if (!state || !app) throw new Error(`Application ArtCraft inconnue : ${appId}`);
  if (app.status !== "installed") throw new Error(`${app.name} n'est pas installée.`);
  state.calls.push(`open:${appId}`);
  app.running = true;
  app.pid = 4242;
  state.logs[appId] = `[${app.name}] lancement simulé (E2E)\n`;
  return { ...app };
}

export async function stopArtCraftApp(appId: string): Promise<boolean> {
  if (inTauri()) return invoke<boolean>("artcraft_stop", { appId });
  const state = mock();
  const app = state?.apps.find((entry) => entry.id === appId);
  if (!state || !app) return false;
  state.calls.push(`stop:${appId}`);
  app.running = false;
  app.pid = null;
  return true;
}

export async function fetchArtCraftLogs(appId: string): Promise<string> {
  if (inTauri()) return invoke<string>("artcraft_logs", { appId });
  return mock()?.logs[appId] ?? "";
}

export async function fetchArtCraftTools(appId: string): Promise<ArtCraftTool[]> {
  if (inTauri()) return invoke<ArtCraftTool[]>("artcraft_tools", { appId });
  const state = mock();
  if (!state) return [];
  state.calls.push(`tools:${appId}`);
  return [
    {
      name: "doc_inspect",
      description: "Inspecter le document actif (lecture seule).",
      class: "safe",
      inputSchema: { type: "object", properties: {} },
    },
    {
      name: "doc_save",
      description: "Enregistrer le document (écriture, approbation requise).",
      class: "write",
      inputSchema: { type: "object", properties: { path: { type: "string" } } },
    },
  ];
}

export async function testArtCraftAction(appId: string): Promise<ArtCraftTestResult> {
  if (inTauri()) {
    return invoke<ArtCraftTestResult>("artcraft_test_action", { appId });
  }
  const state = mock();
  const app = state?.apps.find((entry) => entry.id === appId);
  if (!state || !app) throw new Error(`Application ArtCraft inconnue : ${appId}`);
  if (app.status !== "installed") throw new Error(`${app.name} n'est pas installée.`);
  state.calls.push(`test:${appId}`);
  const artifact: ArtCraftArtifact = {
    id: `art-${appId}-${Date.now()}`,
    appId,
    action: "test",
    path: `${state.workspaceDir}/${appId}/sample.png`,
    sessionId: null,
    createdAt: Date.now(),
  };
  state.artifacts.unshift(artifact);
  return {
    appId,
    message: `${app.name} : 1 artefact(s) produit(s) via son serveur MCP officiel.`,
    artifacts: [artifact],
  };
}

export async function listArtCraftArtifacts(limit = 100): Promise<ArtCraftArtifact[]> {
  if (inTauri()) return invoke<ArtCraftArtifact[]>("artcraft_artifacts_list", { limit });
  return (mock()?.artifacts ?? []).slice(0, limit);
}

export async function openArtCraftArtifact(artifactId: string): Promise<void> {
  if (inTauri()) {
    await invoke("artcraft_artifact_open", { artifactId });
    return;
  }
  const state = mock();
  if (!state) return;
  const artifact = state.artifacts.find((entry) => entry.id === artifactId);
  if (!artifact) throw new Error("Artefact introuvable.");
  state.calls.push(`artifact:${artifactId}`);
}
