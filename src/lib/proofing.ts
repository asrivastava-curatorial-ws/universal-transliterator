/**
 * Spelling and grammar issues: kept in step with the text as it is edited
 * (issues in the changed part are dropped until the next check), merged from
 * Hunspell and LanguageTool, and walked through with F8.
 */
import type { GrammarIssue, Misspelling } from '../api';

export type ProofKind = 'spell' | 'grammar' | 'style';

export interface ProofIssue {
  /** UTF-16 offsets into the text. */
  start: number;
  end: number;
  kind: ProofKind;
  /** The text the issue covers when it was found. */
  text: string;
  source: 'hunspell' | 'languagetool';
  message: string;
  /** Suggestions; null until asked for (Hunspell's are looked up on demand). */
  replacements: string[] | null;
  rule: string;
  ruleDescription: string;
}

/** Letters, marks, digits and joiners: what continues a word. */
const WORD_CHAR = /[\p{L}\p{M}\p{N}_'’\u200c\u200d]/u;

/** Where `before` and `after` differ: the end of their common start, and where their common end begins in each. */
export function changedRange(before: string, after: string): { start: number; oldEnd: number; newEnd: number } {
  const shorter = Math.min(before.length, after.length);
  let start = 0;
  while (start < shorter && before.charCodeAt(start) === after.charCodeAt(start)) start++;
  let tail = 0;
  while (tail < shorter - start && before.charCodeAt(before.length - 1 - tail) === after.charCodeAt(after.length - 1 - tail)) tail++;
  return { start, oldEnd: before.length - tail, newEnd: after.length - tail };
}

/**
 * Moves issues found in `before` to where they are in `after`.  Issues inside
 * the edited part, or in a word the edit made longer, are dropped.
 */
export function carryIssues(issues: readonly ProofIssue[], before: string, after: string): ProofIssue[] {
  if (before === after) return issues.slice();
  const { start, oldEnd, newEnd } = changedRange(before, after);
  const shift = newEnd - oldEnd;
  const out: ProofIssue[] = [];
  for (const issue of issues) {
    let moved: ProofIssue | null = null;
    if (issue.end < start || (issue.end === start && !WORD_CHAR.test(after.charAt(start)))) {
      moved = issue;
    } else if (issue.start > oldEnd || (issue.start === oldEnd && !(newEnd > 0 && WORD_CHAR.test(after.charAt(newEnd - 1))))) {
      moved = { ...issue, start: issue.start + shift, end: issue.end + shift };
    }
    if (moved && after.slice(moved.start, moved.end) === moved.text) out.push(moved);
  }
  return out;
}

export function fromMisspellings(found: readonly Misspelling[]): ProofIssue[] {
  return found.map((m) => ({
    start: m.start,
    end: m.end,
    kind: 'spell',
    text: m.word,
    source: 'hunspell',
    message: '',
    replacements: null,
    rule: '',
    ruleDescription: '',
  }));
}

const STYLE_TYPES = new Set(['style', 'typographical', 'whitespace', 'register', 'locale-violation', 'inconsistency']);

export function fromGrammar(found: readonly GrammarIssue[], text: string): ProofIssue[] {
  return found
    .filter((g) => g.end > g.start && g.end <= text.length)
    .map((g) => ({
      start: g.start,
      end: g.end,
      kind: g.spelling ? 'spell' : STYLE_TYPES.has(g.issueType) ? 'style' : 'grammar',
      text: text.slice(g.start, g.end),
      source: 'languagetool',
      message: g.message || g.shortMessage,
      replacements: g.replacements,
      rule: g.rule,
      ruleDescription: g.ruleDescription,
    }));
}

const byPosition = (a: ProofIssue, b: ProofIssue): number => a.start - b.start || a.end - b.end;

/**
 * One list from both checkers, in text order.  Where LanguageTool's speller
 * and Hunspell flag the same word, LanguageTool's (with its message) is kept.
 */
export function mergeIssues(spelling: readonly ProofIssue[], grammar: readonly ProofIssue[]): ProofIssue[] {
  const ltSpelling = grammar.filter((g) => g.kind === 'spell').sort(byPosition);
  const kept: ProofIssue[] = [];
  let next = 0;
  for (const issue of [...spelling].sort(byPosition)) {
    while (next < ltSpelling.length && (ltSpelling[next] as ProofIssue).end <= issue.start) next++;
    let covered = false;
    for (let k = next; k < ltSpelling.length && (ltSpelling[k] as ProofIssue).start < issue.end; k++) covered = true;
    if (!covered) kept.push(issue);
  }
  return [...kept, ...grammar].sort(byPosition);
}

/** Issues outside `range` (the word being typed is left alone until it is finished). */
export function outside(issues: readonly ProofIssue[], range: { start: number; end: number } | null): ProofIssue[] {
  if (!range) return issues.slice();
  return issues.filter((issue) => issue.end < range.start || issue.start > range.end);
}

/** The issue the caret is in (or touching). */
export function issueAt(issues: readonly ProofIssue[], caret: number): ProofIssue | null {
  return issues.find((issue) => issue.start <= caret && caret <= issue.end) ?? null;
}

/**
 * The next issue from the selection (or the previous one), wrapping around.
 * An issue that is already selected is passed over.
 */
export function nextIssue(issues: readonly ProofIssue[], selectionStart: number, selectionEnd: number, backwards = false): ProofIssue | null {
  if (!issues.length) return null;
  const selected = (issue: ProofIssue) => issue.start === selectionStart && issue.end === selectionEnd;
  if (backwards) {
    const before = issues.filter((issue) => issue.end <= selectionStart && !selected(issue));
    return before[before.length - 1] ?? issues[issues.length - 1] ?? null;
  }
  return issues.find((issue) => issue.start >= selectionEnd && !selected(issue)) ?? issues[0] ?? null;
}

/** The key that "Ignore" remembers for an issue. */
export function ignoreKey(issue: ProofIssue): string {
  return issue.kind === 'spell' ? `word:${issue.text}` : `rule:${issue.rule}:${issue.text}`;
}

/** "2 spelling · 1 grammar" (empty when there are none). */
export function issueSummary(issues: readonly ProofIssue[]): string {
  const count = (kind: ProofKind) => issues.filter((issue) => issue.kind === kind).length;
  const parts: string[] = [];
  const spell = count('spell');
  const grammar = count('grammar');
  const style = count('style');
  if (spell) parts.push(`${spell} spelling`);
  if (grammar) parts.push(`${grammar} grammar`);
  if (style) parts.push(`${style} style`);
  return parts.join(' · ');
}
