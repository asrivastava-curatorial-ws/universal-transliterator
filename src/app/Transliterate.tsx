/**
 * Transliterate: Roman letters on the left, the script on the right.  Every
 * change is converted again; edits made in the output are kept (three-way
 * merge in the engine).  Click a word, or press Alt+1…9, for alternatives.
 */
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api, type Candidate, type Language, type Options, type ProofingStatus, type RenderResponse, type Settings, type Span } from '../api';
import { copyText } from '../lib/clipboard';
import { charCount, fontStack, lineCol, MONO_STACK, translationCode, wordCount } from '../lib/text';
import { TRANSLATION_LANGUAGES } from '../lib/translate';
import { Icon } from '../ui/icons';
import { attempt, notify } from '../ui/toast';
import { ConvertDialog } from './ConvertDialog';
import { Editor, type Mark, revealMark } from './Editor';
import { FindBar } from './FindBar';
import { Keyboard, typeInto } from './Keyboard';
import { checkPane, currentIssue, goToIssue, ProofBar, replaceIssue, underlinesFor, useProofing } from './Proofing';

export interface TransliterateState {
  roman: string;
  output: string;
  autoOutput: string;
  path: string | null;
  modified: boolean;
}

export interface ViewActions {
  newDocument: () => void;
  open: () => void;
  openDocument: (doc: { path: string; name: string; text: string; roman: boolean }) => void;
  save: (as: boolean) => void;
  exportDocx: () => void;
  copy: () => void;
  find: (replace: boolean) => void;
  /** Transliterate only: save the Roman text. */
  saveRoman?: () => void;
}

export function optionsFor(language: Language | undefined, settings: Settings): Options {
  return {
    exact: !!language && language.supportsExact && settings.exactLanguages.includes(language.id),
    nativeDigits: settings.nativeDigits,
    traditional: settings.chineseVariant === 'traditional',
    katakana: settings.japaneseMode === 'katakana',
  };
}

