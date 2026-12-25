/**
 * Spelling and grammar for one text pane: Hunspell checks a moment after you
 * stop typing, LanguageTool after a longer pause (when turned on) or with F7.
 * The bar under the pane shows the issue at the cursor with its suggestions.
 */
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api, errorText, type ProofingStatus, type Settings, type SpellingLanguage } from '../api';
import { carryIssues, fromGrammar, fromMisspellings, ignoreKey, issueAt, issueSummary, mergeIssues, nextIssue, outside, type ProofIssue } from '../lib/proofing';
import { Icon } from '../ui/icons';
import { attempt, notify } from '../ui/toast';
import { revealMark, type Underline } from './Editor';
import { typeInto } from './Keyboard';

/** Pauses before checking, in milliseconds. */
const SPELL_DELAY = 300;
const GRAMMAR_DELAY = 1500;
/** Longer texts are grammar-checked only on request (F7). */
const GRAMMAR_AUTO_LIMIT = 60_000;

export interface Proofing {
  /** Issues in text order (ignored ones and the word being typed left out). */
  issues: ProofIssue[];
  /** The language's dictionary, installed or not (null: there is none). */
  dictionary: SpellingLanguage | null;
  /** Spelling is checked as you type. */
  spelling: boolean;
  /** LanguageTool is installed and checks this language. */
  grammar: boolean;
  /** …and checks as you type. */
  grammarAuto: boolean;
  busy: string | null;
  error: string | null;
  /** Checks spelling and grammar now; false when nothing here can check this language. */
  checkNow: () => boolean;
  ignore: (issue: ProofIssue) => void;
  addWord: (issue: ProofIssue) => Promise<void>;
  suggest: (issue: ProofIssue) => Promise<string[]>;
}

interface Found {
  /** The text the issues are positioned in. */
  text: string;
  issues: ProofIssue[];
}

/** One-at-a-time running: a request made while a check runs makes it run once more. */
interface Runner {
  busy: boolean;
  again: boolean;
}

export function useProofing({
  text,
  language,
  status,
  settings,
  enabled,
  hold = null,
  onGrammarRan,
}: {
  text: string;
  /** The text's language code (null: unknown). */
  language: string | null;
  status: ProofingStatus | null;
  settings: Settings;
  /** False while the view is hidden or the text is being written by the app. */
  enabled: boolean;
  /** The word being typed: left alone until it is finished. */
  hold?: { start: number; end: number } | null;
  onGrammarRan?: () => void;
}): Proofing {
  const dictionary = (language && status?.spelling.find((s) => s.language === language)) || null;
  const canSpell = !!dictionary?.installed;
  const canGrammar = !!(language && status?.grammar.installed && status.grammar.languages.includes(language));
  const spellAuto = enabled && canSpell && settings.spellCheck;
  const grammarAuto = enabled && canGrammar && settings.grammarCheck;

  const [version, setVersion] = useState(0);
  const bump = () => setVersion((n) => n + 1);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ignored, setIgnored] = useState<ReadonlySet<string>>(() => new Set());

  const latest = useRef({ text, language, running: false });
  latest.current = { text, language, running: !!status?.grammar.running };
  const spelling = useRef<Found>({ text, issues: [] });
  const grammar = useRef<Found>({ text, issues: [] });
  const suggestions = useRef(new Map<string, string[]>());
  const spellRunner = useRef<Runner>({ busy: false, again: false });
  const grammarRunner = useRef<Runner>({ busy: false, again: false });

  // What was found follows the text as it is edited.
  if (spelling.current.text !== text) spelling.current = { text, issues: carryIssues(spelling.current.issues, spelling.current.text, text) };
  if (grammar.current.text !== text) grammar.current = { text, issues: carryIssues(grammar.current.issues, grammar.current.text, text) };

  // Another language (or English spelling): nothing found so far applies.
  useEffect(() => {
    spelling.current = { text: latest.current.text, issues: [] };
    grammar.current = { text: latest.current.text, issues: [] };
    suggestions.current.clear();
    setError(null);
    bump();
  }, [language, dictionary?.id]);

  useEffect(() => {
    if (spellAuto || !spelling.current.issues.length) return;
    spelling.current = { text: latest.current.text, issues: [] };
    bump();
  }, [spellAuto]);

  useEffect(() => {
    if (canGrammar || !grammar.current.issues.length) return;
    grammar.current = { text: latest.current.text, issues: [] };
    bump();
  }, [canGrammar]);

  const run = async (runner: Runner, once: () => Promise<boolean>) => {
    if (runner.busy) {
      runner.again = true;
      return;
    }
    runner.busy = true;
    try {
      do {
        runner.again = false;
        if (!(await once())) break;
      } while (runner.again);
    } catch (problem) {
      setError(errorText(problem));
    } finally {
      runner.busy = false;
    }
  };

  const checkSpelling = () =>
    run(spellRunner.current, async () => {
      const { text: checked, language: lang } = latest.current;
      if (!lang) return false;
      const found = checked.trim() ? await api.spellCheck(lang, checked) : [];
      if (latest.current.language !== lang) return false;
      const now = latest.current.text;
      spelling.current = { text: now, issues: carryIssues(fromMisspellings(found ?? []), checked, now) };
      setError(null);
      bump();
      return true;
    });

  const checkGrammar = (force: boolean) =>
    run(grammarRunner.current, async () => {
      const { text: checked, language: lang, running } = latest.current;
      if (!lang) return false;
      if (!checked.trim()) {
        grammar.current = { text: latest.current.text, issues: [] };
        bump();
        return false;
      }
      if (!force && checked.length > GRAMMAR_AUTO_LIMIT) return false;
      setBusy(running ? 'Checking grammar…' : 'Starting LanguageTool: the first check takes a few seconds…');
      try {
        const found = await api.grammarCheck(lang, checked);
        if (latest.current.language !== lang) return false;
        const now = latest.current.text;
        grammar.current = { text: now, issues: carryIssues(fromGrammar(found ?? [], checked), checked, now) };
        setError(null);
        bump();
        // LanguageTool has just started: the app shows that it runs.
        if (!running) onGrammarRan?.();
        return true;
      } finally {
        setBusy(null);
      }
    });

  useEffect(() => {
    if (!spellAuto) return;
    const timer = window.setTimeout(() => void checkSpelling(), SPELL_DELAY);
    return () => window.clearTimeout(timer);
  }, [text, spellAuto, language, dictionary?.id]);

  useEffect(() => {
    if (!grammarAuto) return;
    const timer = window.setTimeout(() => void checkGrammar(false), GRAMMAR_DELAY);
    return () => window.clearTimeout(timer);
  }, [text, grammarAuto, language, settings.englishVariant]);

  const issues = useMemo(
    () => outside(mergeIssues(spelling.current.issues, grammar.current.issues), hold).filter((issue) => !ignored.has(ignoreKey(issue))),
    [version, text, ignored, hold?.start, hold?.end],
  );

  return {
    issues,
    dictionary,
    spelling: spellAuto,
    grammar: canGrammar && enabled,
    grammarAuto,
    busy,
    error,
    checkNow: () => {
      if (!canSpell && !canGrammar) return false;
      if (canSpell) void checkSpelling();
      if (canGrammar) void checkGrammar(true);
      return true;
    },
    ignore: (issue) => setIgnored((previous) => new Set([...previous, ignoreKey(issue)])),
    addWord: async (issue) => {
      if (language && canSpell) await api.spellAdd(language, issue.text);
      setIgnored((previous) => new Set([...previous, `word:${issue.text}`]));
    },
    suggest: async (issue) => {
      if (issue.replacements) return issue.replacements;
      if (!language || !canSpell) return [];
      const known = suggestions.current.get(issue.text);
      if (known) return known;
      const list = await api.spellSuggest(language, issue.text);
      suggestions.current.set(issue.text, list);
      return list;
    },
  };
}

