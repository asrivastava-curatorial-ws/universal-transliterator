/** Convert script: writes Indian-script text in another Indian script, or romanizes it (IAST, ISO 15919, ITRANS…). */
import { useEffect, useState } from 'preact/hooks';
import { api, type ScriptTarget } from '../api';
import { Dialog } from '../ui/Dialog';
import { attempt, notify } from '../ui/toast';
import { copyText } from '../lib/clipboard';
import { Icon } from '../ui/icons';

let remembered = 'roman:IAST';

export function ConvertDialog({ text, onClose, onReplace }: { text: string; onClose: () => void; onReplace: (converted: string) => void }) {
  const [targets, setTargets] = useState<ScriptTarget[]>([]);
  const [target, setTarget] = useState(remembered);
  const [detected, setDetected] = useState<string | null>(null);
  const [result, setResult] = useState('');
  const [error, setError] = useState('');

  useEffect(() => {
    void api.scriptTargets().then(setTargets);
    void api.detectScript(text).then(setDetected);
  }, []);

  useEffect(() => {
    remembered = target;
    api.convertScript(text, target).then(
      (converted) => {
        setResult(converted);
        setError('');
      },
      (problem) => setError(String(problem)),
    );
  }, [target, text]);

  return (
    <Dialog
      title="Convert script"
      onClose={onClose}
      wide
      testId="convert-dialog"
      footer={
        <>
          <button
            type="button"
            class="button"
            disabled={!result}
            onClick={() =>
              void attempt(async () => {
                await copyText(result);
                notify('Copied the converted text.');
              })
            }
          >
            <Icon name="copy" size={14} /> Copy
          </button>
          <button type="button" class="button button-primary" disabled={!result || result === text} onClick={() => onReplace(result)} data-testid="convert-replace">
            Replace the output
          </button>
        </>
      }
    >
      <p class="help">
        {detected ? `The output is in ${detected}.` : 'No Indian script found in the output: only Indian scripts are converted; other text stays as it is.'} Choose a script or a romanization.
      </p>
      <label class="field">
        <span class="field-label">Write it in</span>
        <select class="input" value={target} onChange={(event) => setTarget(event.currentTarget.value)} data-testid="convert-target">
          <optgroup label="Indian scripts">
            {targets
              .filter((t) => !t.roman)
              .map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
          </optgroup>
          <optgroup label="Roman letters">
            {targets
              .filter((t) => t.roman)
              .map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
          </optgroup>
        </select>
      </label>
      {error ? <p class="tone-bad">{error}</p> : <pre class="convert-preview" data-testid="convert-preview">{result}</pre>}
    </Dialog>
  );
}
