/**
 * Translate: the original on the left, the translation on the right, fully
 * editable.  Translation runs on this computer: IndicTrans2 for English and
 * India's 22 scheduled languages, M2M-100 / NLLB-200 / MADLAD-400 for hundreds
 * of others (all set up once in Setup), or any OpenAI-compatible chat server
 * such as Ollama.  Layout, lists and subtitle timing are kept.
 */
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api, errorText, type IndicStatus, indicAddress, on, type ProofingStatus, type Settings } from '../api';
import { copyText } from '../lib/clipboard';
import { parseChatReply } from '../lib/subtitles';
import { charCount, isRtlLanguage, lineCol, translationFont, translationFontFamily, wordCount } from '../lib/text';
import {
  detectLanguage,
  MODEL_CATALOGUE,
  modelKnows,
  modelName,
  plan,
  rebuild,
  subtitleFormat,
  subtitlePlan,
  TRANSLATION_LANGUAGES,
  translatePieces,
  translationLanguage,
  translationRequest,
} from '../lib/translate';
import { Icon } from '../ui/icons';
import { attempt, notify } from '../ui/toast';
import { ConvertDialog } from './ConvertDialog';
import { Editor, type Mark, revealMark } from './Editor';
import { FindBar } from './FindBar';
import { typeInto } from './Keyboard';
import { checkPane, currentIssue, goToIssue, ProofBar, replaceIssue, underlinesFor, useProofing } from './Proofing';
import type { ViewActions } from './Transliterate';

export interface TranslateState {
  source: string;
  translation: string;
}

export const OLLAMA = 'http://localhost:11434/v1/chat/completions';
const CHAT = '__chat__';

/** A model the app's own translation server runs (rather than a chat model). */
export const isOwnModel = (model: string): boolean => model === 'indictrans2' || model.startsWith('hf:') || MODEL_CATALOGUE.some((m) => m.key === model);

const isLoopback = (url: string): boolean => {
  try {
    const host = new URL(url).hostname.replace(/^\[|\]$/g, '');
    return host === 'localhost' || host === '::1' || host.startsWith('127.');
  } catch {
    return false;
  }
};

/** Waits until the translation server says it is ready (or fails), up to `ms`. */
function waitForServer(ms: number): Promise<number> {
  return new Promise((resolve, reject) => {
    let done = false;
    let unlisten: (() => void) | null = null;
    const finish = (error: string | null, port?: number) => {
      if (done) return;
      done = true;
      window.clearInterval(poll);
      window.clearTimeout(timer);
      unlisten?.();
      if (error) reject(new Error(error));
      else resolve(port as number);
    };
    const check = (status: IndicStatus) => {
      if (status.ready && status.port) finish(null, status.port);
      else if (!status.running && !status.busy) finish(status.message || 'The translation server stopped. See its log in the translation folder.');
    };
    const poll = window.setInterval(() => void api.indicStatus().then(check, () => undefined), 2000);
    const timer = window.setTimeout(() => finish('The translation server took too long to start.'), ms);
    void on
      .indicServer((event) => {
        if (event.ready && event.port) finish(null, event.port);
        else if (!event.ready && event.message) finish(event.message);
      })
      .then((stop) => {
        if (done) stop();
        else unlisten = stop;
      });
  });
}

