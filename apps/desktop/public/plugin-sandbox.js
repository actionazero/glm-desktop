/*
 * Hôte du sandbox iframe des UI de plugins GLM Desktop.
 * Le document tourne avec sandbox="allow-scripts" (origine opaque) : aucun
 * accès au DOM parent, au stockage ni aux API Tauri réelles. Toute commande
 * passe par postMessage et est validée par l'hôte (allowlist de permissions).
 */
/* global window, document, Blob, URL, ResizeObserver */
(function () {
  "use strict";

  const root = document.getElementById("glm-plugin-root");
  const pending = new Map();
  let nextRpcId = 0;
  let current = null;
  let resizeObserver = null;
  let lastHeight = 0;

  function post(message) {
    window.parent.postMessage(message, "*");
  }

  function errorText(error) {
    if (typeof error === "string") return error;
    if (error && typeof error.message === "string") return error.message;
    return String(error);
  }

  function rpc(method, params) {
    return new Promise(function (resolve, reject) {
      const id = ++nextRpcId;
      pending.set(id, { resolve: resolve, reject: reject });
      post({ type: "glm-rpc", id: id, method: method, params: params });
    });
  }

  function translate(state, key, vars) {
    const messages = state.messages || {};
    const dictionary = messages[state.locale] || messages.fr || {};
    let value = Object.prototype.hasOwnProperty.call(dictionary, key)
      ? dictionary[key]
      : messages.fr && Object.prototype.hasOwnProperty.call(messages.fr, key)
        ? messages.fr[key]
        : key;
    if (vars && typeof value === "string") {
      for (const name of Object.keys(vars)) {
        value = value.replaceAll("{" + name + "}", String(vars[name]));
      }
    }
    return value;
  }

  function makeHost(state) {
    let settings;
    if (state.settings) {
      const values = state.settings.values || {};
      settings = {
        providers: state.settings.providers || [],
        imageProviderId: state.settings.imageProviderId || "",
        t: function (key, vars) {
          return translate(state, key, vars);
        },
        update: function (key, value) {
          return rpc("hostCall", { method: "settings.update", args: [key, value] });
        },
        get: function (key, fallback) {
          if (Object.prototype.hasOwnProperty.call(values, key)) {
            return values[key];
          }
          return fallback === undefined ? "" : fallback;
        },
        setView: function (view) {
          return rpc("hostCall", { method: "settings.setView", args: [view] });
        },
      };
    }
    return {
      locale: state.locale,
      messages: state.messages || { fr: {}, en: {} },
      selectedProviderId: state.selectedProviderId == null ? null : state.selectedProviderId,
      selectedModel: state.selectedModel == null ? null : state.selectedModel,
      slot: state.slot,
      setView: function (view) {
        return rpc("hostCall", { method: "setView", args: [view] });
      },
      attachFile: function (path) {
        return rpc("hostCall", { method: "attachFile", args: [path] });
      },
      settings: settings,
    };
  }

  const tauriShim = {
    invoke: function (command, args) {
      if (typeof command !== "string" || !command) {
        return Promise.reject(new Error("Commande Tauri invalide."));
      }
      return rpc("invoke", {
        command: command,
        args: args && typeof args === "object" ? args : {},
      });
    },
    convertFileSrc: function (filePath, protocol) {
      const scheme = protocol || "asset";
      return scheme + "://localhost/" + encodeURIComponent(String(filePath));
    },
    transformCallback: function () {
      throw new Error("Callbacks Tauri non disponibles dans le sandbox plugin.");
    },
    unregisterCallback: function () {},
    metadata: {
      currentWindow: { label: "plugin" },
      currentWebview: { label: "plugin" },
    },
  };

  function installTauriShim() {
    try {
      Object.defineProperty(window, "__TAURI_INTERNALS__", {
        value: tauriShim,
        configurable: true,
        writable: true,
      });
    } catch {
      window.__TAURI_INTERNALS__ = tauriShim;
    }
    window.isTauri = true;
    try {
      globalThis.isTauri = true;
    } catch {
      /* ignore */
    }
  }

  function ensureStyle(id, css) {
    let style = document.getElementById(id);
    if (!style) {
      style = document.createElement("style");
      style.id = id;
      document.head.appendChild(style);
    }
    if (css !== undefined) style.textContent = css;
    return style;
  }

  function applyStyles(appCss, pluginCss, slot) {
    ensureStyle("glm-app-css", appCss || "");
    ensureStyle("glm-plugin-css", pluginCss || "");
    ensureStyle(
      "glm-layout-css",
      slot === "settings"
        ? "html,body{margin:0!important;padding:0!important;height:auto!important;min-height:0!important;overflow:visible!important;background:var(--bg-0,#07090c)!important;}#glm-plugin-root{display:block;min-height:0;}"
        : "html,body{margin:0!important;padding:0!important;height:100%!important;overflow:hidden!important;background:var(--bg-0,#07090c)!important;}#glm-plugin-root{display:flex;flex-direction:column;height:100%;min-height:0;overflow:hidden;}",
    );
  }

  function reportResize(slot) {
    if (slot !== "settings") return;
    const height = Math.ceil(
      Math.max(
        root ? root.scrollHeight : 0,
        root ? root.getBoundingClientRect().height : 0,
        document.body ? document.body.scrollHeight : 0,
      ),
    );
    const bounded = Math.max(0, Math.min(20000, height));
    if (bounded !== lastHeight) {
      lastHeight = bounded;
      post({ type: "glm-sandbox-resize", height: bounded });
    }
  }

  function startResizeObserver(slot) {
    if (slot !== "settings" || typeof ResizeObserver !== "function") return;
    if (resizeObserver) resizeObserver.disconnect();
    resizeObserver = new ResizeObserver(function () {
      reportResize(slot);
    });
    if (root) resizeObserver.observe(root);
    if (document.body) resizeObserver.observe(document.body);
    reportResize(slot);
  }

  async function handleInit(message) {
    if (current) return;
    const slot = message.host && message.host.slot === "settings" ? "settings" : "view";
    document.documentElement.dataset.slot = slot;
    if (message.appearance && message.appearance.theme) {
      document.documentElement.dataset.theme = message.appearance.theme;
    }
    if (message.appearance && message.appearance.bodyClassName) {
      document.body.className = message.appearance.bodyClassName;
    }
    if (message.appearance && message.appearance.bodyZoom) {
      document.body.style.zoom = message.appearance.bodyZoom;
    }
    applyStyles(message.appCss, message.bundleCss, slot);
    installTauriShim();
    window.glmPlugin = Object.freeze({
      version: "1",
      invoke: function (command, args) {
        if (typeof command !== "string" || !command) {
          return Promise.reject(new Error("Commande Tauri invalide."));
        }
        return rpc("invoke", {
          command: command,
          args: args && typeof args === "object" ? args : {},
        });
      },
      storage: Object.freeze({
        get: function (key) {
          return rpc("hostCall", { method: "storage.get", args: [key] });
        },
        set: function (key, value) {
          return rpc("hostCall", { method: "storage.set", args: [key, value] });
        },
        remove: function (key) {
          return rpc("hostCall", { method: "storage.delete", args: [key] });
        },
        clear: function () {
          return rpc("hostCall", { method: "storage.clear", args: [] });
        },
      }),
    });
    current = { handle: null, hostState: message.host, slot: slot };
    try {
      const blob = new Blob([String(message.bundleJs || "")], {
        type: "text/javascript",
      });
      const url = URL.createObjectURL(blob);
      let mod;
      try {
        mod = await import(/* webpackIgnore: true */ url);
      } finally {
        URL.revokeObjectURL(url);
      }
      if (!mod || typeof mod.mount !== "function") {
        throw new Error("Bundle UI du plugin invalide : fonction mount() manquante.");
      }
      const handle = mod.mount(root, makeHost(current.hostState));
      current.handle = handle && typeof handle === "object" ? handle : null;
      post({ type: "glm-sandbox-mounted" });
      startResizeObserver(slot);
    } catch (error) {
      post({ type: "glm-sandbox-error", message: errorText(error) });
    }
  }

  function handleHostUpdate(message) {
    if (!current) return;
    current.hostState = message.host;
    if (current.handle && typeof current.handle.update === "function") {
      try {
        current.handle.update(makeHost(current.hostState));
        reportResize(current.slot);
      } catch (error) {
        post({ type: "glm-sandbox-error", message: errorText(error) });
      }
    }
  }

  window.addEventListener("message", function (event) {
    if (event.source !== window.parent) return;
    const data = event.data;
    if (!data || typeof data !== "object" || typeof data.type !== "string") return;
    if (data.type === "glm-sandbox-init") {
      void handleInit(data);
    } else if (data.type === "glm-host-update") {
      handleHostUpdate(data);
    } else if (data.type === "glm-rpc-result") {
      const waiter = pending.get(data.id);
      if (!waiter) return;
      pending.delete(data.id);
      if (data.ok) waiter.resolve(data.result);
      else waiter.reject(new Error(String(data.error || "Erreur du plugin.")));
    } else if (data.type === "glm-unmount") {
      if (current && current.handle && typeof current.handle.unmount === "function") {
        try {
          current.handle.unmount();
        } catch {
          /* ignore */
        }
      }
      if (resizeObserver) resizeObserver.disconnect();
      current = null;
      pending.clear();
    }
  });

  post({ type: "glm-sandbox-ready" });
})();