export function Transliterate({
  active,
  settings,
  language,
  initial,
  onState,
  actions,
  onTranslate,
  onTitle,
  onStatus,
  xlitSignal,
  modelsSignal,
  proofingStatus,
  openSetup,
  onProofingRan,
}: {
  active: boolean;
  settings: Settings;
  language: Language | undefined;
  initial: TransliterateState;
  onState: (state: TransliterateState) => void;
  actions: { current: ViewActions | null };
  onTranslate: (text: string, from: string) => void;
  onTitle: (name: string, modified: boolean) => void;
  onStatus: (status: { kind: 'ready' | 'busy' | 'warning'; text: string; position: string }) => void;
  /** Changes when the AI model has answered. */
  xlitSignal: number;
  /** Changes when typing models were installed or removed. */
  modelsSignal: number;
  proofingStatus: ProofingStatus | null;
  openSetup: () => void;
  /** LanguageTool answered (it may have just started). */
  onProofingRan: () => void;
}) {
  const [roman, setRoman] = useState(initial.roman);
  const [output, setOutput] = useState(initial.output);
  const [path, setPath] = useState<string | null>(initial.path);
  const [modified, setModified] = useState(initial.modified);
  const [words, setWords] = useState<Span[]>([]);
  const [status, setStatus] = useState<RenderResponse['status']>({ kind: 'busy', text: 'Starting…' });
  const [focus, setFocus] = useState<'roman' | 'output'>('roman');
  const [caretTick, setCaretTick] = useState(0);
  const [span, setSpan] = useState<Span | null>(null);
  const [candidates, setCandidates] = useState<Candidate[] | 'pending' | null>(null);
  const [find, setFind] = useState<{ replace: boolean; signal: number } | null>(null);
  const [findMarks, setFindMarks] = useState<Mark[]>([]);
  const [convert, setConvert] = useState(false);
  const [truncated, setTruncated] = useState(false);

  const romanArea = useRef<HTMLTextAreaElement>(null);
  const outputArea = useRef<HTMLTextAreaElement>(null);
  const auto = useRef(initial.autoOutput);
  const romanNow = useRef(roman);
  const inflight = useRef(false);
  const dirty = useRef(false);
  const languageRef = useRef(language);
  const optionsRef = useRef<Options>(optionsFor(language, settings));

  const options = useMemo(() => optionsFor(language, settings), [language, settings.exactLanguages, settings.nativeDigits, settings.chineseVariant, settings.japaneseMode]);
  languageRef.current = language;
  optionsRef.current = options;
  romanNow.current = roman;

  const outputFont = language ? fontStack(language.engine === 'pinyin' && options.traditional ? 'Noto Sans CJK TC' : language.font) : MONO_STACK;
  const rtl = !!language?.rtl;

  /* ---------------------------------------------------------- rendering -- */

  const run = async () => {
    if (inflight.current) return;
    inflight.current = true;
    try {
      while (dirty.current) {
        dirty.current = false;
        const lang = languageRef.current;
        if (!lang) break;
        const area = outputArea.current;
        const ours = area ? area.value : '';
        const response = await api.render({ language: lang.id, roman: romanNow.current, options: optionsRef.current, base: auto.current, ours });
        // The output was edited while converting: convert again against the new text.
        if (area && area.value !== ours) {
          dirty.current = true;
          continue;
        }
        if (area && response.edit) area.setRangeText(response.edit.text, response.edit.start, response.edit.end, 'preserve');
        auto.current = response.auto;
        setOutput(area ? area.value : response.merged);
        setWords(response.words);
        setStatus(response.status);
        setTruncated(response.truncated);
      }
    } catch (error) {
      setStatus({ kind: 'warning', text: String(error) });
    } finally {
      inflight.current = false;
    }
  };

  const requestRender = () => {
    dirty.current = true;
    void run();
  };

  useEffect(requestRender, [language?.id, options.exact, options.nativeDigits, options.traditional, options.katakana, xlitSignal, modelsSignal]);

  /* ------------------------------------------------------- alternatives -- */

  const currentSpan = (): Span | null => {
    if (focus === 'output') {
      const area = outputArea.current;
      if (!area || area.value !== auto.current) return null;
      const caret = area.selectionStart;
      return words.find((w) => w.output[0] <= caret && caret <= w.output[1]) ?? null;
    }
    const caret = romanArea.current?.selectionStart ?? roman.length;
    return words.find((w) => w.roman[0] <= caret && caret <= w.roman[1]) ?? [...words].reverse().find((w) => w.roman[1] <= caret) ?? null;
  };

  useEffect(() => {
    const next = currentSpan();
    setSpan((previous) => (previous && next && previous.key === next.key && previous.text === next.text && previous.roman[0] === next.roman[0] ? previous : next));
  }, [words, caretTick, focus]);

  useEffect(() => {
    if (!span || !language) {
      setCandidates(null);
      return;
    }
    let live = true;
    api.alternatives(language.id, options, span).then(
      (list) => live && setCandidates(list ?? 'pending'),
      () => live && setCandidates(null),
    );
    return () => {
      live = false;
    };
  }, [span?.key, span?.text, span?.roman[0], language?.id, options, xlitSignal]);

  const choose = (index: number) => {
    const list = Array.isArray(candidates) ? candidates : [];
    const candidate = list[index];
    if (!span || !candidate || !language) return;
    void attempt(async () => {
      await api.choose(language.id, options, span, candidate.text);
      requestRender();
      notify(settings.learningEnabled ? `${span.word} → ${candidate.text} · remembered` : `${span.word} → ${candidate.text}`);
    });
  };

  /* ------------------------------------------------- spelling, grammar -- */

  // The word being typed in the Roman pane is checked once it is finished.
  const romanCaret = romanArea.current?.selectionStart ?? roman.length;
  const typing = focus === 'roman' && span && output === auto.current && romanCaret === span.roman[1] ? { start: span.output[0], end: span.output[1] } : null;
  const proofLanguage = language ? translationCode(language.id, options.traditional) : null;
  const proof = useProofing({ text: output, language: proofLanguage, status: proofingStatus, settings, enabled: active, hold: typing, onGrammarRan: onProofingRan });
  const issue = currentIssue(proof, outputArea.current, focus === 'output');

  /* -------------------------------------------------------------- state -- */

  useEffect(() => {
    onState({ roman, output, autoOutput: auto.current, path, modified });
  }, [roman, output, path, modified]);

  useEffect(() => {
    if (active) onTitle(path ? (path.split(/[\\/]/).pop() ?? path) : '', modified);
  }, [active, path, modified]);

  const position = () => {
    const area = focus === 'output' ? outputArea.current : romanArea.current;
    const text = focus === 'output' ? output : roman;
    const { line, col } = lineCol(text, area?.selectionStart ?? 0);
    return `${focus === 'output' ? 'Output' : 'Roman'} · Ln ${line}, Col ${col}`;
  };

  useEffect(() => {
    if (active) onStatus({ ...status, text: truncated ? `${status.text} · only the first 1 MB is converted` : status.text, position: position() });
  }, [active, status, caretTick, focus, roman, output, truncated]);

  /* ------------------------------------------------------------ editing -- */

  const onRoman = (value: string) => {
    setRoman(value);
    romanNow.current = value;
    requestRender();
  };

  const onOutput = (value: string) => {
    setOutput(value);
    setModified(true);
  };

  const setOutputText = (start: number, end: number, value: string) => {
    const area = outputArea.current;
    if (!area) return;
    area.setRangeText(value, start, end, 'end');
    onOutput(area.value);
  };

  const clearAll = () => {
    setRoman('');
    romanNow.current = '';
    const area = outputArea.current;
    if (area) area.value = '';
    auto.current = '';
    setOutput('');
    setWords([]);
    setPath(null);
    setModified(false);
    requestRender();
    romanArea.current?.focus();
  };

  const copy = () =>
    void attempt(async () => {
      const area = outputArea.current;
      const selected = area && area.selectionStart !== area.selectionEnd ? area.value.slice(area.selectionStart, area.selectionEnd) : output;
      if (!selected) return;
      await copyText(selected);
      notify(area && selected !== output ? 'Copied the selection.' : 'Copied the output.');
    });

  const suggestedName = () => (path ? (path.split(/[\\/]/).pop() ?? 'text.txt') : `${language?.id ?? 'text'}.txt`);

  actions.current = {
    newDocument: clearAll,
    open: () =>
      void attempt(async () => {
        const doc = await api.openDocument();
        if (doc) actions.current?.openDocument(doc);
      }),
    openDocument: (doc) => {
      if (doc.roman) {
        setRoman(doc.text);
        romanNow.current = doc.text;
        setPath(null);
        setModified(true);
        requestRender();
        notify(`Opened ${doc.name} as Roman text.`);
      } else {
        const area = outputArea.current;
        if (area) area.value = doc.text;
        setOutput(doc.text);
        setPath(doc.path);
        setModified(false);
        notify(`Opened ${doc.name} for editing in the output pane.`);
      }
    },
    save: (as) =>
      void attempt(async () => {
        const saved = await api.saveDocument(output, as ? null : path, suggestedName());
        if (saved) {
          setPath(saved);
          setModified(false);
          notify(`Saved ${saved}`);
        }
      }),
    exportDocx: () =>
      void attempt(async () => {
        if (!language) return;
        const saved = await api.exportDocx(output, language.rtl, language.font, suggestedName().replace(/\.[^.]+$/, '') + '.docx');
        if (saved) notify(`Exported ${saved}`);
      }),
    copy,
    find: (replace) => setFind((f) => ({ replace, signal: (f?.signal ?? 0) + 1 })),
    saveRoman: () =>
      void attempt(async () => {
        const saved = await api.saveDocument(roman, null, `${suggestedName().replace(/\.[^.]+$/, '')}.roman.txt`);
        if (saved) notify(`Saved the Roman input to ${saved}`);
      }),
  };

  const onKeyboard = (value: string) => {
    const area = focus === 'output' ? outputArea.current : romanArea.current;
    if (area) typeInto(area, value);
  };

  /* ---------------------------------------------------------- shortcuts -- */

  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      if (document.querySelector('.overlay')) return;
      const ctrl = event.ctrlKey || event.metaKey;
      if (event.altKey && !ctrl && /^Digit[1-9]$|^Numpad[1-9]$/.test(event.code)) {
        event.preventDefault();
        choose(Number(event.code.slice(-1)) - 1);
      } else if (ctrl && event.shiftKey && event.code === 'KeyK') {
        event.preventDefault();
        setConvert(true);
      } else if (ctrl && event.shiftKey && event.code === 'KeyN') {
        event.preventDefault();
        clearAll();
      } else if (event.key === 'F7' && !ctrl) {
        event.preventDefault();
        checkPane(proof, language?.name ?? '');
      } else if (event.key === 'F8' && !ctrl) {
        event.preventDefault();
        goToIssue(outputArea.current, proof, event.shiftKey, () => {
          setFocus('output');
          setCaretTick((t) => t + 1);
        });
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  /* ------------------------------------------------------------- render -- */

  const romanMarks: Mark[] = span ? [{ start: span.roman[0], end: span.roman[1], kind: 'word' }] : [];
  const outputMarks: Mark[] = [...(span && output === auto.current ? [{ start: span.output[0], end: span.output[1], kind: 'word' as const }] : []), ...findMarks];
  const translatable = language ? TRANSLATION_LANGUAGES.some((l) => l.code === translationCode(language.id, options.traditional)) : false;
  const note = options.exact ? language?.exactNote : language?.note;
  const list = Array.isArray(candidates) ? candidates : [];

  return (
    <section class={`view view-transliterate${active ? '' : ' is-hidden'}`} aria-hidden={!active} data-testid="view-transliterate">
      <div class={`panes${settings.verticalLayout ? ' is-stacked' : ''}`}>
        <div class="pane" data-testid="roman-pane">
          <div class="pane-header">
            <h2 class="pane-title">Roman input</h2>
            <span class="pane-hint" title={note}>
              {note}
            </span>
            <div class="pane-actions">
              <button type="button" class="icon-button" title="Clear both panes (Ctrl+Shift+N)" aria-label="Clear both panes" onClick={clearAll} disabled={!roman && !output}>
                <Icon name="clear" />
              </button>
            </div>
          </div>
          <Editor
            value={roman}
            onInput={onRoman}
            marks={romanMarks}
            font={MONO_STACK}
            fontSize={settings.fontSize}
            dir="ltr"
            label="Roman input"
            placeholder={language ? `Type the way you text, for example: ${language.example}` : ''}
            textareaRef={romanArea}
            onCaret={() => setCaretTick((t) => t + 1)}
            onFocus={() => setFocus('roman')}
            testId="roman-input"
          />
        </div>
        <div class="pane" data-testid="output-pane">
          <div class="pane-header">
            <h2 class="pane-title" dir="auto">
              <span style={{ fontFamily: outputFont }}>{language?.native}</span>
              <span class="pane-title-meta"> · {options.exact ? language?.exactLabel : language?.engineLabel}</span>
            </h2>
            <span class="pane-meta">
              {output ? (language?.engine === 'pinyin' || language?.engine === 'japanese' ? '' : `${wordCount(output).toLocaleString()} words · `) + `${charCount(output).toLocaleString()} chars` : ''}
              {output && output !== auto.current ? ' · edited' : ''}
            </span>
            <div class="pane-actions">
              {translatable && (
                <button
                  type="button"
                  class="icon-button"
                  title="Translate the output"
                  aria-label="Translate the output"
                  disabled={!output.trim()}
                  onClick={() => language && onTranslate(output, translationCode(language.id, options.traditional))}
                  data-testid="send-to-translate"
                >
                  <Icon name="translate" />
                </button>
              )}
              <button type="button" class="icon-button" title="Convert script or romanize (Ctrl+Shift+K)" aria-label="Convert script" onClick={() => setConvert(true)} disabled={!output}>
                <Icon name="shuffle" />
              </button>
              <button type="button" class="icon-button" title="Find and replace (Ctrl+F)" aria-label="Find and replace" onClick={() => actions.current?.find(false)}>
                <Icon name="search" />
              </button>
              <button type="button" class="icon-button" title="Copy the output (Ctrl+Shift+C)" aria-label="Copy the output" onClick={copy} disabled={!output}>
                <Icon name="copy" />
              </button>
            </div>
          </div>
          {find && (
            <FindBar
              text={output}
              replaceMode={find.replace}
              focusSignal={find.signal}
              onMarks={setFindMarks}
              onReveal={() => revealMark(outputArea.current, 'current')}
              onReplace={(edits) => {
                for (const edit of edits) setOutputText(edit.start, edit.end, edit.value);
                notify(edits.length === 1 ? 'Replaced.' : `Replaced ${edits.length}.`);
              }}
              onClose={() => {
                setFind(null);
                setFindMarks([]);
                outputArea.current?.focus();
              }}
            />
          )}
          <Editor
            value={output}
            onInput={onOutput}
            marks={outputMarks}
            underlines={underlinesFor(proof.issues, issue)}
            font={outputFont}
            fontSize={Math.round(settings.fontSize * (language?.font === 'Noto Nastaliq Urdu' ? 1.05 : 1.1))}
            lineHeight={language?.font === 'Noto Nastaliq Urdu' ? 2.2 : 1.7}
            dir={rtl ? 'rtl' : 'ltr'}
            lang={language?.id}
            label="Output"
            placeholder="The script appears here. You can edit it: your changes are kept while you type on the left."
            textareaRef={outputArea}
            onCaret={() => setCaretTick((t) => t + 1)}
            onFocus={() => setFocus('output')}
            testId="output-text"
          />
          <ProofBar
            proofing={proof}
            current={issue}
            font={outputFont}
            dir={rtl ? 'rtl' : 'ltr'}
            spellCheckOn={settings.spellCheck}
            onReplace={(found, text) => replaceIssue(outputArea.current, found, text)}
            onGo={(backwards) =>
              goToIssue(outputArea.current, proof, backwards, () => {
                setFocus('output');
                setCaretTick((t) => t + 1);
              })
            }
            onSetup={openSetup}
            testId="output-proof"
          />
        </div>
      </div>

      <div class="candidates" data-testid="candidates">
        {span ? (
          <>
            <span class="candidates-word">{span.word} →</span>
            {candidates === 'pending' ? (
              <span class="candidates-hint">asking the AI model…</span>
            ) : (
              list.map((candidate, index) => (
                <button
                  type="button"
                  key={`${index}-${candidate.text}`}
                  class={`candidate${candidate.text === span.text ? ' is-current' : ''}`}
                  title={`Use “${candidate.text}” for “${span.word}” (Alt+${index + 1})`}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => choose(index)}
                  data-testid="candidate"
                >
                  {index < 9 && <span class="candidate-number">{index + 1}</span>}
                  <span class="candidate-text" style={{ fontFamily: outputFont }} dir={rtl ? 'rtl' : 'ltr'}>
                    {candidate.text}
                  </span>
                  {candidate.hint && <span class="candidate-hint">{candidate.hint}</span>}
                </button>
              ))
            )}
          </>
        ) : (
          <span class="candidates-hint">
            {focus === 'output' && output !== auto.current ? 'Output edited by hand: click a word in the Roman pane for alternatives' : 'Alternatives appear here: click any word, or press Alt+1…9'}
          </span>
        )}
      </div>

      {settings.showKeyboard && language && <Keyboard layoutId={language.keyboard} font={outputFont} onKey={onKeyboard} />}

      {convert && (
        <ConvertDialog
          text={output}
          onClose={() => setConvert(false)}
          onReplace={(converted) => {
            const area = outputArea.current;
            if (area) {
              area.focus();
              area.select();
              typeInto(area, converted);
            }
            setConvert(false);
            notify('Replaced with the converted text (Ctrl+Z in the output undoes it).');
          }}
        />
      )}
    </section>
  );
}