export function Translate({
  active,
  settings,
  update,
  initial,
  onState,
  actions,
  incoming,
  onTitle,
  onStatus,
  openSetup,
  indicSignal,
  proofingStatus,
  onProofingRan,
}: {
  active: boolean;
  settings: Settings;
  update: (patch: Partial<Settings>) => void;
  initial: TranslateState;
  onState: (state: TranslateState) => void;
  actions: { current: ViewActions | null };
  incoming: { text: string; from: string; signal: number } | null;
  onTitle: (name: string, modified: boolean) => void;
  onStatus: (status: { kind: 'ready' | 'busy' | 'warning'; text: string; position: string }) => void;
  openSetup: () => void;
  /** Changes when the translation setup or server changed. */
  indicSignal: number;
  proofingStatus: ProofingStatus | null;
  /** LanguageTool answered (it may have just started). */
  onProofingRan: () => void;
}) {
  const [source, setSource] = useState(initial.source);
  const [translation, setTranslation] = useState(initial.translation);
  const [fileName, setFileName] = useState('');
  const [savedPath, setSavedPath] = useState<string | null>(null);
  const [modified, setModified] = useState(false);
  const [busy, setBusy] = useState(false);
  const [phase, setPhase] = useState('');
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [summary, setSummary] = useState('');
  const [indic, setIndic] = useState<IndicStatus | null>(null);
  const [showServer, setShowServer] = useState(false);
  const [focus, setFocus] = useState<'source' | 'translation'>('source');
  const [caretTick, setCaretTick] = useState(0);
  const [find, setFind] = useState<{ replace: boolean; signal: number } | null>(null);
  const [findMarks, setFindMarks] = useState<Mark[]>([]);
  const [convert, setConvert] = useState(false);
  const stop = useRef(false);
  const sourceArea = useRef<HTMLTextAreaElement>(null);
  const outputArea = useRef<HTMLTextAreaElement>(null);

  const refreshIndic = () => void api.indicStatus().then(setIndic, () => setIndic(null));
  useEffect(refreshIndic, [indicSignal, active]);
  useEffect(() => {
    const stopListening = on.indicServer(() => refreshIndic());
    return () => void stopListening.then((u) => u());
  }, []);

  useEffect(() => {
    if (!incoming) return;
    setSource(incoming.text);
    setTranslation('');
    setFileName('');
    setSavedPath(null);
    setModified(false);
    setSummary('');
    if (TRANSLATION_LANGUAGES.some((l) => l.code === incoming.from)) update({ translateFrom: incoming.from });
  }, [incoming?.signal]);

  useEffect(() => onState({ source, translation }), [source, translation]);
  useEffect(() => {
    if (active) onTitle(savedPath ? (savedPath.split(/[\\/]/).pop() ?? savedPath) : fileName, modified);
  }, [active, fileName, savedPath, modified]);

  const model = settings.translateModel;
  const own = isOwnModel(model);
  const installedModels = indic?.installed?.models ?? [];
  const indicReady = installedModels.some((m) => m === 'en-indic' || m === 'indic-en');
  const detected = settings.translateFrom === 'auto' && source.trim() ? detectLanguage(source) : null;
  const subtitles = subtitleFormat(source);
  const fromCode = settings.translateFrom === 'auto' ? detected : settings.translateFrom;
  const toCode = settings.translateTo;

  /* ------------------------------------------------- spelling, grammar -- */

  const sourceProof = useProofing({ text: source, language: fromCode, status: proofingStatus, settings, enabled: active, onGrammarRan: onProofingRan });
  const outputProof = useProofing({ text: translation, language: toCode, status: proofingStatus, settings, enabled: active && !busy, onGrammarRan: onProofingRan });
  const sourceIssue = currentIssue(sourceProof, sourceArea.current, focus === 'source');
  const outputIssue = currentIssue(outputProof, outputArea.current, focus === 'translation');
  const languageName = (code: string | null) => (code ? translationLanguage(code).name : '');

  const modelStatus = (): { kind: 'ready' | 'busy' | 'warning'; text: string } => {
    if (busy) return { kind: 'busy', text: phase || 'Translating…' };
    if (!own) return { kind: 'ready', text: `Chat model ${model || '(none)'} at ${settings.translateServer}` };
    if (!indic?.installed) return { kind: 'warning', text: 'Translation is not set up yet: open Setup → Translation (one-time download).' };
    if (model === 'indictrans2' && !indicReady) return { kind: 'warning', text: 'IndicTrans2 is not downloaded: open Setup → Translation.' };
    if (model !== 'indictrans2' && !installedModels.includes(model)) return { kind: 'warning', text: `${modelName(model)} is not downloaded: open Setup → Translation.` };
    if (indic.ready) return { kind: 'ready', text: `${modelName(model)} · running on this computer` };
    if (indic.running) return { kind: 'busy', text: `${modelName(model)} · starting (loading the model)…` };
    return { kind: 'ready', text: `${modelName(model)} · ready on this computer (starts when you translate)` };
  };

  useEffect(() => {
    if (!active) return;
    const area = focus === 'source' ? sourceArea.current : outputArea.current;
    const text = focus === 'source' ? source : translation;
    const { line, col } = lineCol(text, area?.selectionStart ?? 0);
    onStatus({ ...modelStatus(), position: `${focus === 'source' ? 'Original' : 'Translation'} · Ln ${line}, Col ${col}` });
  }, [active, busy, phase, indic, model, settings.translateServer, caretTick, focus, source, translation]);

  /* ---------------------------------------------------------- translate -- */

  const serverAddress = async (): Promise<string> => {
    if (!own) return settings.translateServer;
    let status = await api.indicStatus();
    if (!status.installed) throw new Error('Translation is not set up yet. Open Setup → Translation to download IndicTrans2 (or another model) once; after that it works offline.');
    if (model !== 'indictrans2' && !status.installed.models.includes(model)) throw new Error(`${modelName(model)} is not downloaded. Open Setup → Translation to download it.`);
    if (status.ready && status.port) return indicAddress(status.port);
    if (!status.running) {
      await api.indicStart();
      status = await api.indicStatus();
    }
    setPhase('Starting the translation server: loading the model can take a minute…');
    const port = status.ready && status.port ? status.port : await waitForServer(600_000);
    refreshIndic();
    return indicAddress(port);
  };

  const translate = () =>
    attempt(async () => {
      const text = source;
      if (!text.trim() || busy) return;
      const from = fromCode ? translationLanguage(fromCode) : null;
      const to = translationLanguage(toCode);
      if (from?.code === to.code) throw new Error(`The text is already in ${to.name}: choose another language to translate into.`);
      const unknown = [to, from].find((l) => l && !modelKnows(model, l.code));
      if (unknown)
        throw new Error(
          `${modelName(model)} does not translate ${unknown.name}. ${model === 'indictrans2' ? 'Download M2M-100 or NLLB-200 in Setup → Translation for other languages, or use a chat model.' : 'Choose another model.'}`,
        );
      const subs = subtitlePlan(text);
      const layout = subs ? null : plan(text);
      const pieces = subs ? subs.pieces : (layout?.pieces ?? []);
      if (!pieces.length) throw new Error('There are no words to translate.');
      stop.current = false;
      setBusy(true);
      setSummary('');
      setPhase('');
      try {
        const url = await serverAddress();
        if (own && url !== settings.translateServer) update({ translateServer: url });
        if (!isLoopback(url) && !settings.allowRemoteServer) throw new Error('The translation server is on another computer. Allow that in Preferences → Translation first.');
        const started = performance.now();
        setPhase('');
        setProgress({ done: 0, total: pieces.length });
        const write = (done: readonly string[]) => (subs ? subs.write(done) : layout ? rebuild(layout, done) : '');
        const ask = async (batch: string[]): Promise<string[] | null> => {
          const body = await api.translateRequest(url, JSON.stringify(translationRequest(model, batch, from, to, settings.translateContext)));
          return parseChatReply(body, batch.length);
        };
        const done = await translatePieces(
          pieces,
          ask,
          (count, partial) => {
            setProgress({ done: count, total: pieces.length });
            setTranslation(write(partial));
          },
          () => stop.current,
          own ? 16 : 8,
        );
        setTranslation(write(done));
        setModified(true);
        const seconds = (performance.now() - started) / 1000;
        const message = `${from ? from.name : 'Detected language'} → ${to.name}: ${pieces.length} ${subs ? 'subtitles' : pieces.length === 1 ? 'piece' : 'pieces'} in ${seconds < 10 ? seconds.toFixed(1) : Math.round(seconds)} s`;
        setSummary(message);
      } catch (error) {
        const text = errorText(error);
        if (text === 'Stopped.') notify('Stopped: what was translated so far is kept.', 'info');
        else throw error;
      } finally {
        setBusy(false);
        setProgress(null);
        setPhase('');
      }
    });

  /* ------------------------------------------------------------ actions -- */

  const outName = (extension?: string) => {
    const stem = (fileName || 'translation.txt').replace(/\.[^.]+$/, '');
    const ext = extension ?? subtitles ?? (fileName.match(/\.([^.]+)$/)?.[1] || 'txt');
    return `${stem}.${toCode}.${ext}`;
  };

  const copy = () =>
    void attempt(async () => {
      const area = outputArea.current;
      const selected = area && area.selectionStart !== area.selectionEnd ? area.value.slice(area.selectionStart, area.selectionEnd) : translation;
      if (!selected) return;
      await copyText(selected);
      notify(area && selected !== translation ? 'Copied the selection.' : 'Copied the translation.');
    });

  actions.current = {
    newDocument: () => {
      setSource('');
      setTranslation('');
      setFileName('');
      setSavedPath(null);
      setModified(false);
      setSummary('');
      sourceArea.current?.focus();
    },
    open: () =>
      void attempt(async () => {
        const doc = await api.openDocument();
        if (doc) actions.current?.openDocument(doc);
      }),
    openDocument: (doc) => {
      setSource(doc.text);
      setTranslation('');
      setFileName(doc.name);
      setSavedPath(null);
      setModified(false);
      setSummary('');
      notify(`Opened ${doc.name}.`);
    },
    save: (as) =>
      void attempt(async () => {
        const saved = await api.saveDocument(translation, as ? null : savedPath, outName());
        if (saved) {
          setSavedPath(saved);
          setModified(false);
          notify(`Saved ${saved}`);
        }
      }),
    exportDocx: () =>
      void attempt(async () => {
        const saved = await api.exportDocx(translation, isRtlLanguage(toCode), translationFontFamily(toCode), outName('docx'));
        if (saved) notify(`Exported ${saved}`);
      }),
    copy,
    find: (replace) => setFind((f) => ({ replace, signal: (f?.signal ?? 0) + 1 })),
  };

  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      if (document.querySelector('.overlay')) return;
      const ctrl = event.ctrlKey || event.metaKey;
      if (ctrl && event.key === 'Enter') {
        event.preventDefault();
        void translate();
      } else if (ctrl && event.shiftKey && event.code === 'KeyK') {
        event.preventDefault();
        setConvert(true);
      } else if ((event.key === 'F7' || event.key === 'F8') && !ctrl) {
        event.preventDefault();
        const inSource = focus === 'source';
        const proof = inSource ? sourceProof : outputProof;
        if (event.key === 'F7') checkPane(proof, languageName(inSource ? fromCode : toCode));
        else
          goToIssue(inSource ? sourceArea.current : outputArea.current, proof, event.shiftKey, () => {
            setFocus(inSource ? 'source' : 'translation');
            setCaretTick((t) => t + 1);
          });
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const swap = () => {
    const from = settings.translateFrom === 'auto' ? (detected ?? 'en') : settings.translateFrom;
    update({ translateFrom: settings.translateTo, translateTo: from });
    if (translation) {
      setSource(translation);
      setTranslation(source);
    }
  };

  const chooseModel = (value: string) => {
    if (value === CHAT) {
      const server = isLoopback(settings.translateServer) && /:88\d\d\//.test(settings.translateServer) ? OLLAMA : settings.translateServer;
      update({ translateModel: own ? 'gemma3:12b' : model, translateServer: server });
      setShowServer(true);
    } else {
      update({ translateModel: value });
    }
  };

  const modelChoices = useMemo(() => {
    const list: { value: string; label: string }[] = [{ value: 'indictrans2', label: `IndicTrans2: English ⇄ India's 22 languages${indicReady ? '' : ' (not downloaded)'}` }];
    for (const m of MODEL_CATALOGUE) if (installedModels.includes(m.key) || model === m.key) list.push({ value: m.key, label: `${m.name}${installedModels.includes(m.key) ? '' : ' (not downloaded)'}` });
    for (const key of installedModels.filter((m) => m.startsWith('hf:'))) list.push({ value: key, label: key.slice(3) });
    list.push({ value: CHAT, label: own ? 'Chat model (Ollama, LM Studio…)' : `Chat model: ${model}` });
    return list;
  }, [installedModels.join(','), model, own, indicReady]);

  const fromFont = translationFont(fromCode ?? 'en');
  const toFont = translationFont(toCode);
  const outputMarks: Mark[] = findMarks;

  return (
    <section class={`view view-translate${active ? '' : ' is-hidden'}`} aria-hidden={!active} data-testid="view-translate">
      <div class={`panes${settings.verticalLayout ? ' is-stacked' : ''}`}>
        <div class="pane" data-testid="source-pane">
          <div class="pane-header">
            <label class="pane-select">
              <span class="pane-title">From</span>
              <select class="input input-small" value={settings.translateFrom} onChange={(event) => update({ translateFrom: event.currentTarget.value })} disabled={busy} data-testid="translate-from">
                <option value="auto">{detected ? `Detect (${translationLanguage(detected).name})` : 'Detect from the script'}</option>
                {TRANSLATION_LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.name}
                  </option>
                ))}
              </select>
            </label>
            <button type="button" class="icon-button" title="Swap the languages and texts" aria-label="Swap the languages and texts" onClick={swap} disabled={busy} data-testid="translate-swap">
              <Icon name="swap" />
            </button>
            <span class="pane-meta">
              {[fileName, subtitles ? `${subtitles.toUpperCase()} subtitles: times are kept` : '', source ? `${charCount(source).toLocaleString()} chars` : ''].filter(Boolean).join(' · ')}
            </span>
            <div class="pane-actions">
              <button type="button" class="icon-button" title="Open a text or subtitle file (Ctrl+O)" aria-label="Open a file" onClick={() => actions.current?.open()} disabled={busy}>
                <Icon name="open" />
              </button>
              <button type="button" class="icon-button" title="Clear both panes" aria-label="Clear both panes" onClick={() => actions.current?.newDocument()} disabled={busy || (!source && !translation)}>
                <Icon name="clear" />
              </button>
            </div>
          </div>
          <Editor
            value={source}
            onInput={(value) => setSource(value)}
            underlines={underlinesFor(sourceProof.issues, sourceIssue)}
            font={fromFont}
            fontSize={settings.fontSize}
            dir="auto"
            label="Text to translate"
            placeholder="Type or paste text, open a document or SRT / VTT subtitles, or send the output of Transliterate here."
            textareaRef={sourceArea}
            onCaret={() => setCaretTick((t) => t + 1)}
            onFocus={() => setFocus('source')}
            spellcheck={!sourceProof.spelling}
            testId="translate-source"
          />
          <ProofBar
            proofing={sourceProof}
            current={sourceIssue}
            font={fromFont}
            dir="auto"
            spellCheckOn={settings.spellCheck}
            onReplace={(found, text) => replaceIssue(sourceArea.current, found, text)}
            onGo={(backwards) =>
              goToIssue(sourceArea.current, sourceProof, backwards, () => {
                setFocus('source');
                setCaretTick((t) => t + 1);
              })
            }
            onSetup={openSetup}
            testId="source-proof"
          />
        </div>
        <div class="pane" data-testid="translation-pane">
          <div class="pane-header">
            <label class="pane-select">
              <span class="pane-title">To</span>
              <select class="input input-small" value={settings.translateTo} onChange={(event) => update({ translateTo: event.currentTarget.value })} disabled={busy} data-testid="translate-to">
                {TRANSLATION_LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.name}
                  </option>
                ))}
              </select>
            </label>
            <span class="pane-meta">{translation ? `${wordCount(translation).toLocaleString()} words · ${busy ? 'translating' : 'edit freely'}` : ''}</span>
            <div class="pane-actions">
              <button type="button" class="icon-button" title="Convert script or romanize (Ctrl+Shift+K)" aria-label="Convert script" onClick={() => setConvert(true)} disabled={!translation || busy}>
                <Icon name="shuffle" />
              </button>
              <button type="button" class="icon-button" title="Find and replace (Ctrl+F)" aria-label="Find and replace" onClick={() => actions.current?.find(false)}>
                <Icon name="search" />
              </button>
              <button type="button" class="icon-button" title="Copy the translation (Ctrl+Shift+C)" aria-label="Copy the translation" onClick={copy} disabled={!translation}>
                <Icon name="copy" />
              </button>
            </div>
          </div>
          {find && (
            <FindBar
              text={translation}
              replaceMode={find.replace}
              focusSignal={find.signal}
              readOnly={busy}
              onMarks={setFindMarks}
              onReveal={() => revealMark(outputArea.current, 'current')}
              onReplace={(edits) => {
                const area = outputArea.current;
                if (!area) return;
                for (const edit of edits) area.setRangeText(edit.value, edit.start, edit.end, 'end');
                setTranslation(area.value);
                setModified(true);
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
            value={translation}
            onInput={(value) => {
              setTranslation(value);
              setModified(true);
            }}
            marks={outputMarks}
            underlines={underlinesFor(outputProof.issues, outputIssue)}
            font={toFont}
            fontSize={Math.round(settings.fontSize * 1.05)}
            lineHeight={toCode === 'ur' ? 2.2 : 1.7}
            dir={isRtlLanguage(toCode) ? 'rtl' : 'auto'}
            lang={toCode}
            readOnly={busy}
            label="Translation"
            placeholder="The translation appears here, and you can edit it freely."
            textareaRef={outputArea}
            onCaret={() => setCaretTick((t) => t + 1)}
            onFocus={() => setFocus('translation')}
            spellcheck={!outputProof.spelling}
            testId="translate-output"
          />
          <ProofBar
            proofing={outputProof}
            current={outputIssue}
            font={toFont}
            dir={isRtlLanguage(toCode) ? 'rtl' : 'auto'}
            spellCheckOn={settings.spellCheck}
            onReplace={(found, text) => replaceIssue(outputArea.current, found, text)}
            onGo={(backwards) =>
              goToIssue(outputArea.current, outputProof, backwards, () => {
                setFocus('translation');
                setCaretTick((t) => t + 1);
              })
            }
            onSetup={openSetup}
            testId="translation-proof"
          />
        </div>
      </div>

      <div class="translate-bar" data-testid="translate-bar">
        {busy ? (
          <button
            type="button"
            class="button"
            onClick={() => {
              stop.current = true;
            }}
            data-testid="translate-stop"
          >
            <Icon name="stop" size={14} /> Stop
          </button>
        ) : (
          <button type="button" class="button button-primary" disabled={!source.trim()} onClick={() => void translate()} title="Translate (Ctrl+Enter)" data-testid="translate-run">
            <Icon name="translate" size={16} /> Translate
          </button>
        )}
        <span class="translate-status" role="status" data-testid="translate-status">
          {progress ? `Translating… ${progress.done} of ${progress.total}` : phase || summary}
        </span>
        <span class="spacer" />
        <label class="translate-model">
          <span>Model</span>
          <select class="input input-small" value={own ? model : CHAT} onChange={(event) => chooseModel(event.currentTarget.value)} disabled={busy} data-testid="translate-model">
            {modelChoices.map((choice) => (
              <option key={choice.value} value={choice.value}>
                {choice.label}
              </option>
            ))}
          </select>
        </label>
        <button type="button" class={`icon-button${showServer ? ' is-on' : ''}`} title="Server and model details" aria-label="Server and model details" onClick={() => setShowServer(!showServer)}>
          <Icon name="settings" />
        </button>
        <button type="button" class="button button-small" onClick={openSetup} data-testid="translate-setup">
          <Icon name="download" size={14} /> Models…
        </button>
      </div>

      {showServer && (
        <div class="server-drawer" data-testid="server-drawer">
          {own ? (
            <p class="help">
              {modelName(model)} runs in the translation server on this computer ({indic?.ready && indic.port ? indicAddress(indic.port) : 'started when you translate'}). Nothing leaves this computer.
              {indic?.running && (
                <>
                  {' '}
                  <button
                    type="button"
                    class="link-button"
                    onClick={() =>
                      void attempt(async () => {
                        await api.indicStop();
                        refreshIndic();
                      })
                    }
                  >
                    Stop the server
                  </button>{' '}
                  to free its memory.
                </>
              )}
            </p>
          ) : (
            <div class="server-fields">
              <label class="field">
                <span class="field-label">Server (OpenAI-compatible chat address)</span>
                <input class="input mono" value={settings.translateServer} spellcheck={false} onChange={(event) => update({ translateServer: event.currentTarget.value.trim() })} data-testid="translate-server" />
              </label>
              <label class="field">
                <span class="field-label">Model</span>
                <input class="input mono" value={model} spellcheck={false} onChange={(event) => update({ translateModel: event.currentTarget.value.trim() })} data-testid="translate-model-name" />
              </label>
              <p class="help">
                For Ollama: install it, run <code>ollama pull gemma3:12b</code> once, and keep the address above. LM Studio and llama.cpp servers work too. Servers on this computer always work; one elsewhere on
                your network needs “Allow a translation server on another computer” in Preferences.
              </p>
            </div>
          )}
          <label class="field">
            <span class="field-label">What the text is about (optional: helps chat models with names and terms)</span>
            <input class="input" value={settings.translateContext} onChange={(event) => update({ translateContext: event.currentTarget.value })} placeholder="e.g. a science museum exhibit label about bees" />
          </label>
        </div>
      )}

      {convert && (
        <ConvertDialog
          text={translation}
          onClose={() => setConvert(false)}
          onReplace={(converted) => {
            const area = outputArea.current;
            if (area) {
              area.focus();
              area.select();
              typeInto(area, converted);
            }
            setConvert(false);
            notify('Replaced with the converted text (Ctrl+Z undoes it).');
          }}
        />
      )}
    </section>
  );
}
