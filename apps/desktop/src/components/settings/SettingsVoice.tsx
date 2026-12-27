import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { errorMessage } from "../../lib/tauri";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsVoice() {
  const { setView, voice, setNotice, t, update, get } = useSettingsContext();
  const [sampleBusy, setSampleBusy] = useState(false);

  async function playSample() {
    setSampleBusy(true);
    try {
      await invoke("voice_speak_text", {
        text: t("settings.voice.ttsSample"),
        voiceId: null,
      });
      setNotice(t("settings.voice.ttsPlayed"));
    } catch (error) {
      setNotice(errorMessage(error));
    } finally {
      setSampleBusy(false);
    }
  }

  async function stopSample() {
    try {
      await invoke("voice_speak_stop");
      setNotice(t("settings.voice.ttsStopped"));
    } catch (error) {
      setNotice(errorMessage(error));
    } finally {
      setSampleBusy(false);
    }
  }

  return (
    <>
      <h3>{t("settings.section.voice")}</h3>
      <div className="voice-status">
        <span className={voice?.sttReady ? "is-on" : ""}>
          STT : {voice?.sttReady ? voice.stt?.split("/").pop() : t("settings.voice.notReady")}
        </span>
        <span className={voice?.ttsReady ? "is-on" : ""}>
          TTS : {voice?.ttsReady ? voice.tts?.split("/").pop() : t("settings.voice.notReady")}
        </span>
      </div>
      <label className="field">
        <span>{t("settings.voice.engine")}</span>
        <select
          value={get("voice.sttProvider", "auto")}
          onChange={(event) => update("voice.sttProvider", event.target.value)}
        >
          <option value="auto">{t("settings.voice.engineAuto")}</option>
          <option value="superwhisper">{t("settings.voice.engineSuperwhisper")}</option>
          <option value="whisper">{t("settings.voice.engineWhisper")}</option>
          <option value="custom">{t("settings.voice.engineCustom")}</option>
        </select>
        <span className="field-hint">{t("settings.voice.superwhisperHint")}</span>
      </label>
      {get("voice.sttProvider", "auto") !== "superwhisper" && (
        <label className="field">
          <span>{t("settings.voice.whisperModel")}</span>
          <input
            value={get("voice.whisperModel", "")}
            placeholder="/chemin/ggml-base.bin"
            onChange={(event) => update("voice.whisperModel", event.target.value)}
          />
        </label>
      )}
      {get("voice.sttProvider", "auto") === "auto" ||
      get("voice.sttProvider", "auto") === "custom" ? (
        <label className="field">
          <span>{t("settings.voice.sttCommand")}</span>
          <input
            value={get("voice.sttCommand", "")}
            placeholder="mon-outil {input}"
            onChange={(event) => update("voice.sttCommand", event.target.value)}
          />
        </label>
      ) : null}
      <label className="field">
        <span>{t("settings.voice.piperVoice")}</span>
        <input
          value={get("voice.piperVoice", "")}
          placeholder="/chemin/voix.onnx"
          onChange={(event) => update("voice.piperVoice", event.target.value)}
        />
      </label>

      <div className="field field-range">
        <div className="field-range-head">
          <span>{t("settings.voice.vadSensitivity")}</span>
          <strong>{Math.round(Number(get("voice.vadSensitivity", "0.5")) * 100)} %</strong>
        </div>
        <input
          type="range"
          min={0}
          max={1}
          step={0.05}
          value={get("voice.vadSensitivity", "0.5")}
          onChange={(event) => update("voice.vadSensitivity", event.target.value)}
        />
        <span className="field-hint">{t("settings.voice.vadHint")}</span>
      </div>

      <div className="field field-range">
        <div className="field-range-head">
          <span>{t("settings.voice.silence")}</span>
          <strong>{get("voice.silenceMs", "700")} ms</strong>
        </div>
        <input
          type="range"
          min={300}
          max={2000}
          step={50}
          value={get("voice.silenceMs", "700")}
          onChange={(event) => update("voice.silenceMs", event.target.value)}
        />
        <span className="field-hint">{t("settings.voice.silenceHint")}</span>
      </div>

      <div className="field field-range">
        <div className="field-range-head">
          <span>{t("settings.voice.speed")}</span>
          <strong>{Number(get("voice.lengthScale", "1")).toFixed(2)}×</strong>
        </div>
        <input
          type="range"
          min={0.5}
          max={2}
          step={0.05}
          value={get("voice.lengthScale", "1")}
          onChange={(event) => update("voice.lengthScale", event.target.value)}
        />
        <span className="field-hint">{t("settings.voice.speedHint")}</span>
      </div>

      <div className="field field-range">
        <div className="field-range-head">
          <span>{t("settings.voice.volume")}</span>
          <strong>{Number(get("voice.volume", "1")).toFixed(2)}</strong>
        </div>
        <input
          type="range"
          min={0.1}
          max={2}
          step={0.05}
          value={get("voice.volume", "1")}
          onChange={(event) => update("voice.volume", event.target.value)}
        />
        <span className="field-hint">{t("settings.voice.volumeHint")}</span>
      </div>

      <Toggle
        checked={get("voice.bargeIn", "true") !== "false"}
        onChange={(value) => update("voice.bargeIn", value ? "true" : "false")}
        label={t("settings.voice.bargeIn")}
      />
      <Toggle
        checked={get("voice.autoRead", "false") === "true"}
        onChange={(value) => update("voice.autoRead", value ? "true" : "false")}
        label={t("settings.voice.autoRead")}
      />
      <Toggle
        checked={get("voice.conversationAutostart", "false") === "true"}
        onChange={(value) => update("voice.conversationAutostart", value ? "true" : "false")}
        label={t("settings.voice.conversationAutostart")}
      />
      <p className="settings-footnote">{t("settings.voice.conversationHint")}</p>
      <button type="button" className="cta-button" onClick={() => setView("conversation")}>
        {t("settings.voice.openConversation")}
      </button>
      <button
        type="button"
        className="cta-button"
        disabled={!voice?.sttReady}
        onClick={async () => {
          try {
            setNotice(t("settings.voice.listening"));
            const text = await invoke<string>("dictate", { seconds: 5 });
            setNotice(
              text.trim() ? t("settings.voice.result", { text }) : t("settings.voice.noSpeech"),
            );
          } catch (error) {
            setNotice(errorMessage(error));
          }
        }}
      >
        {t("settings.voice.test")}
      </button>
      <button
        type="button"
        className="cta-button"
        style={{ marginLeft: "var(--space-2)" }}
        disabled={!voice?.ttsReady || sampleBusy}
        onClick={() => void playSample()}
        data-testid="voice-sample-play"
      >
        {t("settings.voice.ttsTest")}
      </button>
      <button
        type="button"
        className="cta-button"
        style={{ marginLeft: "var(--space-2)" }}
        disabled={!voice?.ttsReady}
        onClick={() => void stopSample()}
        data-testid="voice-sample-stop"
      >
        {t("settings.voice.ttsStop")}
      </button>
      <p className="settings-footnote">{t("settings.voice.hint")}</p>
    </>
  );
}
