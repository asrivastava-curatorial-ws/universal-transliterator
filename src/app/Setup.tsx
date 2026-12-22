/**
 * Setup: the one-time downloads, each into a folder you choose.  Typing models
 * (IndicXlit with ONNX Runtime, the Pinyin and Japanese dictionaries) are
 * checked against their SHA-256 sums; translation models are set up by the
 * translation panel.  Everything works offline afterwards.
 */
import { useEffect, useState } from 'preact/hooks';
import serverScript from '../../scripts/indictrans2-server.py?raw';
import { api, type ModelItem, type ModelProgress, type ModelsStatus, on, type Settings } from '../api';
import { copyText } from '../lib/clipboard';
import { formatBytes } from '../lib/text';
import { MODEL_CATALOGUE, modelName } from '../lib/translate';
import { Icon } from '../ui/icons';
import { attempt, notify } from '../ui/toast';
import { IndicPanel } from './IndicPanel';

const STAGES: Readonly<Record<ModelProgress['stage'], string>> = {
  downloading: 'Downloading',
  checking: 'Checking',
  unpacking: 'Unpacking',
  compiling: 'Preparing the dictionary',
  done: 'Installed',
  error: 'Failed',
  cancelled: 'Cancelled',
};

function FolderRow({
  label,
  path,
  isDefault,
  onChange,
  onReset,
  onOpen,
  busy,
  testId,
}: {
  label: string;
  path: string;
  isDefault: boolean;
  onChange: () => void;
  onReset: () => void;
  onOpen: () => void;
  busy: boolean;
  testId: string;
}) {
  return (
    <div class="folder-row" data-testid={testId}>
      <Icon name="folder" />
      <div class="folder-text">
        <span class="field-label">{label}</span>
        <code class="folder-path" title={path}>
          {path}
        </code>
      </div>
      <button type="button" class="button button-small" onClick={onChange} disabled={busy} data-testid={`${testId}-change`}>
        Change…
      </button>
      {!isDefault && (
        <button type="button" class="button button-small button-quiet" onClick={onReset} disabled={busy}>
          Use the default
        </button>
      )}
      <button type="button" class="icon-button" title="Open the folder" aria-label="Open the folder" onClick={onOpen}>
        <Icon name="external" />
      </button>
    </div>
  );
}

