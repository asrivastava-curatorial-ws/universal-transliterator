/**
 * The window: a header with the file actions, the two views (Transliterate and
 * Translate, each two panes) and the language controls, the status bar, and
 * Setup for the one-time downloads.
 */
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api, type Language, type ModelsStatus, on, type ProofingStatus, type Session, type Settings } from '../api';
import { Icon } from '../ui/icons';
import { attempt, notify, Toasts } from '../ui/toast';
import { About, Preferences, Shortcuts } from './Dialogs';
import { LanguagePicker } from './LanguagePicker';
import { Setup } from './Setup';
import { Translate, type TranslateState } from './Translate';
import { Transliterate, type TransliterateState, type ViewActions } from './Transliterate';

type Status = { kind: 'ready' | 'busy' | 'warning'; text: string; position: string };

const EMPTY_SESSION: Session = { version: 2, language: '', exact: false, roman: '', output: '', autoOutput: '', path: null, modified: false, source: '', translation: '' };

function resolvedTheme(theme: Settings['theme']): 'dark' | 'light' {
  if (theme !== 'system') return theme;
  return window.matchMedia?.('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
}

/** Whether the downloads a language needs are installed. */
function installedFor(language: Language, installed: ReadonlySet<string>, settings: Settings): boolean {
  switch (language.engine) {
    case 'neural':
      return (installed.has('runtime') && installed.has('indicxlit')) || settings.exactLanguages.includes(language.id);
    case 'pinyin':
      return installed.has(settings.chineseVariant === 'traditional' ? 'zh-hant' : 'zh-hans');
    case 'japanese':
      return installed.has('ja') || settings.japaneseMode === 'katakana';
    default:
      return true;
  }
}

export function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [languages, setLanguages] = useState<Language[]>([]);
  const [session, setSession] = useState<Session | null>(null);
  const [models, setModels] = useState<ModelsStatus | null>(null);
  const [proofing, setProofing] = useState<ProofingStatus | null>(null);
  const [setupOpen, setSetupOpen] = useState(false);
  const [dialog, setDialog] = useState<'preferences' | 'shortcuts' | 'about' | null>(null);
  const [menu, setMenu] = useState(false);
  const [status, setStatus] = useState<Status>({ kind: 'busy', text: 'Starting…', position: '' });
  const [title, setTitle] = useState({ name: '', modified: false });
  const [xlitSignal, setXlitSignal] = useState(0);
  const [modelsSignal, setModelsSignal] = useState(0);
  const [indicSignal, setIndicSignal] = useState(0);
  const [pickerSignal, setPickerSignal] = useState(0);
  const [incoming, setIncoming] = useState<{ text: string; from: string; signal: number } | null>(null);
  const transliterateActions = useRef<ViewActions | null>(null);
  const translateActions = useRef<ViewActions | null>(null);
  const sessionRef = useRef<Session>(EMPTY_SESSION);
  const saveTimer = useRef<number | null>(null);
  const settingsTimer = useRef<number | null>(null);
  const settingsRef = useRef<Settings | null>(null);
  const menuBox = useRef<HTMLDivElement>(null);
  settingsRef.current = settings;

  /* ------------------------------------------------------------ loading -- */

  const refreshModels = () => void api.modelsStatus().then(setModels, () => undefined);
  const refreshProofing = () => void api.proofingStatus().then(setProofing, () => undefined);

  useEffect(() => {
    void (async () => {
      const [loaded, list, saved] = await Promise.all([api.getSettings(), api.languages(), api.loadSession().catch(() => null)]);
      setLanguages(list);
      sessionRef.current = { ...EMPTY_SESSION, ...(saved ?? {}) };
      setSession(sessionRef.current);
      setSettings(loaded);
      if (!loaded.setupSeen) setSetupOpen(true);
      refreshModels();
      refreshProofing();
    })().catch((error) => notify(String(error), 'error'));
    const unlisten = [
      on.xlit(() => setXlitSignal((n) => n + 1)),
      on.incoming(() => void openIncoming()),
      on.indicServer(() => setIndicSignal((n) => n + 1)),
      on.indicSetup((event) => {
        if (event.kind === 'done' || event.kind === 'error' || event.kind === 'cancelled') setIndicSignal((n) => n + 1);
      }),
    ];
    return () => unlisten.forEach((p) => void p.then((u) => u()));
  }, []);

  /* ----------------------------------------------------------- settings -- */

  const update = (patch: Partial<Settings>) => {
    const current = settingsRef.current;
    if (!current) return;
    const next = { ...current, ...patch };
    settingsRef.current = next;
    setSettings(next);
    if (settingsTimer.current) window.clearTimeout(settingsTimer.current);
    settingsTimer.current = window.setTimeout(() => {
      settingsTimer.current = null;
      if (settingsRef.current) void api.setSettings(settingsRef.current).catch((error) => notify(String(error), 'error'));
    }, 150);
  };

  const reloadSettings = () =>
    void api.getSettings().then((fresh) => {
      // Keep what the window changed but has not sent yet; folders come from the backend.
      const current = settingsRef.current;
      const merged = current ? { ...current, modelsDir: fresh.modelsDir, translationDir: fresh.translationDir } : fresh;
      settingsRef.current = merged;
      setSettings(merged);
    });

  // Which dictionary English uses depends on the setting (saved a moment after it changes).
  useEffect(() => {
    if (!settings) return;
    const timer = window.setTimeout(refreshProofing, 400);
    return () => window.clearTimeout(timer);
  }, [settings?.englishVariant, settings?.modelsDir]);

  const theme = settings ? resolvedTheme(settings.theme) : 'dark';
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    if (settings?.theme !== 'system') return;
    const query = window.matchMedia('(prefers-color-scheme: light)');
    const onChange = () => (document.documentElement.dataset.theme = resolvedTheme('system'));
    query.addEventListener('change', onChange);
    return () => query.removeEventListener('change', onChange);
  }, [theme, settings?.theme]);

  /* ------------------------------------------------------------ session -- */

  const saveSoon = () => {
    if (saveTimer.current) window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      saveTimer.current = null;
      void api.saveSession(sessionRef.current).catch(() => undefined);
    }, 700);
  };

  const onTransliterateState = (state: TransliterateState) => {
    sessionRef.current = { ...sessionRef.current, ...state, language: settingsRef.current?.language ?? '' };
    saveSoon();
  };
  const onTranslateState = (state: TranslateState) => {
    sessionRef.current = { ...sessionRef.current, ...state };
    saveSoon();
  };

  // Save at once when the window closes.
  useEffect(() => {
    const window_ = getCurrentWindow();
    const stop = window_.onCloseRequested(async () => {
      if (saveTimer.current) window.clearTimeout(saveTimer.current);
      if (settingsTimer.current && settingsRef.current) await api.setSettings(settingsRef.current).catch(() => undefined);
      await api.saveSession(sessionRef.current).catch(() => undefined);
    });
    return () => void stop.then((u) => u());
  }, []);

  /* -------------------------------------------------------------- files -- */

  const view = settings?.view ?? 'transliterate';
  const actions = () => (view === 'translate' ? translateActions.current : transliterateActions.current);

  const openPath = (path: string) =>
    void attempt(async () => {
      const doc = await api.readDocument(path);
      actions()?.openDocument(doc);
    });

  const openIncoming = async () => {
    const paths = await api.takeIncoming();
    const first = paths[0];
    if (first) openPath(first);
    void getCurrentWindow().setFocus().catch(() => undefined);
  };

  useEffect(() => {
    if (!settings) return;
    void openIncoming();
    const stop = getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === 'drop') {
        const first = event.payload.paths[0];
        if (first) openPath(first);
      }
    });
    return () => void stop.then((u) => u());
  }, [!!settings]);

  useEffect(() => {
    const text = title.name ? `${title.modified ? '• ' : ''}${title.name} — Universal Transliterator` : 'Universal Transliterator';
    document.title = text;
    void getCurrentWindow().setTitle(text).catch(() => undefined);
  }, [title]);

  /* --------------------------------------------------------- languages -- */

  const language = useMemo(() => languages.find((l) => l.id === settings?.language), [languages, settings?.language]);
  const installed = useMemo(() => new Set((models?.items ?? []).filter((item) => item.installed).map((item) => item.id)), [models]);

  const pickLanguage = (id: string) => {
    const current = settingsRef.current;
    if (!current || id === current.language) return;
    // The previous language stays one step away (Ctrl+Shift+L switches back to it).
    update({ language: id, recentLanguages: [id, current.language, ...current.recentLanguages.filter((x) => x !== id && x !== current.language)].slice(0, 8) });
    const picked = languages.find((l) => l.id === id);
    if (picked) notify(`${picked.native} · ${picked.name}`, 'info', 1400);
  };

  const toggleMode = () => {
    const current = settingsRef.current;
    if (!current || !language) return;
    if (language.engine === 'neural' && language.supportsExact) {
      const exact = current.exactLanguages.includes(language.id);
      update({ exactLanguages: exact ? current.exactLanguages.filter((x) => x !== language.id) : [...current.exactLanguages, language.id] });
    } else if (language.engine === 'pinyin') {
      update({ chineseVariant: current.chineseVariant === 'traditional' ? 'simplified' : 'traditional' });
    } else if (language.engine === 'japanese') {
      update({ japaneseMode: current.japaneseMode === 'katakana' ? 'hiragana' : 'katakana' });
    }
  };

  /* ---------------------------------------------------------- shortcuts -- */

  useEffect(() => {
    const editKeys = (event: KeyboardEvent) => {
      const ctrl = event.ctrlKey || event.metaKey;
      // The web view's own shortcuts (reload, print, save page, view source, downloads) do not apply here.
      if (event.key === 'F5' || (ctrl && ['KeyR', 'KeyP', 'KeyS', 'KeyU', 'KeyJ', 'KeyG'].includes(event.code))) event.preventDefault();
      // Undo and redo in the text panes: WebKitGTK does not always bind them, so they are run here.
      const editable = event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLInputElement;
      if (ctrl && editable && !event.altKey && (event.code === 'KeyZ' || (event.code === 'KeyY' && !event.shiftKey))) {
        event.preventDefault();
        document.execCommand(event.code === 'KeyY' || event.shiftKey ? 'redo' : 'undo');
      }
    };
    window.addEventListener('keydown', editKeys, true);
    return () => window.removeEventListener('keydown', editKeys, true);
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const current = settingsRef.current;
      if (!current) return;
      const ctrl = event.ctrlKey || event.metaKey;
      if (event.key === 'F1') {
        event.preventDefault();
        setDialog('shortcuts');
        return;
      }
      if (!ctrl || document.querySelector('.overlay')) return;
      const shift = event.shiftKey;
      const code = event.code;
      const run = (work: () => void) => {
        event.preventDefault();
        work();
      };
      if (code === 'KeyN' && !shift) run(() => actions()?.newDocument());
      else if (code === 'KeyO') run(() => actions()?.open());
      else if (code === 'KeyS') run(() => actions()?.save(shift));
      else if (code === 'KeyE') run(() => actions()?.exportDocx());
      else if (code === 'KeyC' && shift) run(() => actions()?.copy());
      else if (code === 'KeyF') run(() => actions()?.find(false));
      else if (code === 'KeyH') run(() => actions()?.find(true));
      else if (code === 'KeyL' && !shift && view === 'transliterate') run(() => setPickerSignal((n) => n + 1));
      else if (code === 'KeyL' && shift && view === 'transliterate') run(() => current.recentLanguages.find((id) => id !== current.language) && pickLanguage(current.recentLanguages.find((id) => id !== current.language) as string));
      else if (code === 'KeyM' && view === 'transliterate') run(toggleMode);
      else if (code === 'KeyK' && !shift) run(() => update({ showKeyboard: !current.showKeyboard }));
      else if (code === 'KeyT' && shift) run(() => update({ theme: resolvedTheme(current.theme) === 'dark' ? 'light' : 'dark' }));
      else if (code === 'KeyV' && shift) run(() => update({ verticalLayout: !current.verticalLayout }));
      else if (code === 'Equal' || code === 'NumpadAdd') run(() => update({ fontSize: Math.min(72, current.fontSize + 1) }));
      else if (code === 'Minus' || code === 'NumpadSubtract') run(() => update({ fontSize: Math.max(9, current.fontSize - 1) }));
      else if (code === 'Digit0' || code === 'Numpad0') run(() => update({ fontSize: 16 }));
      else if (code === 'Comma') run(() => setDialog('preferences'));
      else if (code === 'Digit1' && !event.altKey) run(() => update({ view: 'transliterate' }));
      else if (code === 'Digit2' && !event.altKey) run(() => update({ view: 'translate' }));
      else if (code === 'KeyQ') run(() => void getCurrentWindow().close());
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  useEffect(() => {
    if (!menu) return;
    const away = (event: MouseEvent) => {
      if (menuBox.current && !menuBox.current.contains(event.target as Node)) setMenu(false);
    };
    window.addEventListener('mousedown', away);
    return () => window.removeEventListener('mousedown', away);
  }, [menu]);

  if (!settings || !session) {
    return (
      <div class="loading">
        <span class="status-dot is-busy" /> Starting…
      </div>
    );
  }

  const closeSetup = () => {
    setSetupOpen(false);
    if (!settings.setupSeen) update({ setupSeen: true });
    refreshModels();
    refreshProofing();
  };

  const needsSetup = language ? !installedFor(language, installed, settings) : false;
  const exact = !!language && settings.exactLanguages.includes(language.id);

  const modeControl = () => {
    if (!language) return null;
    const segmented = (options: readonly [string, string, boolean, () => void][], label: string) => (
      <div class="segmented" role="radiogroup" aria-label={label} title={`${label} (Ctrl+M)`}>
        {options.map(([id, text, on, pick]) => (
          <button key={id} type="button" role="radio" aria-checked={on} class={on ? 'is-active' : ''} onClick={pick} data-testid={`mode-${id}`}>
            {text}
          </button>
        ))}
      </div>
    );
    if (language.engine === 'neural' && language.supportsExact)
      return segmented(
        [
          ['ai', 'AI', !exact, () => exact && toggleMode()],
          ['exact', 'Exact', exact, () => !exact && toggleMode()],
        ],
        'AI or exact ITRANS / IAST',
      );
    if (language.engine === 'pinyin')
      return segmented(
        [
          ['simplified', '简体', settings.chineseVariant === 'simplified', () => update({ chineseVariant: 'simplified' })],
          ['traditional', '繁體', settings.chineseVariant === 'traditional', () => update({ chineseVariant: 'traditional' })],
        ],
        'Simplified or traditional characters',
      );
    if (language.engine === 'japanese')
      return segmented(
        [
          ['hiragana', 'ひらがな・漢字', settings.japaneseMode === 'hiragana', () => update({ japaneseMode: 'hiragana' })],
          ['katakana', 'カタカナ', settings.japaneseMode === 'katakana', () => update({ japaneseMode: 'katakana' })],
        ],
        'Kana and kanji, or katakana',
      );
    return null;
  };

  const menuItem = (label: string, keys: string, work: () => void, testId?: string) => (
    <button
      type="button"
      role="menuitem"
      class="menu-item"
      onClick={() => {
        setMenu(false);
        work();
      }}
      data-testid={testId}
    >
      <span>{label}</span>
      {keys && <kbd>{keys}</kbd>}
    </button>
  );

  return (
    <div class="app" data-view={view}>
      <header class="titlebar">
        <div class="toolbar-group">
          <button type="button" class="icon-button" title="New: clear both panes (Ctrl+N)" aria-label="New" onClick={() => actions()?.newDocument()} data-testid="action-new">
            <Icon name="new-file" />
          </button>
          <button type="button" class="icon-button" title="Open a text file (Ctrl+O)" aria-label="Open" onClick={() => actions()?.open()} data-testid="action-open">
            <Icon name="open" />
          </button>
          <button type="button" class="icon-button" title="Save the output as UTF-8 text (Ctrl+S)" aria-label="Save" onClick={() => actions()?.save(false)} data-testid="action-save">
            <Icon name="save" />
          </button>
          <button type="button" class="icon-button" title="Export a Word document (Ctrl+E)" aria-label="Export a Word document" onClick={() => actions()?.exportDocx()}>
            <Icon name="word-doc" />
          </button>
        </div>

        <div class="segmented view-tabs" role="tablist" aria-label="View">
          <button type="button" role="tab" aria-selected={view === 'transliterate'} class={view === 'transliterate' ? 'is-active' : ''} onClick={() => update({ view: 'transliterate' })} title="Ctrl+1" data-testid="tab-transliterate">
            <Icon name="keyboard" size={15} /> Transliterate
          </button>
          <button type="button" role="tab" aria-selected={view === 'translate'} class={view === 'translate' ? 'is-active' : ''} onClick={() => update({ view: 'translate' })} title="Ctrl+2" data-testid="tab-translate">
            <Icon name="translate" size={15} /> Translate
          </button>
        </div>

        <div class="toolbar-center">
          {view === 'transliterate' && (
            <>
              <LanguagePicker
                languages={languages}
                current={language}
                recent={settings.recentLanguages}
                onPick={pickLanguage}
                openSignal={pickerSignal}
                installedFor={(l) => installedFor(l, installed, settings)}
              />
              {modeControl()}
              {needsSetup && (
                <button type="button" class="button button-small button-attention" onClick={() => setSetupOpen(true)} title="This language works better after a one-time download" data-testid="needs-setup">
                  <Icon name="download" size={14} /> Set up
                </button>
              )}
            </>
          )}
        </div>

        <div class="toolbar-group">
          <button type="button" class="button button-copy" onClick={() => actions()?.copy()} title="Copy the output (Ctrl+Shift+C)" data-testid="action-copy">
            <Icon name="copy" size={16} /> Copy
          </button>
          {view === 'transliterate' && (
            <button
              type="button"
              class={`icon-button${settings.showKeyboard ? ' is-on' : ''}`}
              title="On-screen keyboard (Ctrl+K)"
              aria-label="On-screen keyboard"
              aria-pressed={settings.showKeyboard}
              onClick={() => update({ showKeyboard: !settings.showKeyboard })}
              data-testid="toggle-keyboard"
            >
              <Icon name="keyboard" />
            </button>
          )}
          <button
            type="button"
            class="icon-button"
            title="Side by side / stacked panes (Ctrl+Shift+V)"
            aria-label="Side by side or stacked panes"
            onClick={() => update({ verticalLayout: !settings.verticalLayout })}
          >
            <Icon name={settings.verticalLayout ? 'rows' : 'columns'} />
          </button>
          <button
            type="button"
            class="icon-button"
            title="Light / dark theme (Ctrl+Shift+T)"
            aria-label="Light or dark theme"
            onClick={() => update({ theme: theme === 'dark' ? 'light' : 'dark' })}
            data-testid="toggle-theme"
          >
            <Icon name={theme === 'dark' ? 'moon' : 'sun'} />
          </button>
          <div class="menu-box" ref={menuBox}>
            <button type="button" class={`icon-button${menu ? ' is-on' : ''}`} title="Menu" aria-label="Menu" aria-haspopup="menu" aria-expanded={menu} onClick={() => setMenu(!menu)} data-testid="menu">
              <Icon name="menu" />
            </button>
            {menu && (
              <div class="menu" role="menu">
                {menuItem('Setup: models and folders', '', () => setSetupOpen(true), 'menu-setup')}
                {menuItem('Save as…', 'Ctrl+Shift+S', () => actions()?.save(true))}
                {view === 'transliterate' && menuItem('Save Roman input as…', '', () => transliterateActions.current?.saveRoman?.())}
                {menuItem('Find and replace', 'Ctrl+H', () => actions()?.find(true))}
                <div class="menu-separator" />
                {menuItem('Preferences', 'Ctrl+,', () => setDialog('preferences'), 'menu-preferences')}
                {menuItem('Keyboard shortcuts', 'F1', () => setDialog('shortcuts'))}
                {menuItem('About', '', () => setDialog('about'))}
                <div class="menu-separator" />
                {menuItem('Quit', 'Ctrl+Q', () => void getCurrentWindow().close())}
              </div>
            )}
          </div>
        </div>
      </header>

      <main class="main">
        <Transliterate
          active={view === 'transliterate' && !setupOpen}
          settings={settings}
          language={language}
          initial={{ roman: session.roman, output: session.output, autoOutput: session.autoOutput, path: session.path, modified: session.modified }}
          onState={onTransliterateState}
          actions={transliterateActions}
          onTranslate={(text, from) => {
            setIncoming((previous) => ({ text, from, signal: (previous?.signal ?? 0) + 1 }));
            update({ view: 'translate', translateFrom: from, translateTo: from === 'en' ? settings.translateTo : settings.translateTo === from ? 'en' : settings.translateTo });
          }}
          onTitle={(name, modified) => setTitle({ name, modified })}
          onStatus={setStatus}
          xlitSignal={xlitSignal}
          modelsSignal={modelsSignal}
          proofingStatus={proofing}
          openSetup={() => setSetupOpen(true)}
          onProofingRan={refreshProofing}
        />
        <Translate
          active={view === 'translate' && !setupOpen}
          settings={settings}
          update={update}
          initial={{ source: session.source, translation: session.translation }}
          onState={onTranslateState}
          actions={translateActions}
          incoming={incoming}
          onTitle={(name, modified) => setTitle({ name, modified })}
          onStatus={setStatus}
          openSetup={() => setSetupOpen(true)}
          indicSignal={indicSignal}
          proofingStatus={proofing}
          onProofingRan={refreshProofing}
        />
        {setupOpen && (
          <Setup
            settings={settings}
            firstRun={!settings.setupSeen}
            update={update}
            onClose={closeSetup}
            onChanged={() => {
              refreshModels();
              refreshProofing();
              setModelsSignal((n) => n + 1);
            }}
            proofing={proofing}
            onProofingChanged={refreshProofing}
            onSettingsChanged={reloadSettings}
          />
        )}
      </main>

      <footer class="statusbar" data-testid="statusbar">
        <span class={`status-dot is-${status.kind}`} aria-hidden="true" />
        <span class="status-text" data-testid="status-text">
          {setupOpen ? 'Setup: one-time downloads into the folders you choose' : status.text}
        </span>
        <span class="spacer" />
        <span class="status-position">{setupOpen ? '' : status.position}</span>
        <span class="status-zoom" title="Text size: Ctrl+= / Ctrl+- / Ctrl+0">
          {Math.round((settings.fontSize / 16) * 100)}%
        </span>
      </footer>

      {dialog === 'preferences' && <Preferences settings={settings} update={update} onClose={() => setDialog(null)} openSetup={() => setSetupOpen(true)} />}
      {dialog === 'shortcuts' && <Shortcuts onClose={() => setDialog(null)} />}
      {dialog === 'about' && <About onClose={() => setDialog(null)} />}
      <Toasts />
    </div>
  );
}
