/** Preferences, keyboard shortcuts and About. */
import { Fragment } from 'preact';
import { useEffect, useState } from 'preact/hooks';
import { type AppInfo, api, type Settings } from '../api';
import { Dialog } from '../ui/Dialog';
import { Icon } from '../ui/icons';
import { attempt, notify } from '../ui/toast';

export function Toggle({ label, help, checked, onChange, testId }: { label: string; help?: string; checked: boolean; onChange: (value: boolean) => void; testId?: string }) {
  return (
    <label class="toggle">
      <input type="checkbox" role="switch" checked={checked} onChange={(event) => onChange(event.currentTarget.checked)} data-testid={testId} />
      <span class="toggle-track" aria-hidden="true" />
      <span class="toggle-text">
        {label}
        {help && <span class="toggle-help">{help}</span>}
      </span>
    </label>
  );
}

export function Preferences({ settings, update, onClose, openSetup }: { settings: Settings; update: (patch: Partial<Settings>) => void; onClose: () => void; openSetup: () => void }) {
  const [learned, setLearned] = useState<number | null>(null);
  useEffect(() => void api.learnedCount().then(setLearned), []);
  return (
    <Dialog title="Preferences" onClose={onClose} testId="preferences">
      <h3 class="section-title">Appearance</h3>
      <div class="field-row">
        <label class="field">
          <span class="field-label">Theme</span>
          <select class="input" value={settings.theme} onChange={(event) => update({ theme: event.currentTarget.value as Settings['theme'] })} data-testid="pref-theme">
            <option value="dark">GitHub dark</option>
            <option value="light">GitHub light</option>
            <option value="system">Follow the system</option>
          </select>
        </label>
        <label class="field">
          <span class="field-label">Text size (points; also Ctrl+= and Ctrl+-)</span>
          <input
            class="input"
            type="number"
            min={9}
            max={72}
            value={settings.fontSize}
            onChange={(event) => update({ fontSize: Math.max(9, Math.min(72, Number(event.currentTarget.value) || 16)) })}
          />
        </label>
      </div>
      <Toggle label="Stack the panes" help="One above the other instead of side by side (Ctrl+Shift+V)" checked={settings.verticalLayout} onChange={(value) => update({ verticalLayout: value })} />
      <Toggle label="Show the on-screen keyboard" help="Ctrl+K" checked={settings.showKeyboard} onChange={(value) => update({ showKeyboard: value })} />

      <h3 class="section-title">Typing</h3>
      <Toggle label="The script's own digits" help="Write 0–9 as ० १ २, ০ ১ ২ … where the script has digits" checked={settings.nativeDigits} onChange={(value) => update({ nativeDigits: value })} />
      <Toggle
        label="Remember the alternatives I pick"
        help={learned === null ? '' : `${learned.toLocaleString()} remembered`}
        checked={settings.learningEnabled}
        onChange={(value) => update({ learningEnabled: value })}
      />
      <div class="button-row">
        <button
          type="button"
          class="button button-small"
          disabled={!learned}
          onClick={() =>
            void attempt(async () => {
              await api.forgetLearned();
              setLearned(0);
              notify('Forgot the remembered alternatives.');
            })
          }
        >
          Forget them
        </button>
      </div>
      <Toggle label="Restore both panes on the next start" help="Text is kept on this computer only" checked={settings.autosave} onChange={(value) => update({ autosave: value })} />

      <h3 class="section-title">Spelling and grammar</h3>
      <Toggle
        label="Underline spelling mistakes"
        help="With the dictionaries downloaded in Setup (F8 goes to the next mistake)"
        checked={settings.spellCheck}
        onChange={(value) => update({ spellCheck: value })}
        testId="pref-spell"
      />
      <Toggle
        label="Check grammar as I type"
        help="With LanguageTool from Setup, after a pause in typing; F7 checks at any time"
        checked={settings.grammarCheck}
        onChange={(value) => update({ grammarCheck: value })}
        testId="pref-grammar"
      />
      <label class="field">
        <span class="field-label">English spelling</span>
        <select class="input" value={settings.englishVariant} onChange={(event) => update({ englishVariant: event.currentTarget.value as Settings['englishVariant'] })} data-testid="pref-english">
          <option value="en-GB">British and Indian (colour, organise)</option>
          <option value="en-US">American (color, organize)</option>
        </select>
      </label>
      <p class="help">Words you add to the dictionary are kept in the data folder, one list per language.</p>

      <h3 class="section-title">Translation</h3>
      <Toggle
        label="Allow a translation server on another computer"
        help="Off: only servers on this computer are used, so text never leaves it"
        checked={settings.allowRemoteServer}
        onChange={(value) => update({ allowRemoteServer: value })}
        testId="pref-remote"
      />

      <h3 class="section-title">Models and folders</h3>
      <p class="help">Download folders and the one-time downloads are in Setup.</p>
      <div class="button-row">
        <button
          type="button"
          class="button"
          onClick={() => {
            onClose();
            openSetup();
          }}
        >
          <Icon name="download" size={16} /> Open Setup
        </button>
        <button type="button" class="button button-quiet" onClick={() => void attempt(() => api.openFolder('data'))}>
          Open the data folder
        </button>
      </div>
    </Dialog>
  );
}

