/* global window, document */
// Bundle UI v1 d'exemple : stockage namespacé (permission storage) et
// invocation de get_settings (permission read).
export function mount(container, host) {
  let count = 0;
  const status = document.createElement("p");
  const button = document.createElement("button");
  button.textContent = "Incrémenter";

  async function render() {
    const saved = Number((await window.glmPlugin.storage.get("count")) ?? 0);
    count = Number.isFinite(saved) ? saved : 0;
    const settings = await window.glmPlugin.invoke("get_settings");
    status.textContent = `Compteur : ${count} · réglages : ${Object.keys(settings ?? {}).length} · ${host.locale}`;
  }

  button.addEventListener("click", async () => {
    count += 1;
    await window.glmPlugin.storage.set("count", String(count));
    await render();
  });

  container.append(button, status);
  void render();
  return {
    update: () => void render(),
    unmount: () => {
      button.remove();
      status.remove();
    },
  };
}
