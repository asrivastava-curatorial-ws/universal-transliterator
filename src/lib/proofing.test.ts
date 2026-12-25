import { describe, expect, it } from 'vitest';
import { carryIssues, changedRange, fromGrammar, fromMisspellings, ignoreKey, issueAt, issueSummary, mergeIssues, nextIssue, outside, type ProofIssue } from './proofing';

const spell = (text: string, word: string, from = 0): ProofIssue => {
  const start = text.indexOf(word, from);
  return fromMisspellings([{ start, end: start + word.length, word }])[0] as ProofIssue;
};

describe('changedRange', () => {
  it('finds a typed character', () => {
    expect(changedRange('helo world', 'hello world')).toEqual({ start: 3, oldEnd: 3, newEnd: 4 });
  });
  it('finds a deletion', () => {
    expect(changedRange('abcdef', 'abef')).toEqual({ start: 2, oldEnd: 4, newEnd: 2 });
  });
  it('handles repeated characters', () => {
    expect(changedRange('aaa', 'aaaa')).toEqual({ start: 3, oldEnd: 3, newEnd: 4 });
  });
});

describe('carryIssues', () => {
  const before = 'The musem hass bees';
  const issues = [spell(before, 'musem'), spell(before, 'hass')];

  it('shifts issues after an edit and keeps those before it', () => {
    const after = 'Oh, the musem hass bees';
    const moved = carryIssues(issues, before, after);
    expect(moved.map((i) => after.slice(i.start, i.end))).toEqual(['musem', 'hass']);
  });

  it('drops an issue whose word was edited', () => {
    const after = 'The museum hass bees';
    const moved = carryIssues(issues, before, after);
    expect(moved.map((i) => i.text)).toEqual(['hass']);
    expect(after.slice(moved[0]!.start, moved[0]!.end)).toBe('hass');
  });

  it('drops an issue when letters are typed right after it', () => {
    const after = 'The musems hass bees';
    expect(carryIssues(issues, before, after).map((i) => i.text)).toEqual(['hass']);
  });

  it('keeps an issue when a space or punctuation is typed after it', () => {
    const text = 'musem';
    const list = [spell(text, 'musem')];
    expect(carryIssues(list, text, 'musem ').length).toBe(1);
    expect(carryIssues(list, text, 'musem,').length).toBe(1);
  });

  it('drops an issue when letters are typed right before it', () => {
    const text = 'a musem';
    const list = [spell(text, 'musem')];
    expect(carryIssues(list, text, 'a xmusem')).toEqual([]);
    expect(carryIssues(list, text, 'a, musem').length).toBe(1);
  });

  it('treats Indic marks and joiners as part of the word', () => {
    const text = 'संग्रहलय है';
    const list = [spell(text, 'संग्रहलय')];
    // A vowel sign typed after the word changes it.
    expect(carryIssues(list, text, 'संग्रहलयी है')).toEqual([]);
    // Typing at the end of the text leaves it.
    expect(carryIssues(list, text, 'संग्रहलय है।').length).toBe(1);
  });
});

describe('merging and walking', () => {
  const text = 'This are a exibit';
  const hunspell = [spell(text, 'exibit')];
  const lt = fromGrammar(
    [
      { start: 0, end: 8, message: 'agreement', shortMessage: '', replacements: ['These are'], rule: 'THIS_NNS', ruleDescription: '', issueType: 'grammar', category: 'Grammar', spelling: false },
      { start: 11, end: 17, message: 'Possible spelling mistake', shortMessage: '', replacements: ['exhibit'], rule: 'MORFOLOGIK_RULE_EN_GB', ruleDescription: '', issueType: 'misspelling', category: 'Typos', spelling: true },
      { start: 4, end: 5, message: 'space', shortMessage: '', replacements: [], rule: 'WHITESPACE', ruleDescription: '', issueType: 'whitespace', category: '', spelling: false },
    ],
    text,
  );

  it('classifies LanguageTool issues', () => {
    expect(lt.map((i) => i.kind)).toEqual(['grammar', 'spell', 'style']);
    expect(lt[1]?.text).toBe('exibit');
  });

  it('prefers LanguageTool where both flag a word', () => {
    const merged = mergeIssues(hunspell, lt);
    expect(merged.map((i) => [i.text, i.source])).toEqual([
      ['This are', 'languagetool'],
      [' ', 'languagetool'],
      ['exibit', 'languagetool'],
    ]);
  });

  it('leaves the word being typed alone', () => {
    const merged = mergeIssues(hunspell, []);
    expect(outside(merged, { start: 11, end: 17 })).toEqual([]);
    expect(outside(merged, { start: 0, end: 4 }).length).toBe(1);
    expect(outside(merged, null).length).toBe(1);
  });

  it('merges many issues in order', () => {
    const words = Array.from({ length: 2000 }, (_, n) => `w${n}`);
    const long = words.join(' ');
    const many = words.map((w, n) => spell(long, w, n ? long.indexOf(` ${w} `) : 0));
    const ltMany = fromGrammar([{ start: many[5]!.start, end: many[5]!.end, message: '', shortMessage: '', replacements: [], rule: 'HUNSPELL_RULE', ruleDescription: '', issueType: 'misspelling', category: '', spelling: true }], long);
    const merged = mergeIssues(many, ltMany);
    expect(merged.length).toBe(2000);
    expect(merged[5]?.source).toBe('languagetool');
  });

  it('finds the issue at the caret and the next one', () => {
    const merged = mergeIssues(hunspell, []);
    expect(issueAt(merged, 13)?.text).toBe('exibit');
    expect(issueAt(merged, 17)?.text).toBe('exibit');
    expect(issueAt(merged, 3)).toBeNull();
    expect(nextIssue(merged, 0, 0)?.text).toBe('exibit');
    expect(nextIssue(merged, 15, 15)?.text).toBe('exibit');
    expect(nextIssue(merged, 0, 0, true)?.text).toBe('exibit');
    expect(nextIssue([], 0, 0)).toBeNull();
    const both = mergeIssues(fromMisspellings([{ start: 0, end: 4, word: 'Thiss' }, { start: 11, end: 17, word: 'exibit' }]), []);
    // From the very start, the first issue is next; once selected, the one after it.
    expect(nextIssue(both, 0, 0)?.start).toBe(0);
    expect(nextIssue(both, 0, 4)?.start).toBe(11);
    expect(nextIssue(both, 11, 17)?.start).toBe(0);
    // Backwards from just after a word goes to that word.
    expect(nextIssue(both, 17, 17, true)?.start).toBe(11);
    expect(nextIssue(both, 11, 17, true)?.start).toBe(0);
  });

  it('summarises and keys issues', () => {
    expect(issueSummary(mergeIssues(hunspell, lt))).toBe('1 spelling · 1 grammar · 1 style');
    expect(issueSummary([])).toBe('');
    expect(ignoreKey(hunspell[0]!)).toBe('word:exibit');
    expect(ignoreKey(lt[0]!)).toBe('rule:THIS_NNS:This are');
  });

  it('drops LanguageTool ranges outside the text', () => {
    expect(fromGrammar([{ start: 5, end: 50, message: '', shortMessage: '', replacements: [], rule: 'X', ruleDescription: '', issueType: 'grammar', category: '', spelling: false }], 'short')).toEqual([]);
  });
});
