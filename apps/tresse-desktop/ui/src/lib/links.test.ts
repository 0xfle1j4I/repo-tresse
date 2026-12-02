import { describe, expect, it } from 'vitest';
import { filterWords, isDownloadable, linkName, matchesFilter, toRow } from './links';
import type { ClassifyResult } from './types';

const iso: ClassifyResult = { kind: 'file', category: 'archives', fileName: 'debian-13.iso' };
const image: ClassifyResult = { kind: 'file', category: 'images', fileName: 'logo.png' };
const page: ClassifyResult = { kind: 'file', category: 'other', fileName: 'index.php' };
const video: ClassifyResult = { kind: 'media', category: 'videos', fileName: 'watch' };

describe('isDownloadable', () => {
  it('coche les fichiers, pas les images, les pages ni les pages vidéo', () => {
    expect(isDownloadable(iso)).toBe(true);
    expect(isDownloadable(image)).toBe(false);
    expect(isDownloadable(page)).toBe(false);
    expect(isDownloadable(video)).toBe(false);
  });
});

describe('linkName', () => {
  it('préfère le nom du fichier reconnu, sinon le texte du lien', () => {
    expect(linkName({ url: 'https://m.org/debian-13.iso', text: 'Télécharger' }, iso)).toBe('debian-13.iso');
    expect(linkName({ url: 'https://www.youtube.com/watch?v=x', text: 'Épisode 1' }, video)).toBe('Épisode 1');
    expect(linkName({ url: 'https://m.org/index.php', text: '  Accueil\n du site ' }, page)).toBe('Accueil du site');
  });
  it('retire les caractères de direction du texte venu de la page', () => {
    expect(linkName({ url: 'https://m.org/', text: 'facture\u202Efdp.exe' }, { kind: 'file', category: 'other' })).toBe(
      'facturefdp.exe',
    );
  });
  it('se rabat sur le nom brut puis sur le site', () => {
    expect(linkName({ url: 'https://m.org/index.php' }, page)).toBe('index.php');
    expect(linkName({ url: 'https://m.org/dossier/' }, { kind: 'file', category: 'other' })).toBe('m.org');
  });
});

describe('matchesFilter', () => {
  const rows = [
    toRow({ url: 'https://m.org/a/debian-13.iso' }, 0, iso),
    toRow({ url: 'https://m.org/notes.pdf' }, 1, { kind: 'file', category: 'documents', fileName: 'notes.pdf' }),
    toRow({ url: 'https://m.org/Setup-Outil.exe' }, 2, { kind: 'file', category: 'programs', fileName: 'Setup-Outil.exe' }),
  ];
  const names = (filter: string) => rows.filter((r) => matchesFilter(r, filterWords(filter))).map((r) => r.index);

  it('garde tout sans filtre', () => {
    expect(names('')).toEqual([0, 1, 2]);
    expect(names('   ')).toEqual([0, 1, 2]);
  });
  it('accepte plusieurs extensions ou mots, sans tenir compte de la casse', () => {
    expect(names('.iso .pdf')).toEqual([0, 1]);
    expect(names('SETUP')).toEqual([2]);
    expect(names('introuvable')).toEqual([]);
  });
});
