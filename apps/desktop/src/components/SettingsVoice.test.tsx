import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

beforeEach(() => {
  useAppStore.setState({ locale: "fr", settingsSection: "voice" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "voice_status":
        return {
          stt: "/usr/bin/superwhisper",
          tts: null,
          recorder: "/usr/bin/pw-record",
          sttReady: true,
          ttsReady: false,
        };
      case "get_settings":
        return {};
      case "set_setting":
        return undefined;
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — Voix Superwhisper", () => {
  it("affiche Superwhisper prêt et permet de le choisir", async () => {
    render(<SettingsView />);
    expect(await screen.findByText("STT : superwhisper")).toBeTruthy();
    const select = screen.getByDisplayValue("Automatique (Superwhisper si disponible)");
    fireEvent.change(select, { target: { value: "superwhisper" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "voice.sttProvider",
        value: "superwhisper",
      }),
    );
    expect(screen.getByText("Superwhisper (Omarchy)", { selector: "option" })).toBeTruthy();
  });

  it("expose les réglages VAD, silence, vitesse et barge-in", async () => {
    render(<SettingsView />);
    expect(await screen.findByText("Sensibilité du VAD")).toBeTruthy();
    expect(screen.getByText("Silence de fin de parole")).toBeTruthy();
    expect(screen.getByText("Vitesse Piper")).toBeTruthy();
    expect(screen.getByText("Volume Piper")).toBeTruthy();

    const sliders = screen.getAllByRole("slider");
    expect(sliders).toHaveLength(4);
    fireEvent.change(sliders[1], { target: { value: "1200" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "voice.silenceMs",
        value: "1200",
      }),
    );

    const switches = screen.getAllByRole("switch");
    // barge-in, lecture auto, démarrage automatique du mode conversation.
    expect(switches).toHaveLength(3);
    fireEvent.click(switches[0]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "voice.bargeIn",
        value: "false",
      }),
    );

    fireEvent.click(screen.getByRole("button", { name: "Ouvrir la Conversation" }));
    expect(useAppStore.getState().view).toBe("conversation");
  });

  it("joue un échantillon vocal annulable", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "voice_status") {
        return {
          stt: "/usr/bin/superwhisper",
          tts: "/usr/bin/piper",
          recorder: "/usr/bin/pw-record",
          sttReady: true,
          ttsReady: true,
        };
      }
      if (command === "voice_conversation_status") {
        return {
          state: "idle",
          level: 0,
          queue: 0,
          listening: false,
          speaking: false,
          lastTranscript: null,
          bargeIn: null,
          ttsReady: true,
        };
      }
      if (command === "get_settings") return {};
      return [];
    });
    render(<SettingsView />);
    const play = await screen.findByTestId("voice-sample-play");
    fireEvent.click(play);
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("voice_speak_text", {
        text: "Bonjour, je suis GLM. La synthèse vocale est prête.",
        voiceId: null,
      }),
    );
    const stopButton = screen.getByTestId("voice-sample-stop");
    fireEvent.click(stopButton);
    await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalledWith("voice_speak_stop"));
  });

  it("liste les voix Piper installées et utilise la voix choisie pour l'échantillon", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_piper_voices") return ["/voix/fr.onnx", "/voix/en.onnx"];
      if (command === "voice_status") {
        return {
          stt: "/usr/bin/superwhisper",
          tts: "/usr/bin/piper",
          recorder: "/usr/bin/pw-record",
          sttReady: true,
          ttsReady: true,
        };
      }
      if (command === "get_settings") return {};
      if (command === "set_setting") return undefined;
      if (command === "voice_conversation_status") {
        return {
          state: "idle",
          level: 0,
          queue: 0,
          listening: false,
          speaking: false,
          lastTranscript: null,
          bargeIn: null,
          ttsReady: true,
        };
      }
      return [];
    });
    render(<SettingsView />);
    const select = await screen.findByTestId("piper-voice-select");
    await waitFor(() => expect(screen.getByText("fr.onnx", { selector: "option" })).toBeTruthy());
    expect(screen.getByText("en.onnx", { selector: "option" })).toBeTruthy();
    fireEvent.change(select, { target: { value: "/voix/fr.onnx" } });
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_setting", {
        key: "voice.piperVoice",
        value: "/voix/fr.onnx",
      }),
    );
    fireEvent.click(screen.getByTestId("voice-sample-play"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("voice_speak_text", {
        text: "Bonjour, je suis GLM. La synthèse vocale est prête.",
        voiceId: "/voix/fr.onnx",
      }),
    );
  });
});
