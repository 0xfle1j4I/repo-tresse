// Copie dans le presse-papiers depuis un clic. Sous Windows, WebView2 refuse l'écriture tant que la
// page n'a pas le focus clavier, ce qui arrive au premier clic dans une fenêtre qu'on vient de
// rappeler (constaté dans Windows 11, recette 0.2.0 : "Copier le chemin" sans effet au premier
// clic, effectif au second). La page reprend alors le focus et la copie est retentée une fois.
import { isTauri } from '#lib/api/transport.ts';

/** Vrai si le texte est dans le presse-papiers. */
export async function copyText(text: string, refocus: () => Promise<void> = focusPage): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // Page sans focus (ou presse-papiers absent) : un seul nouvel essai, après le focus.
  }
  try {
    await refocus();
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

/** Rend le focus clavier à la page (WebView de Tauri ; fenêtre seule dans l'aperçu). */
async function focusPage(): Promise<void> {
  if (!isTauri()) {
    window.focus();
    return;
  }
  const { getCurrentWebview } = await import('@tauri-apps/api/webview');
  await getCurrentWebview().setFocus();
}
