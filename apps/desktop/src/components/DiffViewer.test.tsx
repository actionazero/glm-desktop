import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { DiffViewer } from "./DiffViewer";
import { useAppStore } from "../store/app";
import type { StudioDiff } from "../store/studio";

const TEXT = `diff --git a/src/lib.rs b/src/lib.rs
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,3 +1,4 @@ fn main()
 un
-deux
+trois
+trois-bis
 trois
@@ -10,2 +11,2 @@
 ancien
-avant
+apres
`;

function diff(overrides: Partial<StudioDiff> = {}): StudioDiff {
  return {
    title: "Diff — OpenCode",
    text: TEXT,
    readOnly: true,
    filePath: null,
    source: "fleet",
    staged: false,
    ...overrides,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
});

afterEach(() => {
  cleanup();
});

describe("DiffViewer", () => {
  it("affiche les hunks, statistiques et fichiers", () => {
    render(<DiffViewer diff={diff()} busy={false} onHunk={() => undefined} />);
    expect(screen.getByText("src/lib.rs")).toBeTruthy();
    expect(screen.getByText(/1 fichier\(s\)/)).toBeTruthy();
    expect(screen.getByText("deux")).toBeTruthy();
    expect(screen.getByText("trois-bis")).toBeTruthy();
    expect(screen.getByText("1 / 2")).toBeTruthy();
  });

  it("bascule en vue côte à côte et navigue entre les hunks", () => {
    render(<DiffViewer diff={diff()} busy={false} onHunk={() => undefined} />);
    fireEvent.click(screen.getByRole("button", { name: /Côte à côte/ }));
    expect(screen.getAllByText("Avant").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Après").length).toBeGreaterThan(0);
    fireEvent.click(screen.getByRole("button", { name: "Hunk suivant" }));
    expect(screen.getByText("2 / 2")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Hunk précédent" }));
    expect(screen.getByText("1 / 2")).toBeTruthy();
  });

  it("un diff d'agent est en lecture seule", () => {
    render(<DiffViewer diff={diff()} busy={false} onHunk={() => undefined} />);
    expect(screen.getByText("Lecture seule")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Appliquer/ })).toBeNull();
  });

  it("applique et rejette un hunk du dossier de travail", () => {
    const onHunk = vi.fn();
    render(
      <DiffViewer
        diff={diff({ readOnly: false, source: "working" })}
        busy={false}
        onHunk={onHunk}
      />,
    );
    const apply = screen.getAllByRole("button", { name: /Appliquer/ })[0];
    fireEvent.click(apply);
    expect(onHunk).toHaveBeenCalledTimes(1);
    const [file, hunk, action] = onHunk.mock.calls[0];
    expect(file.path).toBe("src/lib.rs");
    expect(hunk.oldStart).toBe(1);
    expect(action).toBe("apply");

    const reject = screen.getAllByRole("button", { name: /Rejeter/ })[0];
    fireEvent.click(reject);
    expect(onHunk).toHaveBeenCalledTimes(2);
    expect(onHunk.mock.calls[1][2]).toBe("revert");
  });
});
