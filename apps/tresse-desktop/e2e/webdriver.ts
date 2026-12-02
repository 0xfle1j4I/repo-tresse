// Client WebDriver (W3C) minimal pour les tests de bout en bout : WebKitWebDriver pilote
// l'application Tauri elle-même (variable TAURI_WEBVIEW_AUTOMATION=true). Aucune dépendance.

/** Élément trouvé par WebDriver. */
export type Element = { "element-6066-11e4-a52e-4f735466cecf": string };

/** Échec d'une commande WebDriver. */
export class WebDriverError extends Error {}

const ELEMENT_KEY = "element-6066-11e4-a52e-4f735466cecf";

/** Une session : l'application lancée par le pilote. */
export class Session {
  private constructor(
    private readonly base: string,
    readonly id: string,
  ) {}

  /** Lance l'application `binary` (avec `args`) par le pilote qui écoute sur `base`. */
  static async start(base: string, binary: string, args: string[] = []): Promise<Session> {
    const value = await request(base, "POST", "/session", {
      capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary, args } } },
    });
    const id = (value as { sessionId?: string }).sessionId;
    if (!id) throw new WebDriverError(`session refusée : ${JSON.stringify(value)}`);
    return new Session(base, id);
  }

  private call(method: string, path: string, body?: unknown): Promise<unknown> {
    return request(this.base, method, `/session/${this.id}${path}`, body);
  }

  /** Ferme l'application. */
  async close(): Promise<void> {
    await this.call("DELETE", "");
  }

  async windows(): Promise<string[]> {
    return (await this.call("GET", "/window/handles")) as string[];
  }

  async switchTo(handle: string): Promise<void> {
    await this.call("POST", "/window", { handle });
  }

  /** Ferme la fenêtre courante. */
  async closeWindow(): Promise<void> {
    await this.call("DELETE", "/window");
  }

  /** Exécute un script dans la page courante et renvoie son résultat. */
  async run<T>(script: string, ...args: unknown[]): Promise<T> {
    return (await this.call("POST", "/execute/sync", { script, args })) as T;
  }

  /** Script asynchrone : il appelle son dernier argument avec le résultat. */
  async runAsync<T>(script: string, ...args: unknown[]): Promise<T> {
    return (await this.call("POST", "/execute/async", { script, args })) as T;
  }

  async find(css: string): Promise<Element> {
    return (await this.call("POST", "/element", { using: "css selector", value: css })) as Element;
  }

  async findAll(css: string): Promise<Element[]> {
    return (await this.call("POST", "/elements", { using: "css selector", value: css })) as Element[];
  }

  /** Bouton (ou lien) dont le texte contient `text`. */
  async button(text: string): Promise<Element> {
    const xpath = `//*[self::button or self::a][contains(normalize-space(.), ${xpathText(text)})]`;
    return (await this.call("POST", "/element", { using: "xpath", value: xpath })) as Element;
  }

  /** Comme `button`, en attendant qu'il apparaisse (page qui charge encore ses données). */
  async buttonSoon(text: string): Promise<Element> {
    return await this.until(`bouton ${text}`, () => this.button(text));
  }

  async click(element: Element): Promise<void> {
    await this.call("POST", `/element/${element[ELEMENT_KEY]}/click`, {});
  }

  async type(element: Element, text: string): Promise<void> {
    await this.call("POST", `/element/${element[ELEMENT_KEY]}/value`, { text });
  }

  /** Capture PNG de la fenêtre courante. */
  async screenshot(): Promise<Uint8Array> {
    const base64 = (await this.call("GET", "/screenshot")) as string;
    return Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
  }

  async text(element: Element): Promise<string> {
    return (await this.call("GET", `/element/${element[ELEMENT_KEY]}/text`)) as string;
  }

  /** Touches enfoncées ensemble puis relâchées (Ctrl + F...), par l'API des actions. */
  async keys(...sequence: string[]): Promise<void> {
    const actions = [
      ...sequence.map((value) => ({ type: "keyDown", value })),
      ...sequence.toReversed().map((value) => ({ type: "keyUp", value })),
    ];
    await this.call("POST", "/actions", { actions: [{ type: "key", id: "clavier", actions }] });
    await this.call("DELETE", "/actions");
  }

  /** Attend qu'une condition devienne vraie (sinon échec après `timeout` ms). */
  async until<T>(what: string, probe: () => Promise<T | undefined | null | false>, timeout = 15_000): Promise<T> {
    const end = Date.now() + timeout;
    let last: unknown;
    while (Date.now() < end) {
      try {
        const value = await probe();
        if (value) return value;
      } catch (error) {
        last = error;
      }
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
    throw new WebDriverError(`délai dépassé : ${what}${last ? ` (${last})` : ""}`);
  }
}

/** Touche Contrôle et Échap (codes WebDriver). */
export const CONTROL = "\uE009";
export const ESCAPE = "\uE00C";

function xpathText(text: string): string {
  return text.includes("'") ? `concat('${text.split("'").join(`', "'", '`)}')` : `'${text}'`;
}

async function request(base: string, method: string, path: string, body?: unknown): Promise<unknown> {
  const response = await fetch(`${base}${path}`, {
    method,
    headers: { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const payload = (await response.json().catch(() => ({}))) as { value?: unknown };
  if (!response.ok) {
    throw new WebDriverError(`${method} ${path} : ${response.status} ${JSON.stringify(payload.value)}`);
  }
  return payload.value;
}