/** Wavy lines for the editor; `current` is the issue the bar shows. */
export function underlinesFor(issues: readonly ProofIssue[], current: ProofIssue | null): Underline[] {
  return issues.map((issue) => ({ start: issue.start, end: issue.end, kind: issue.kind, current: issue === current }));
}

const KIND_LABEL: Readonly<Record<ProofIssue['kind'], string>> = { spell: 'Spelling', grammar: 'Grammar', style: 'Style' };

/** The bar under a pane: the issue at the cursor, or how many there are. */
export function ProofBar({
  proofing,
  current,
  font,
  dir,
  spellCheckOn,
  onReplace,
  onGo,
  onSetup,
  testId,
}: {
  proofing: Proofing;
  /** The issue at the cursor (when the pane has focus). */
  current: ProofIssue | null;
  font: string;
  dir: 'ltr' | 'rtl' | 'auto';
  spellCheckOn: boolean;
  onReplace: (issue: ProofIssue, text: string) => void;
  onGo: (backwards: boolean) => void;
  onSetup: () => void;
  testId: string;
}) {
  const [list, setList] = useState<string[] | null>(null);

  useEffect(() => {
    setList(current?.replacements ?? null);
    if (!current || current.replacements) return;
    let live = true;
    proofing.suggest(current).then(
      (found) => live && setList(found),
      () => live && setList([]),
    );
    return () => {
      live = false;
    };
  }, [current?.start, current?.end, current?.text, current?.rule]);

  const { issues, dictionary } = proofing;
  const checking = proofing.spelling || proofing.grammar;
  const missing = spellCheckOn && dictionary && !dictionary.installed && !proofing.grammar ? dictionary : null;
  if (!checking && !missing && !issues.length) return null;

  const keep = (event: MouseEvent) => event.preventDefault();
  const summary = issueSummary(issues);

  return (
    <div class="proof-bar" data-testid={testId} role="status">
      {current ? (
        <>
          <span class={`proof-kind proof-kind-${current.kind}`} title={current.kind === 'spell' ? current.message || `Not in the ${dictionary?.name ?? ''} dictionary` : undefined}>
            {KIND_LABEL[current.kind]}
          </span>
          {(current.kind !== 'spell' || (list !== null && !list.length)) && (
            <span class="proof-message" title={current.ruleDescription ? `${current.message} (${current.ruleDescription})` : current.message}>
              {current.kind === 'spell' ? `Not in the ${dictionary?.name ?? 'spelling'} dictionary` : current.message}
            </span>
          )}
          <span class="proof-suggestions">
            {list === null ? (
              <span class="muted">…</span>
            ) : list.length ? (
              list.slice(0, 5).map((replacement) => (
                <button
                  type="button"
                  key={replacement}
                  class="proof-suggestion"
                  style={{ fontFamily: font }}
                  dir={dir}
                  title={`Replace “${current.text}” with “${replacement}”`}
                  onMouseDown={keep}
                  onClick={() => onReplace(current, replacement)}
                  data-testid="proof-suggestion"
                >
                  {replacement || '(remove)'}
                </button>
              ))
            ) : current.kind === 'spell' ? null : (
              <span class="muted">no suggestions</span>
            )}
          </span>
          {current.kind === 'spell' && dictionary?.installed && (
            <button type="button" class="button button-small button-quiet" onMouseDown={keep} onClick={() => void attempt(() => proofing.addWord(current))} data-testid="proof-add">
              Add to dictionary
            </button>
          )}
          <button type="button" class="button button-small button-quiet" onMouseDown={keep} onClick={() => proofing.ignore(current)} data-testid="proof-ignore">
            Ignore
          </button>
        </>
      ) : proofing.busy ? (
        <span class="proof-message">
          <span class="status-dot is-busy" /> {proofing.busy}
        </span>
      ) : proofing.error ? (
        <span class="proof-message tone-bad" title={proofing.error}>
          {proofing.error}
        </span>
      ) : summary ? (
        <span class="proof-message">
          {summary} <span class="muted">· F8: next</span>
        </span>
      ) : missing ? (
        <span class="proof-message muted">
          Spelling: the {missing.name} dictionary is not downloaded.{' '}
          <button type="button" class="link-button" onClick={onSetup} data-testid="proof-setup">
            Set up…
          </button>
        </span>
      ) : (
        <span class="proof-message muted">
          <Icon name="check" size={13} /> {[proofing.spelling ? `Spelling (${dictionary?.name})` : '', proofing.grammar ? (proofing.grammarAuto ? 'grammar' : 'grammar on F7') : ''].filter(Boolean).join(' and ')}: no
          issues
        </span>
      )}
      <span class="proof-tools">
        {issues.length > 1 && (
          <>
            <button type="button" class="icon-button icon-button-small" title="Previous issue (Shift+F8)" aria-label="Previous issue" onMouseDown={keep} onClick={() => onGo(true)}>
              <Icon name="up" size={14} />
            </button>
            <button type="button" class="icon-button icon-button-small" title="Next issue (F8)" aria-label="Next issue" onMouseDown={keep} onClick={() => onGo(false)}>
              <Icon name="down" size={14} />
            </button>
          </>
        )}
        {(checking || issues.length > 0) && (
          <button
            type="button"
            class="icon-button icon-button-small"
            title="Check spelling and grammar now (F7)"
            aria-label="Check spelling and grammar now"
            onMouseDown={keep}
            onClick={() => proofing.checkNow()}
            data-testid={`${testId}-check`}
          >
            <Icon name="spellcheck" size={15} />
          </button>
        )}
      </span>
    </div>
  );
}