export function Setup({
  settings,
  firstRun,
  update,
  onClose,
  onChanged,
  onSettingsChanged,
}: {
  settings: Settings;
  firstRun: boolean;
  update: (patch: Partial<Settings>) => void;
  onClose: () => void;
  /** Typing models were installed or removed. */
  onChanged: () => void;
  /** A folder changed (settings were saved by the app's backend). */
  onSettingsChanged: () => void;
}) {
  const [status, setStatus] = useState<ModelsStatus | null>(null);
  const [progress, setProgress] = useState<Record<string, ModelProgress>>({});
  const [queue, setQueue] = useState<string[]>([]);
  const [commands, setCommands] = useState<string | null>(null);

  const refresh = () => void api.modelsStatus().then(setStatus);
  useEffect(() => {
    refresh();
    const stop = on.models((event) => {
      setProgress((all) => ({ ...all, [event.id]: event }));
      if (event.stage === 'done' || event.stage === 'error' || event.stage === 'cancelled') refresh();
    });
    return () => void stop.then((u) => u());
  }, []);

  const items = status?.items ?? [];
  const running = (id: string) => {
    const stage = progress[id]?.stage;
    return stage === 'downloading' || stage === 'checking' || stage === 'unpacking' || stage === 'compiling';
  };
  const anyRunning = items.some((item) => running(item.id)) || queue.length > 0;

  const install = async (ids: string[]) => {
    setQueue(ids);
    let failed = 0;
    for (const id of ids) {
      try {
        await api.modelsInstall(id);
      } catch (error) {
        failed++;
        if (!String(error).includes('cancelled')) notify(String(error), 'error');
      }
      setQueue((q) => q.filter((x) => x !== id));
      onChanged();
    }
    setQueue([]);
    refresh();
    if (!failed) notify(ids.length > 1 ? 'Everything is installed: typing works offline now.' : 'Installed.');
  };

  const missing = items.filter((item) => !item.installed);
  const missingSize = missing.reduce((sum, item) => sum + item.downloadSize, 0);

  const itemRow = (item: ModelItem) => {
    const p = progress[item.id];
    const active = running(item.id) || queue.includes(item.id);
    const percent = p && p.total > 0 ? Math.min(100, Math.round((p.received / p.total) * 100)) : null;
    return (
      <li key={item.id} class={`model-item${item.installed ? ' is-installed' : ''}`} data-testid={`model-${item.id}`}>
        <div class="model-main">
          <div class="model-title">
            <strong>{item.name}</strong>
            <span class={`badge${item.installed ? ' badge-ok' : ''}`}>{item.installed ? 'Installed' : formatBytes(item.downloadSize)}</span>
          </div>
          <p class="model-text">
            {item.description} <span class="muted">{item.languages}.</span>
          </p>
          <p class="model-meta">
            Licence {item.licence} ·{' '}
            <button type="button" class="link-button" onClick={() => void attempt(() => api.openLink(item.homepage))}>
              {item.homepage.replace(/^https:\/\//, '')}
            </button>
          </p>
          {active && (
            <div class="model-progress">
              <div class="progress">
                <div class="progress-bar" style={{ width: `${percent ?? (p?.stage === 'compiling' ? 100 : 5)}%` }} data-indeterminate={percent === null ? 'true' : undefined} />
              </div>
              <span class="muted">
                {p ? STAGES[p.stage] : 'Waiting'}
                {p?.message ? `: ${p.message}` : ''}
                {p && p.stage === 'downloading' && p.total > 0 ? ` · ${formatBytes(p.received)} of ${formatBytes(p.total)}` : ''}
              </span>
            </div>
          )}
          {!active && p?.stage === 'error' && <p class="tone-bad">{p.message}</p>}
        </div>
        <div class="model-actions">
          {active ? (
            <button type="button" class="button button-small" onClick={() => void attempt(() => api.modelsCancel(item.id))}>
              Cancel
            </button>
          ) : item.installed ? (
            <button
              type="button"
              class="button button-small button-quiet"
              onClick={() =>
                void attempt(async () => {
                  await api.modelsRemove(item.id);
                  refresh();
                  onChanged();
                  notify(`${item.name} was removed.`);
                })
              }
              data-testid={`model-${item.id}-remove`}
            >
              Remove
            </button>
          ) : (
            <button type="button" class="button button-small" onClick={() => void install([item.id])} disabled={anyRunning} data-testid={`model-${item.id}-install`}>
              <Icon name="download" size={14} /> Download
            </button>
          )}
        </div>
      </li>
    );
  };

  const folderChange = (kind: 'models' | 'translation') =>
    void attempt(async () => {
      const chosen = await api.chooseFolder(kind);
      if (chosen) {
        onSettingsChanged();
        refresh();
        onChanged();
        notify(`${kind === 'models' ? 'Typing models' : 'Translation'} now use ${chosen}`);
      }
    });
  const folderReset = (kind: 'models' | 'translation') =>
    void attempt(async () => {
      await api.resetFolder(kind);
      onSettingsChanged();
      refresh();
      onChanged();
    });

  return (
    <section class="setup" data-testid="setup">
      <header class="setup-header">
        <div>
          <h1>{firstRun ? 'Welcome: set up typing and translation' : 'Setup: models and folders'}</h1>
          <p class="help">
            The app is installed. These are one-time downloads into folders you choose; after them everything works offline. Rule-based languages (Korean, Vietnamese, Arabic, Russian, Greek and
            more) and the exact ITRANS mode for Indian languages work without any download.
          </p>
        </div>
        <button type="button" class="button button-primary" onClick={onClose} data-testid="setup-done">
          {firstRun ? (missing.length ? 'Skip for now' : 'Start typing') : 'Done'}
        </button>
      </header>

      <div class="setup-columns">
        <section class="card" data-testid="setup-typing">
          <h2 class="card-title">
            <Icon name="keyboard" /> Typing models
          </h2>
          {status && (
            <FolderRow
              label="Typing models folder"
              path={status.folder}
              isDefault={status.folder === status.defaultFolder}
              onChange={() => folderChange('models')}
              onReset={() => folderReset('models')}
              onOpen={() => void attempt(() => api.openFolder('models'))}
              busy={anyRunning}
              testId="models-folder"
            />
          )}
          <div class="button-row">
            <button type="button" class="button button-primary" disabled={!missing.length || anyRunning} onClick={() => void install(missing.map((item) => item.id))} data-testid="models-install-all">
              <Icon name="download" size={16} /> {anyRunning ? 'Downloading…' : missing.length ? `Download all (${formatBytes(missingSize)})` : 'All typing models are installed'}
            </button>
            <button
              type="button"
              class="button"
              disabled={anyRunning}
              onClick={() =>
                void attempt(async () => {
                  const result = await api.modelsImport();
                  if (!result) return;
                  refresh();
                  onChanged();
                  if (result.imported.length) notify(`Imported: ${result.imported.join(', ')}.`);
                  else notify(`Nothing to import there.${result.rejected.length ? ` ${result.rejected.join(' ')}` : ''}`, 'error');
                })
              }
              data-testid="models-import"
            >
              <Icon name="folder" size={16} /> Import from a folder…
            </button>
            <button type="button" class="button button-quiet" onClick={() => void api.downloadCommands().then(setCommands)}>
              Download elsewhere…
            </button>
          </div>
          {commands && (
            <div class="commands">
              <p class="help">
                On a computer with internet, download these files into one folder (wget or curl), copy the folder here and use <strong>Import from a folder</strong>. Every file is checked against its
                SHA-256 sum.
              </p>
              <pre class="commands-text">{commands}</pre>
              <div class="button-row">
                <button
                  type="button"
                  class="button button-small"
                  onClick={() =>
                    void attempt(async () => {
                      await copyText(commands);
                      notify('Copied the commands.');
                    })
                  }
                >
                  <Icon name="copy" size={14} /> Copy
                </button>
                <button type="button" class="button button-small button-quiet" onClick={() => setCommands(null)}>
                  Hide
                </button>
              </div>
            </div>
          )}
          <ul class="model-list">{items.map(itemRow)}</ul>
        </section>

        <section class="card" data-testid="setup-translation">
          <h2 class="card-title">
            <Icon name="translate" /> Translation
          </h2>
          {status && (
            <FolderRow
              label="Translation folder (Python, PyTorch and models: 2–15 GB)"
              path={status.translationFolder}
              isDefault={status.translationFolder === status.defaultTranslationFolder}
              onChange={() => folderChange('translation')}
              onReset={() => folderReset('translation')}
              onOpen={() => void attempt(() => api.openFolder('translation'))}
              busy={false}
              testId="translation-folder"
            />
          )}
          <IndicPanel
            script={serverScript}
            catalogue={MODEL_CATALOGUE}
            onReady={(address) => {
              update({ translateServer: address, translateModel: 'indictrans2' });
              notify('Translate now uses IndicTrans2 on this computer.');
            }}
            onModel={(address, model) => {
              update({ translateServer: address, translateModel: model });
              notify(`Translate now uses ${modelName(model)} on this computer.`);
            }}
          />
          <p class="help">
            No download needed if you already run a chat model: choose <strong>Chat model</strong> under Translate and point it at Ollama, LM Studio or a llama.cpp server (current:{' '}
            <code>{settings.translateServer}</code>).
          </p>
        </section>
      </div>
    </section>
  );
}
