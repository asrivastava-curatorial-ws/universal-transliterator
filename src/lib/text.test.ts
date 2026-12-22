import { describe, expect, it } from 'vitest';
import { findAll } from '../app/FindBar';
import { charCount, fontStack, isMark, keyLabel, lineCol, matraKeys, translationCode, translationFont, withExtension, wordCount } from './text';
import { TRANSLATION_LANGUAGES } from './translate';

describe('text helpers', () => {
  it('finds line and column from a UTF-16 offset, counting characters', () => {
    expect(lineCol('ab\ncd', 4)).toEqual({ line: 2, col: 2 });
    expect(lineCol('😀x', 2)).toEqual({ line: 1, col: 2 });
    expect(lineCol('', 0)).toEqual({ line: 1, col: 1 });
  });

  it('counts characters as people see them, and words', () => {
    expect(charCount('नमस्ते')).toBeLessThanOrEqual(6);
    expect(charCount('abc')).toBe(3);
    expect(wordCount(' one  two\nthree ')).toBe(3);
  });

  it('shows combining marks on a dotted circle', () => {
    expect(isMark('ा')).toBe(true);
    expect(isMark('क')).toBe(false);
    expect(keyLabel('ि')).toBe('◌ि');
    expect(keyLabel('क')).toBe('क');
    expect(matraKeys('devanagari')).toContain('्');
    expect(matraKeys('latin')).toEqual([]);
  });

  it('uses bundled fonts first and each system font after', () => {
    expect(fontStack('Noto Sans Kannada')).toMatch(/^"Noto Sans Kannada Variable"/);
    expect(fontStack('Noto Sans Kannada')).toContain('Nirmala UI');
    expect(fontStack('JetBrains Mono')).toContain('JetBrains Mono Variable');
    expect(translationFont('ur')).toContain('Nastaliq');
    expect(translationFont('fr')).toContain('JetBrains Mono');
  });

  it('maps typing languages to translation languages', () => {
    expect(translationCode('gom', false)).toBe('kok');
    expect(translationCode('zh', true)).toBe('zh-hant');
    expect(translationCode('zh', false)).toBe('zh');
    for (const code of ['hi', 'ta', 'ja', 'ko', 'ar', 'ru', 'am', 'ka', 'hy']) expect(TRANSLATION_LANGUAGES.some((l) => l.code === translationCode(code, false)), code).toBe(true);
  });

  it('names saved files', () => {
    expect(withExtension('notes.txt', 'docx')).toBe('notes.docx');
    expect(withExtension('notes', 'docx')).toBe('notes.docx');
  });
});

describe('find', () => {
  it('finds every match, with or without case', () => {
    expect(findAll('Aa aA aa', 'aa', false)).toEqual([
      [0, 2],
      [3, 5],
      [6, 8],
    ]);
    expect(findAll('Aa aA aa', 'aa', true)).toEqual([[6, 8]]);
    expect(findAll('abc', '', false)).toEqual([]);
    expect(findAll('नमस्ते नमस्ते', 'नमस्ते', true)).toHaveLength(2);
  });
});
