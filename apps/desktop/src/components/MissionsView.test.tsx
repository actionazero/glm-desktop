import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { MissionDetail, MissionRequest, MissionTemplate } from "@glm/shared";
import { DetailView, MissionsView } from "./MissionsView";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useMissionsStore } from "../store/missions";
import { useStudioStore } from "../store/studio";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (command: string) => (command === "missions_list" ? [] : null)),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "missions",
    pendingComposerDraft: null,
    firstMissionGuideDismissed: false,
  });
  useChatStore.setState({ selectedModel: "gemma4:e2b" });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
  useMissionsStore.setState({
    missions: [],
    selectedId: null,
    detail: null,
    loading: false,
    detailLoading: false,
    error: null,
  });
});

afterEach(cleanup);

describe("MissionsView", () => {
  it("affiche l'onboarding quand aucune mission n'existe", async () => {
    render(<MissionsView />);
    await waitFor(() => expect(screen.getByText("Lance ta première mission interne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Corriger un bug/ }));
    expect(useAppStore.getState().view).toBe("chat");
    expect(useAppStore.getState().pendingComposerDraft).toContain("run_mission");
  });

  it("masque le guide et retombe sur le message vide", async () => {
    render(<MissionsView />);
    await waitFor(() => expect(screen.getByText("Lance ta première mission interne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Masquer/ }));
    expect(screen.queryByText("Lance ta première mission interne")).toBeNull();
    expect(
      screen.getByText(
        "Aucune mission interne pour l'instant. Demande une mission complexe à l'agent ou utilise `run_mission`.",
      ),
    ).toBeTruthy();
  });
});

function lessonDetail(): MissionDetail {
  return {
    id: "mission-1",
    parentSession: "session-1",
    repo: "/repo/lessons",
    providerId: "provider",
    model: "model",
    goal: "Corriger le bug",
    acceptance: "tests verts",
    verifyCommand: "cargo test",
    status: "done",
    createdAt: 1,
    updatedAt: 2,
    finishedAt: 2,
    durationMs: 1000,
    baseCommit: "abc",
    integrationWorktree: "/worktree",
    integrationBranch: "glm/mission",
    integrationCommit: "def",
    integrationDiff: null,
    tasks: [],
    testReport: null,
    verification: null,
    report: null,
    error: null,
    replans: 0,
    cost: {
      totalUsd: 0,
      workerUsd: 0,
      plannerUsd: 0,
      verifierUsd: 0,
      replanUsd: 0,
      otherUsd: 0,
      promptTokens: 0,
      evalTokens: 0,
      subagentRuns: 0,
      orchestrationCalls: 0,
    },
  };
}

describe("DetailView — leçons de mission", () => {
  it("modifie et supprime une leçon avec confirmation", async () => {
    const calls: Array<{ command: string; args: unknown }> = [];
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      calls.push({ command, args });
      if (command === "mission_lessons_list") {
        return [
          {
            id: 7,
            repo: "/repo/lessons",
            signature: "cargo test|echec",
            lesson: "Leçon initiale sur les migrations SQL.",
            sourceMission: "mission-1",
            createdAt: 1,
          },
        ];
      }
      return true;
    });
    render(<DetailView detail={lessonDetail()} />);
    await waitFor(() =>
      expect(screen.getByText("Leçon initiale sur les migrations SQL.")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: "Modifier la leçon" }));
    const editor = screen.getByRole("textbox", { name: "Texte de la leçon" });
    fireEvent.change(editor, { target: { value: "Leçon corrigée à la main." } });
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
    await waitFor(() => expect(screen.getByText("Leçon corrigée à la main.")).toBeTruthy());
    expect(calls).toContainEqual({
      command: "mission_lesson_update",
      args: { id: 7, lesson: "Leçon corrigée à la main." },
    });

    fireEvent.click(screen.getByRole("button", { name: "Supprimer la leçon" }));
    const confirmButtons = screen.getAllByRole("button", { name: "Supprimer la leçon" });
    fireEvent.click(confirmButtons[confirmButtons.length - 1]);
    await waitFor(() => expect(screen.queryByText("Leçon corrigée à la main.")).toBeNull());
    expect(calls).toContainEqual({
      command: "mission_lesson_delete",
      args: { id: 7 },
    });
  });
});

function reviewedDetail(): MissionDetail {
  const base = lessonDetail();
  return {
    ...base,
    id: "mission-4",
    status: "failed",
    integrationCommit: "abc123",
    integrationDiff:
      "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n-ancien\n+nouveau\n",
    planCritique: {
      verdict: "approve",
      summary: "Plan cohérent",
      issues: ["Surveiller les dépendances"],
    },
    review: {
      findings: [
        {
          severity: "blocking",
          file: "src/lib.rs",
          line: 12,
          justification: "Régression potentielle",
        },
      ],
      summary: "Une régression à corriger",
      model: "test-model",
      error: null,
    },
    tasks: [
      {
        id: "t1",
        agentId: "codex",
        prompt: "Tâche un",
        dependsOn: [],
        filesScope: [],
        acceptance: "ok",
        status: "done",
        worktree: null,
        branch: null,
        subagentId: null,
        startedAt: 1,
        finishedAt: 2,
        report: "terminé",
        commit: "aaa",
        error: null,
        resumes: 0,
      },
      {
        id: "t2",
        agentId: "opencode",
        prompt: "Tâche deux",
        dependsOn: ["t1"],
        filesScope: [],
        acceptance: "ok",
        status: "failed",
        worktree: null,
        branch: null,
        subagentId: null,
        startedAt: 1,
        finishedAt: 2,
        report: null,
        commit: null,
        error: "échec de test",
        resumes: 0,
      },
    ],
  };
}

describe("DetailView — Missions 4.0", () => {
  it("affiche critique, revue, DAG cliquable et reprend une tâche ciblée", async () => {
    const calls: Array<{ command: string; args: unknown }> = [];
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      calls.push({ command, args });
      if (command === "mission_lessons_list") return [];
      if (command === "mission_review_diff") return reviewedDetail().review;
      if (command === "mission_resume") return reviewedDetail();
      if (command === "missions_list") return [];
      if (command === "studio_read_file") {
        return {
          path: "src/lib.rs",
          name: "lib.rs",
          kind: "text",
          text: "fn main() {}\n",
          language: "rs",
          mtime: 1,
          size: 12,
          truncated: false,
        };
      }
      return null;
    });
    useStudioStore.setState({ root: "/repo/e2e", pendingFile: null });
    useAppStore.setState({ view: "missions" });
    const { container } = render(<DetailView detail={reviewedDetail()} />);
    expect(screen.getByTestId("mission-plan-critique").textContent).toContain("Plan cohérent");
    expect(screen.getByTestId("mission-diff-review").textContent).toContain(
      "Régression potentielle",
    );
    const legend = container.querySelector(".mission-dag-legend") as HTMLElement;
    expect(legend.getAttribute("aria-label")).toBe("Légende des statuts");
    expect(legend.textContent).toContain("En attente");
    expect(legend.textContent).toContain("En cours");
    expect(legend.textContent).toContain("Terminé");
    expect(legend.textContent).toContain("Échoué");

    // Clic sur le nœud t1 : la carte correspondante reçoit le focus.
    const node = container.querySelector(
      '.mission-dag-node[aria-label^="t1"]',
    ) as HTMLButtonElement;
    fireEvent.click(node);
    expect(container.querySelector("#mission-task-t1")?.className).toContain("is-focused");

    // Relance de la revue puis reprise ciblée t2.
    fireEvent.click(screen.getByTestId("mission-review-rerun"));
    await waitFor(() =>
      expect(calls).toContainEqual({
        command: "mission_review_diff",
        args: { id: "mission-4" },
      }),
    );
    fireEvent.click(screen.getByTestId("mission-task-resume-t2"));
    await waitFor(() =>
      expect(calls).toContainEqual({
        command: "mission_resume",
        args: { id: "mission-4", taskId: "t2" },
      }),
    );

    // Échecs restants et ouverture d'un constat dans le Studio.
    expect(screen.getByTestId("mission-failed-remaining").textContent).toContain("t2");
    fireEvent.click(screen.getByTitle("Ouvrir dans le Studio"));
    await waitFor(() =>
      expect(calls).toContainEqual({
        command: "studio_read_file",
        args: { path: "src/lib.rs" },
      }),
    );
    expect(useAppStore.getState().view).toBe("studio");
    expect(useStudioStore.getState().editor?.line).toBe(12);
  });

  describe("MissionsView — aperçu de plan", () => {
    it("prévisualise le plan et critique sans worktree puis lance la mission", async () => {
      const calls: Array<{ command: string; args: unknown }> = [];
      const preview = {
        goal: "Corriger le bug",
        repo: "/repo/e2e",
        acceptance: "tests verts",
        integrationStrategy: "séquentiel",
        tasks: [
          {
            id: "t1",
            agentId: "codex",
            prompt: "Analyser le bug",
            dependsOn: [],
            filesScope: ["src/lib.rs"],
            acceptance: "diagnostic",
          },
          {
            id: "t2",
            agentId: "opencode",
            prompt: "Corriger le bug",
            dependsOn: ["t1"],
            filesScope: ["src/lib.rs"],
            acceptance: "tests verts",
          },
        ],
        critique: {
          verdict: "approve",
          summary: "Plan solide",
          issues: ["Vérifier les migrations"],
        },
        requiresVerification: true,
      };
      const created = { ...reviewedDetail(), id: "mission-new", status: "running" };
      vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
        calls.push({ command, args });
        if (command === "missions_list") return [];
        if (command === "mission_plan_preview") return preview;
        if (command === "mission_preview_critique") {
          return { verdict: "approve", summary: "Critique relancée", issues: ["Point relu"] };
        }
        if (command === "mission_start_with_plan") return created;
        if (command === "mission_start") return created;
        if (command === "mission_detail") return created;
        return null;
      });
      render(<MissionsView />);
      fireEvent.click(screen.getByTestId("mission-plan-preview-open"));
      const dialog = screen.getByTestId("mission-plan-preview");
      fireEvent.change(within(dialog).getByTestId("plan-preview-goal"), {
        target: { value: "Corriger le bug" },
      });
      fireEvent.change(within(dialog).getByTestId("plan-preview-repo"), {
        target: { value: "/repo/e2e" },
      });
      fireEvent.change(within(dialog).getByTestId("plan-preview-acceptance"), {
        target: { value: "tests verts" },
      });
      fireEvent.click(within(dialog).getByTestId("plan-preview-run"));
      await waitFor(() => expect(screen.getByTestId("plan-preview-result")).toBeTruthy());
      expect(calls).toContainEqual({
        command: "mission_plan_preview",
        args: { goal: "Corriger le bug", repo: "/repo/e2e", acceptance: "tests verts" },
      });
      expect((screen.getByTestId("plan-preview-depends-t2") as HTMLInputElement).value).toBe("t1");
      expect((screen.getByTestId("plan-preview-prompt-t1") as HTMLTextAreaElement).value).toBe(
        "Analyser le bug",
      );
      expect(screen.getByTestId("plan-preview-critique").textContent).toContain("Plan solide");
      fireEvent.click(screen.getByTestId("plan-preview-rerun-critique"));
      await waitFor(() =>
        expect(calls).toContainEqual({
          command: "mission_preview_critique",
          args: {
            goal: "Corriger le bug",
            repo: "/repo/e2e",
            acceptance: "tests verts",
            plan: { tasks: preview.tasks, integrationStrategy: "séquentiel" },
          },
        }),
      );
      await waitFor(() =>
        expect(screen.getByTestId("plan-preview-critique").textContent).toContain(
          "Critique relancée",
        ),
      );
      expect(screen.getByTestId("plan-preview-verify-warning")).toBeTruthy();
      expect(screen.getByTestId("plan-preview-launch").hasAttribute("disabled")).toBe(true);
      // Édition du plan : prompt/agent/acceptation/dépendances, ajout puis suppression.
      fireEvent.change(screen.getByTestId("plan-preview-agent-t1"), {
        target: { value: "opencode" },
      });
      fireEvent.change(screen.getByTestId("plan-preview-prompt-t1"), {
        target: { value: "Analyser modifié" },
      });
      fireEvent.change(screen.getByTestId("plan-preview-acceptance-t1"), {
        target: { value: "diagnostic modifié" },
      });
      fireEvent.change(screen.getByTestId("plan-preview-depends-t2"), {
        target: { value: "" },
      });
      fireEvent.change(screen.getByTestId("plan-preview-acceptance-t2"), {
        target: { value: "tests verts modifiés" },
      });
      fireEvent.click(screen.getByTestId("plan-preview-add-task"));
      expect(screen.getByTestId("plan-preview-task-t3")).toBeTruthy();
      expect(screen.getByTestId("plan-preview-launch").hasAttribute("disabled")).toBe(true);
      fireEvent.change(screen.getByTestId("plan-preview-prompt-t3"), {
        target: { value: "Vérifier le correctif" },
      });
      fireEvent.click(screen.getByTestId("plan-preview-remove-t1"));
      expect(screen.queryByTestId("plan-preview-task-t1")).toBeNull();
      fireEvent.change(within(dialog).getByTestId("plan-preview-verify"), {
        target: { value: "cargo test" },
      });
      expect(screen.getByTestId("plan-preview-launch").hasAttribute("disabled")).toBe(false);
      fireEvent.click(screen.getByTestId("plan-preview-launch"));
      await waitFor(() =>
        expect(calls).toContainEqual({
          command: "mission_start_with_plan",
          args: {
            goal: "Corriger le bug",
            repo: "/repo/e2e",
            acceptance: "tests verts",
            verifyCommand: "cargo test",
            budgetUsd: null,
            plan: {
              tasks: [
                {
                  id: "t2",
                  agentId: "opencode",
                  prompt: "Corriger le bug",
                  dependsOn: [],
                  filesScope: ["src/lib.rs"],
                  acceptance: "tests verts modifiés",
                },
                {
                  id: "t3",
                  agentId: "opencode",
                  prompt: "Vérifier le correctif",
                  dependsOn: [],
                  filesScope: [],
                  acceptance: "",
                },
              ],
              integrationStrategy: "séquentiel",
            },
            critique: { verdict: "approve", summary: "Critique relancée", issues: ["Point relu"] },
          },
        }),
      );
      await waitFor(() => expect(screen.queryByTestId("mission-plan-preview")).toBeNull());
    });

    it("ouvre l'aperçu de plan depuis l'action rapide de la palette", async () => {
      vi.mocked(invoke).mockImplementation(async (command: string) => {
        if (command === "missions_list") return [];
        return null;
      });
      render(<MissionsView />);
      expect(screen.queryByTestId("mission-plan-preview")).toBeNull();
      act(() => {
        window.dispatchEvent(new Event("glm:open-mission-plan-preview"));
      });
      expect(screen.getByTestId("mission-plan-preview")).toBeTruthy();
    });

    it("valide localement, duplique, réinitialise et gère les modèles de plan", async () => {
      const calls: Array<{ command: string; args: unknown }> = [];
      const preview = {
        goal: "Corriger le bug",
        repo: "/repo/e2e",
        acceptance: "tests verts",
        integrationStrategy: "séquentiel",
        tasks: [
          {
            id: "t1",
            agentId: "codex",
            prompt: "Analyser",
            dependsOn: [],
            filesScope: ["src/lib.rs"],
            acceptance: "diagnostic",
          },
        ],
        critique: { verdict: "approve", summary: "Plan solide", issues: [] },
        requiresVerification: true,
      };
      let templates: Array<Record<string, unknown>> = [];
      vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
        calls.push({ command, args });
        if (command === "missions_list") return [];
        if (command === "mission_requests_list") return [];
        if (command === "mission_template_list") return templates;
        if (command === "mission_plan_preview") return preview;
        if (command === "mission_template_save") {
          const input = args as Record<string, unknown>;
          const saved = {
            id: "tpl-1",
            name: input.name,
            goal: input.goal,
            acceptance: input.acceptance ?? "",
            requiresVerification: input.requiresVerification,
            plan: input.plan,
            critique: input.critique,
            createdAt: 1,
            updatedAt: 1,
            usageCount: 0,
            lastUsedAt: null,
          };
          templates = [saved];
          return saved;
        }
        if (command === "mission_template_update") {
          const input = args as Record<string, unknown>;
          const updated = {
            ...(templates.find((item) => item.id === input.id) ?? templates[0]),
            name: input.name,
            goal: input.goal,
            plan: input.plan,
            updatedAt: 2,
          };
          templates = templates.map((item) =>
            item.id === (updated as { id?: unknown }).id ? updated : item,
          );
          return updated;
        }
        if (command === "mission_template_duplicate") {
          const input = args as Record<string, unknown>;
          const source = templates.find((item) => item.id === input.id);
          const copy = {
            ...source,
            id: "tpl-2",
            name: `${String(source?.name ?? "Modèle")} (copie)`,
            usageCount: 0,
            lastUsedAt: null,
          };
          templates = [copy, ...templates];
          return copy;
        }
        if (command === "mission_template_mark_used") {
          const input = args as Record<string, unknown>;
          const source = templates.find((item) => item.id === input.id);
          const used = { ...source, usageCount: 1, lastUsedAt: 1_700_000_000_000 };
          templates = templates.map((item) => (item.id === input.id ? used : item));
          return used;
        }
        if (command === "mission_template_delete") {
          const input = args as Record<string, unknown>;
          templates = templates.filter((item) => item.id !== input.id);
          return true;
        }
        return null;
      });
      render(<MissionsView />);
      fireEvent.click(screen.getByTestId("mission-plan-preview-open"));
      const dialog = screen.getByTestId("mission-plan-preview");
      fireEvent.change(within(dialog).getByTestId("plan-preview-goal"), {
        target: { value: "Corriger le bug" },
      });
      fireEvent.change(within(dialog).getByTestId("plan-preview-repo"), {
        target: { value: "/repo/e2e" },
      });
      fireEvent.click(within(dialog).getByTestId("plan-preview-run"));
      await waitFor(() => expect(screen.getByTestId("plan-preview-result")).toBeTruthy());

      // Édition du périmètre fichiers et duplication.
      fireEvent.change(screen.getByTestId("plan-preview-files-t1"), {
        target: { value: "src/a.rs, README.md" },
      });
      expect((screen.getByTestId("plan-preview-files-t1") as HTMLInputElement).value).toBe(
        "src/a.rs, README.md",
      );
      expect(screen.getByTestId("plan-preview-diff").textContent).toContain("périmètre fichiers");
      fireEvent.click(screen.getByTestId("plan-preview-duplicate-t1"));
      expect(screen.getByTestId("plan-preview-task-t2")).toBeTruthy();
      expect(screen.getByTestId("plan-diff-added-t2")).toBeTruthy();
      // Cycle local : t1 -> t2 -> t1.
      fireEvent.change(screen.getByTestId("plan-preview-depends-t1"), {
        target: { value: "t2" },
      });
      fireEvent.change(screen.getByTestId("plan-preview-depends-t2"), {
        target: { value: "t1" },
      });
      expect(screen.getByTestId("plan-preview-invalid").textContent).toContain("Cycle");
      expect(screen.getByTestId("plan-preview-launch").hasAttribute("disabled")).toBe(true);
      // Réinitialisation au plan d'origine.
      fireEvent.click(screen.getByTestId("plan-preview-reset"));
      expect(screen.queryByTestId("plan-preview-task-t2")).toBeNull();
      expect((screen.getByTestId("plan-preview-files-t1") as HTMLInputElement).value).toBe(
        "src/lib.rs",
      );
      expect(screen.getByTestId("plan-preview-diff").textContent).toContain("Aucune modification");

      fireEvent.change(screen.getByTestId("plan-preview-template-name"), {
        target: { value: "Modèle A" },
      });
      fireEvent.click(screen.getByTestId("plan-preview-template-save"));
      await waitFor(() =>
        expect(calls.some((call) => call.command === "mission_template_save")).toBe(true),
      );
      const saveCall = calls.find((call) => call.command === "mission_template_save");
      expect(saveCall?.args).toMatchObject({
        name: "Modèle A",
        goal: "Corriger le bug",
        requiresVerification: true,
      });
      const templateRow = await screen.findByTestId("mission-template-tpl-1");
      expect(templateRow.textContent).toContain("Modèle A");
      // Mise à jour (renommage) du modèle actif.
      fireEvent.change(screen.getByTestId("plan-preview-template-name"), {
        target: { value: "Modèle B" },
      });
      fireEvent.click(screen.getByTestId("plan-preview-template-update"));
      await waitFor(() =>
        expect(calls).toContainEqual(
          expect.objectContaining({
            command: "mission_template_update",
            args: expect.objectContaining({ id: "tpl-1", name: "Modèle B" }),
          }),
        ),
      );
      await waitFor(() =>
        expect(screen.getByTestId("mission-template-tpl-1").textContent).toContain("Modèle B"),
      );
      // Duplication puis chargement (compteur d'utilisation).
      fireEvent.click(screen.getByTestId("template-duplicate-tpl-1"));
      expect(await screen.findByTestId("mission-template-tpl-2")).toBeTruthy();
      fireEvent.click(screen.getByTestId("template-load-tpl-1"));
      expect(screen.getByTestId("plan-preview-template-notice").textContent).toContain("chargé");
      await waitFor(() =>
        expect(screen.getByTestId("template-usage-tpl-1").textContent).toContain("1 utilisation"),
      );
      expect(calls.some((call) => call.command === "mission_template_mark_used")).toBe(true);
      fireEvent.click(screen.getByTestId("template-delete-tpl-2"));
      await waitFor(() => expect(screen.queryByTestId("mission-template-tpl-2")).toBeNull());
      fireEvent.click(screen.getByTestId("template-delete-tpl-1"));
      await waitFor(() => expect(screen.queryByTestId("mission-template-tpl-1")).toBeNull());
    });

    it("affiche les demandes API headless et permet d'annuler une demande en file", async () => {
      let requests: MissionRequest[] = [
        {
          id: "req-1",
          repo: "/repo/api",
          goal: "Mission API",
          acceptance: "",
          verifyCommand: null,
          budgetUsd: null,
          status: "queued",
          missionId: null,
          error: null,
          createdAt: 1_700_000_000_000,
          processedAt: null,
        },
        {
          id: "req-2",
          repo: "/repo/api",
          goal: "Mission terminée",
          acceptance: "",
          verifyCommand: null,
          budgetUsd: null,
          status: "accepted",
          missionId: "mission-9",
          error: null,
          createdAt: 1_700_000_000_000,
          processedAt: 1_700_000_001_000,
        },
      ];
      const calls: Array<{ command: string; args: unknown }> = [];
      vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
        calls.push({ command, args });
        if (command === "missions_list") return [];
        if (command === "mission_requests_list") return requests;
        if (command === "mission_request_cancel") {
          requests = requests.map((request) =>
            request.id === "req-1" ? { ...request, status: "canceled", processedAt: 2 } : request,
          );
          return requests[0];
        }
        if (command === "mission_request_retry") {
          requests = requests.map((request) =>
            request.id === "req-1"
              ? { ...request, status: "queued", error: null, processedAt: null }
              : request,
          );
          return requests[0];
        }
        if (command === "mission_detail") {
          return { ...lessonDetail(), id: "mission-9", goal: "Mission API" };
        }
        return null;
      });
      render(<MissionsView />);
      const row = await screen.findByTestId("mission-api-request-req-1");
      expect(row.textContent).toContain("Mission API");
      expect(row.textContent).toContain("En file");
      expect(screen.getByTestId("mission-api-request-req-2").textContent).toContain("Acceptée");
      fireEvent.click(screen.getByTestId("mission-api-cancel-req-1"));
      await waitFor(() =>
        expect(calls).toContainEqual({
          command: "mission_request_cancel",
          args: { id: "req-1" },
        }),
      );
      await waitFor(() =>
        expect(screen.getByTestId("mission-api-request-req-1").textContent).toContain("Annulée"),
      );
      expect(screen.queryByTestId("mission-api-cancel-req-1")).toBeNull();
      expect(screen.getByText("Demande annulée.")).toBeTruthy();
      // Relance d'une demande annulée.
      fireEvent.click(screen.getByTestId("mission-api-retry-req-1"));
      await waitFor(() =>
        expect(calls).toContainEqual({
          command: "mission_request_retry",
          args: { id: "req-1" },
        }),
      );
      await waitFor(() =>
        expect(screen.getByTestId("mission-api-request-req-1").textContent).toContain("En file"),
      );
      expect(screen.getByText("Demande remise en file.")).toBeTruthy();
      // Filtre par statut.
      fireEvent.change(screen.getByTestId("mission-api-status-filter"), {
        target: { value: "failed" },
      });
      await waitFor(() =>
        expect(calls).toContainEqual({
          command: "mission_requests_list",
          args: { status: "failed", limit: 20 },
        }),
      );
      // Lien vers la mission liée.
      fireEvent.click(screen.getByTestId("mission-api-open-req-2"));
      await waitFor(() =>
        expect(calls).toContainEqual({
          command: "mission_detail",
          args: { id: "mission-9" },
        }),
      );
    });

    it("gère étiquettes, filtre, bibliothèque JSON et lancement direct d'un modèle", async () => {
      const calls: Array<{ command: string; args: unknown }> = [];
      const preview = {
        goal: "Corriger le bug",
        repo: "/repo/e2e",
        acceptance: "tests verts",
        integrationStrategy: "séquentiel",
        tasks: [
          {
            id: "t1",
            agentId: "codex",
            prompt: "Analyser",
            dependsOn: [],
            filesScope: ["src/lib.rs"],
            acceptance: "diagnostic",
          },
        ],
        critique: { verdict: "approve", summary: "Plan solide", issues: [] },
        requiresVerification: true,
      };
      const baseTemplate = {
        id: "tpl-1",
        name: "Alpha",
        goal: "But A",
        acceptance: "",
        requiresVerification: false,
        plan: { tasks: preview.tasks, integrationStrategy: "séquentiel" },
        critique: preview.critique,
        tags: ["rust"],
        createdAt: 1,
        updatedAt: 1,
        usageCount: 0,
        lastUsedAt: null,
      };
      let templates: MissionTemplate[] = [baseTemplate];
      vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
        calls.push({ command, args });
        if (command === "missions_list") return [];
        if (command === "mission_requests_list") return [];
        if (command === "mission_template_list") return templates;
        if (command === "mission_plan_preview") return preview;
        if (command === "mission_template_save") {
          const input = args as Record<string, unknown>;
          const saved: MissionTemplate = {
            ...baseTemplate,
            id: `tpl-${templates.length + 1}`,
            name: String(input.name ?? ""),
            goal: String(input.goal ?? ""),
            acceptance: String(input.acceptance ?? ""),
            requiresVerification: Boolean(input.requiresVerification),
            plan: input.plan as MissionTemplate["plan"],
            critique: (input.critique as MissionTemplate["critique"]) ?? null,
            tags: (input.tags as string[] | undefined) ?? [],
          };
          templates = [saved, ...templates];
          return saved;
        }
        if (command === "mission_template_mark_used") {
          const input = args as Record<string, unknown>;
          const used: MissionTemplate = {
            ...baseTemplate,
            id: String(input.id),
            usageCount: 1,
            lastUsedAt: 1_700_000_000_000,
          };
          templates = templates.map((item) => (item.id === input.id ? used : item));
          return used;
        }
        if (command === "mission_start_with_plan") {
          return { ...lessonDetail(), id: "mission-direct", goal: preview.goal };
        }
        return null;
      });
      render(<MissionsView />);
      fireEvent.click(screen.getByTestId("mission-plan-preview-open"));
      const dialog = screen.getByTestId("mission-plan-preview");
      fireEvent.change(within(dialog).getByTestId("plan-preview-goal"), {
        target: { value: "Corriger le bug" },
      });
      fireEvent.change(within(dialog).getByTestId("plan-preview-repo"), {
        target: { value: "/repo/e2e" },
      });
      fireEvent.change(within(dialog).getByTestId("plan-preview-acceptance"), {
        target: { value: "tests verts" },
      });
      fireEvent.change(within(dialog).getByTestId("plan-preview-verify"), {
        target: { value: "cargo test" },
      });
      fireEvent.click(within(dialog).getByTestId("plan-preview-run"));
      await waitFor(() => expect(screen.getByTestId("plan-preview-result")).toBeTruthy());
      expect(screen.getByTestId("mission-template-tpl-1").textContent).toContain("rust");
      // Filtre par étiquette puis recherche texte.
      fireEvent.change(screen.getByTestId("template-tag-filter"), {
        target: { value: "rust" },
      });
      expect(screen.getByTestId("mission-template-tpl-1")).toBeTruthy();
      fireEvent.change(screen.getByTestId("template-search"), {
        target: { value: "introuvable" },
      });
      expect(screen.queryByTestId("mission-template-tpl-1")).toBeNull();
      fireEvent.change(screen.getByTestId("template-search"), { target: { value: "" } });
      fireEvent.change(screen.getByTestId("template-tag-filter"), { target: { value: "all" } });
      // Enregistrement avec étiquettes.
      fireEvent.change(screen.getByTestId("plan-preview-template-name"), {
        target: { value: "Beta" },
      });
      fireEvent.change(screen.getByTestId("plan-preview-template-tags"), {
        target: { value: "bug, hotfix, bug" },
      });
      fireEvent.click(screen.getByTestId("plan-preview-template-save"));
      await waitFor(() =>
        expect(calls).toContainEqual(
          expect.objectContaining({
            command: "mission_template_save",
            args: expect.objectContaining({ name: "Beta", tags: ["bug", "hotfix"] }),
          }),
        ),
      );
      const beta = await screen.findByTestId("mission-template-tpl-2");
      expect(beta.textContent).toContain("hotfix");
      // Lancement direct du modèle (dépôt et vérification renseignés).
      fireEvent.click(screen.getByTestId("template-launch-tpl-2"));
      await waitFor(() =>
        expect(calls).toContainEqual(
          expect.objectContaining({
            command: "mission_start_with_plan",
            args: expect.objectContaining({
              goal: "Corriger le bug",
              repo: "/repo/e2e",
              verifyCommand: "cargo test",
              plan: expect.objectContaining({
                tasks: [expect.objectContaining({ id: "t1" })],
              }),
            }),
          }),
        ),
      );

      // Import d'une bibliothèque JSON (rouvre l'aperçu si fermé).
      if (!screen.queryByTestId("mission-plan-preview")) {
        fireEvent.click(screen.getByTestId("mission-plan-preview-open"));
      }
      const libraryFile = {
        text: async () =>
          JSON.stringify({
            format: "glm-mission-templates",
            version: 1,
            templates: [
              {
                name: "Importé",
                goal: "But import",
                acceptance: "",
                requiresVerification: false,
                plan: { tasks: preview.tasks, integrationStrategy: "séquentiel" },
                critique: null,
                tags: ["io"],
              },
            ],
          }),
      };
      fireEvent.change(screen.getByTestId("template-library-import"), {
        target: { files: [libraryFile] },
      });
      await waitFor(() =>
        expect(calls).toContainEqual(
          expect.objectContaining({
            command: "mission_template_save",
            args: expect.objectContaining({ name: "Importé", tags: ["io"] }),
          }),
        ),
      );
      await waitFor(() => expect(screen.getByText(/1 modèle\(s\) importé\(s\)/)).toBeTruthy());
    });
  });
});
