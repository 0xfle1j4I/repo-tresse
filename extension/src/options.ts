// Page d'options : types capturés, sites exclus, taille minimale (EXT-23).

import { DEFAULT_SETTINGS, parseList, type Settings } from "./rules.ts";

function element<T extends HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`élément #${id} absent`);
  return found as T;
}

const checkbox = (id: string): HTMLInputElement => element<HTMLInputElement>(id);
const area = (id: string): HTMLTextAreaElement => element<HTMLTextAreaElement>(id);

function show(settings: Settings): void {
  checkbox("capture").checked = settings.capture;
  checkbox("videoButton").checked = settings.videoButton;
  area("extensions").value = parseList(settings.extensions).join(" ");
  area("excludedSites").value = parseList(settings.excludedSites).join(" ");
  area("buttonHiddenSites").value = parseList(settings.buttonHiddenSites).join(" ");
  element<HTMLInputElement>("minSizeKb").value = String(settings.minSizeKb);
}

show((await chrome.storage.sync.get(DEFAULT_SETTINGS)) as Settings);

element<HTMLButtonElement>("save").addEventListener("click", async () => {
  const minSize = Number.parseInt(element<HTMLInputElement>("minSizeKb").value, 10);
  const settings: Settings = {
    capture: checkbox("capture").checked,
    videoButton: checkbox("videoButton").checked,
    extensions: parseList(area("extensions").value).join(" "),
    excludedSites: parseList(area("excludedSites").value).join(" "),
    buttonHiddenSites: parseList(area("buttonHiddenSites").value).join(" "),
    minSizeKb: Number.isFinite(minSize) && minSize > 0 ? minSize : 0,
  };
  await chrome.storage.sync.set(settings);
  const saved = element<HTMLSpanElement>("saved");
  saved.textContent = "Enregistré.";
  setTimeout(() => (saved.textContent = ""), 2000);
});

element<HTMLButtonElement>("reset").addEventListener("click", () => show({ ...DEFAULT_SETTINGS }));