const SHORTCUTS: readonly (readonly [string, readonly (readonly [string, string])[]])[] = [
  [
    'Typing',
    [
      ['Alt+1 … Alt+9', 'Pick an alternative for the word at the cursor'],
      ['Ctrl+L', 'Choose language'],
      ['Ctrl+Shift+L', 'Switch back to the previous language'],
      ['Ctrl+M', 'AI ↔ Exact (Indian languages); simplified ↔ traditional; hiragana ↔ katakana'],
      ['Ctrl+K', 'On-screen keyboard'],
      ['Ctrl+Z / Ctrl+Shift+Z', 'Undo / redo in the focused pane'],
    ],
  ],
  [
    'Output and translation',
    [
      ['Ctrl+Enter', 'Translate (in Translate)'],
      ['Ctrl+Shift+C', 'Copy the output (or its selection)'],
      ['Ctrl+F / Ctrl+H', 'Find / replace'],
      ['F3 / Shift+F3', 'Next / previous match'],
      ['Ctrl+Shift+K', 'Convert script or romanize'],
    ],
  ],
  [
    'Spelling and grammar',
    [
      ['F7', 'Check spelling and grammar now'],
      ['F8 / Shift+F8', 'Next / previous mistake'],
    ],
  ],
  [
    'Files',
    [
      ['Ctrl+N', 'New (clear both panes)'],
      ['Ctrl+O', 'Open (drag and drop works too)'],
      ['Ctrl+S / Ctrl+Shift+S', 'Save / save as UTF-8 text'],
      ['Ctrl+E', 'Export a Word document (.docx)'],
    ],
  ],
  [
    'Window',
    [
      ['Ctrl+1 / Ctrl+2', 'Transliterate / Translate'],
      ['Ctrl+= / Ctrl+- / Ctrl+0', 'Text size'],
      ['Ctrl+Shift+T', 'Light / dark theme'],
      ['Ctrl+Shift+V', 'Side by side / stacked panes'],
      ['Ctrl+,', 'Preferences'],
      ['F1', 'This list'],
      ['Ctrl+Q', 'Quit'],
    ],
  ],
];

export function Shortcuts({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title="Keyboard shortcuts" onClose={onClose} wide testId="shortcuts">
      <div class="shortcuts">
        {SHORTCUTS.map(([title, rows]) => (
          <section key={title}>
            <h3 class="section-title">{title}</h3>
            <dl>
              {rows.map(([keys, what]) => (
                <div class="shortcut" key={keys}>
                  <dt>
                    {keys.split(' / ').map((k, i) => (
                      <Fragment key={k}>
                        {i > 0 && ' / '}
                        <kbd>{k}</kbd>
                      </Fragment>
                    ))}
                  </dt>
                  <dd>{what}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </Dialog>
  );
}

export function About({ onClose }: { onClose: () => void }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => void api.appInfo().then(setInfo), []);
  return (
    <Dialog title="About Universal Transliterator" onClose={onClose} testId="about">
      <p class="about-name">
        Universal Transliterator <span class="badge">{info?.version}</span>
      </p>
      <p>
        Type the way you text in Roman letters and get proper script in 42 languages, then translate between English, India's languages and hundreds of others. Free and open source (GPL-3.0-or-later);
        everything runs on this computer: no cloud, no account, no telemetry.
      </p>
      <p class="help">By Abhisht Srivastava. Built with Tauri, Rust and Preact, with code from Benchtop.</p>
      <h3 class="section-title">Offline engines and data</h3>
      <ul class="credits">
        <li>AI4Bharat IndicXlit transliteration model (MIT), run with ONNX Runtime (MIT)</li>
        <li>Rime Pinyin dictionaries: pinyin_simp (Apache-2.0), luna_pinyin and essay (LGPL-3.0)</li>
        <li>Mozc dictionary and connection costs (BSD-3-Clause, the IPAdic licence, public domain)</li>
        <li>Translation: AI4Bharat IndicTrans2 (MIT), M2M-100 (MIT), NLLB-200 (CC BY-NC 4.0), MADLAD-400 (Apache 2.0), via PyTorch and Hugging Face Transformers</li>
        <li>Spelling: Hunspell dictionaries from LibreOffice (each under its own free licence; see Setup), read by spellbook (MPL-2.0)</li>
        <li>Grammar: LanguageTool (LGPL-2.1-or-later) on Eclipse Temurin Java (GPL-2.0 with the Classpath Exception)</li>
        <li>Fonts: JetBrains Mono and Google Noto (SIL Open Font License)</li>
      </ul>
      {info && (
        <dl class="about-paths">
          <dt>Settings</dt>
          <dd>
            <code>{info.configDir}</code>
          </dd>
          <dt>Models and dictionaries</dt>
          <dd>
            <code>{info.modelsDir}</code>
          </dd>
          <dt>Translation</dt>
          <dd>
            <code>{info.translationDir}</code>
          </dd>
        </dl>
      )}
      <div class="button-row">
        <button type="button" class="button" onClick={() => info && void attempt(() => api.openLink(info.repository))}>
          <Icon name="external" size={14} /> Source code on GitHub
        </button>
      </div>
    </Dialog>
  );
}
