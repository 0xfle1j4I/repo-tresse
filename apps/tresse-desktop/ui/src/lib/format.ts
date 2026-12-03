// Mise en forme française des nombres de l'interface (tailles, vitesses, durées, dates).

const UNITS = ['o', 'Ko', 'Mo', 'Go', 'To'] as const;

/** Nombre avec virgule décimale, sans séparateur de milliers (valeurs < 1000 ici). */
function decimal(value: number, digits: number): string {
  return value.toFixed(digits).replace('.', ',');
}

/** "812 o", "2,1 Mo", "3,9 Go" (base 1024, une décimale sous 100). */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '?';
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  if (unit === 0) return `${Math.round(value)} ${UNITS[0]}`;
  return `${decimal(value, value < 100 ? 1 : 0)} ${UNITS[unit]}`;
}

/** "48,2 Mo/s". */
export function formatSpeed(bytesPerSecond: number | undefined): string {
  if (bytesPerSecond === undefined) return '-';
  return `${formatBytes(bytesPerSecond)}/s`;
}

/** "0:42", "12:05", "1 h 05", "plus d'un jour". */
export function formatDuration(seconds: number | undefined): string {
  if (seconds === undefined || !Number.isFinite(seconds) || seconds < 0) return '-';
  const total = Math.round(seconds);
  if (total >= 86_400) return "plus d'un jour";
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  if (hours > 0) return `${hours} h ${String(minutes).padStart(2, '0')}`;
  return `${minutes}:${String(secs).padStart(2, '0')}`;
}

/** Pourcentage entier, "62 %". Absent si la taille est inconnue. */
export function formatPercent(downloaded: number, total: number | undefined): string {
  if (total === undefined || total <= 0) return '';
  return `${Math.min(100, Math.floor((downloaded / total) * 100))} %`;
}

/** Fraction reçue (0 à 1), 0 si la taille est inconnue. */
export function fraction(downloaded: number, total: number | undefined): number {
  if (total === undefined || total <= 0) return 0;
  return Math.min(1, Math.max(0, downloaded / total));
}

/** Date courte, comme la liste d'IDM : "14:05" (aujourd'hui), "Hier", "28 nov." (cette année),
 *  "28/11/2025" (avant). La date complète va dans l'infobulle ([`formatFullDate`]). */
export function formatDate(rfc3339: string | undefined, now: Date = new Date()): string {
  if (!rfc3339) return '';
  const date = new Date(rfc3339);
  if (Number.isNaN(date.getTime())) return '';
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(now) - day(date)) / 86_400_000);
  if (days === 0) return date.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
  if (days === 1) return 'Hier';
  if (date.getFullYear() === now.getFullYear()) return date.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' });
  return date.toLocaleDateString('fr-FR', { day: '2-digit', month: '2-digit', year: 'numeric' });
}

/** "mardi 2 décembre 2026 à 14:05" (infobulle de la date courte). */
export function formatFullDate(rfc3339: string | undefined): string {
  if (!rfc3339) return '';
  const date = new Date(rfc3339);
  if (Number.isNaN(date.getTime())) return '';
  return date.toLocaleString('fr-FR', { dateStyle: 'full', timeStyle: 'short' });
}

/** "dans 20 s", "dans 2 min", "maintenant". */
export function formatCountdown(rfc3339: string | undefined, now: number = Date.now()): string {
  if (!rfc3339) return '';
  const target = new Date(rfc3339).getTime();
  if (Number.isNaN(target)) return '';
  const seconds = Math.ceil((target - now) / 1000);
  if (seconds <= 0) return 'maintenant';
  if (seconds < 60) return `dans ${seconds} s`;
  return `dans ${Math.ceil(seconds / 60)} min`;
}

/** "1 vidéo", "3 vidéos" (le français garde le singulier pour 0 et 1). */
export function countLabel(count: number, singular: string, plural: string): string {
  return `${count} ${count > 1 ? plural : singular}`;
}

/** Caractères de direction (usurpation d'extension, MITRE T1036.002) et de contrôle. */
const UNSAFE_CHARS = /[\u0000-\u001f\u007f-\u009f\u200e\u200f\u202a-\u202e\u2066-\u2069]/g;

/**
 * Texte venu d'une page web (titre, texte d'un lien), prêt à afficher : espaces resserrés, sans
 * caractère de direction ni de contrôle, `max` caractères au plus.
 */
export function plainText(text: string | undefined, max = 300): string {
  if (!text) return '';
  const clean = text.replace(/\s+/g, ' ').replace(UNSAFE_CHARS, '').trim();
  const chars = Array.from(clean);
  return chars.length > max ? `${chars.slice(0, max - 3).join('')}...` : clean;
}
