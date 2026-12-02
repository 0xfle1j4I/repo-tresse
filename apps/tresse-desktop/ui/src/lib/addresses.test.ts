import { describe, expect, it } from 'vitest';
import { MAX_ADDRESSES, parseAddresses } from './addresses';

describe('parseAddresses', () => {
  it('prend une adresse par ligne ou par mot, sans blancs ni doublons', () => {
    const text = '  https://a.org/x.zip\r\n\nhttps://b.org/y.iso https://a.org/x.zip\thttps://c.org/z.pdf  ';
    expect(parseAddresses(text)).toEqual({
      addresses: ['https://a.org/x.zip', 'https://b.org/y.iso', 'https://c.org/z.pdf'],
      dropped: 0,
    });
  });
  it('rend une liste vide pour un texte vide ou blanc', () => {
    expect(parseAddresses('')).toEqual({ addresses: [], dropped: 0 });
    expect(parseAddresses(' \n\t ')).toEqual({ addresses: [], dropped: 0 });
  });
  it('borne le nombre d\'adresses et compte celles laissées de côté', () => {
    const text = Array.from({ length: MAX_ADDRESSES + 5 }, (_, i) => `https://a.org/${i}`).join('\n');
    const parsed = parseAddresses(text);
    expect(parsed.addresses).toHaveLength(MAX_ADDRESSES);
    expect(parsed.addresses[0]).toBe('https://a.org/0');
    expect(parsed.dropped).toBe(5);
  });
});