/** The current issue in a pane: the one at the cursor while the pane has focus. */
export function currentIssue(proofing: Proofing, area: HTMLTextAreaElement | null, focused: boolean): ProofIssue | null {
  if (!focused || !area) return null;
  return issueAt(proofing.issues, area.selectionStart);
}

/** Selects the next (or previous) issue in a pane and scrolls it into view. */
export function goToIssue(area: HTMLTextAreaElement | null, proofing: Proofing, backwards: boolean, onCaret: () => void) {
  if (!area) return;
  const target = nextIssue(proofing.issues, area.selectionStart, area.selectionEnd, backwards);
  if (!target) {
    notify(proofing.spelling || proofing.grammar ? 'No spelling or grammar issues here.' : 'Nothing checks this language yet: see Setup → Spelling and grammar.', 'info');
    return;
  }
  area.focus();
  area.setSelectionRange(target.start, target.end);
  onCaret();
  window.requestAnimationFrame(() => revealMark(area, 'proof'));
}

/** Replaces an issue's text (undoable with Ctrl+Z). */
export function replaceIssue(area: HTMLTextAreaElement | null, issue: ProofIssue, text: string) {
  if (!area || area.value.slice(issue.start, issue.end) !== issue.text) return;
  area.focus();
  area.setSelectionRange(issue.start, issue.end);
  typeInto(area, text);
}

/** F7: checks now (or says why it cannot). */
export function checkPane(proofing: Proofing, languageName: string) {
  if (!proofing.checkNow()) {
    notify(
      proofing.dictionary
        ? `The ${proofing.dictionary.name} dictionary is not downloaded yet: Setup → Spelling and grammar.`
        : `There is no spelling dictionary or grammar checker for ${languageName || 'this language'}.`,
      'info',
    );
  }
}
