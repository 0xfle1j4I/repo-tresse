// Départ programmé de la file (NEW-28) : une heure "HH:MM" choisie, la prochaine à venir.

/** Prochaine occurrence de "HH:MM" (heure locale) strictement après `now` : aujourd'hui ou demain. */
export function nextOccurrence(time: string, now: Date): Date | null {
  const match = /^(\d{2}):(\d{2})$/.exec(time);
  if (!match) return null;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (hours > 23 || minutes > 59) return null;
  const at = new Date(now.getFullYear(), now.getMonth(), now.getDate(), hours, minutes);
  if (at.getTime() <= now.getTime()) at.setDate(at.getDate() + 1);
  return at;
}

/** "22:00" aujourd'hui, "demain 02:00" sinon ; vide pour une date illisible. */
export function scheduleLabel(rfc3339: string | undefined, now: Date): string {
  if (!rfc3339) return '';
  const at = new Date(rfc3339);
  if (Number.isNaN(at.getTime())) return '';
  const time = at.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(at) - day(now)) / 86_400_000);
  if (days === 0) return time;
  if (days === 1) return `demain ${time}`;
  return `${at.toLocaleDateString('fr-FR', { weekday: 'long' })} ${time}`;
}

/** "HH:MM" d'une date (valeur d'un champ heure). */
export function timeValue(date: Date): string {
  return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
}
