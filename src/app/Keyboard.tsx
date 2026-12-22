/** The on-screen keyboard for a script: keys go into the pane used last. */
import { useEffect, useState } from 'preact/hooks';
import { api, type Layout } from '../api';
import { keyLabel, matraKeys } from '../lib/text';

const SKIP = new Set(['Space', 'Enter', 'Backspace']);

export function Keyboard({ layoutId, font, onKey }: { layoutId: string; font: string; onKey: (value: string) => void }) {
  const [layout, setLayout] = useState<Layout | null>(null);
  useEffect(() => {
    let live = true;
    api.keyboard(layoutId).then(
      (found) => live && setLayout(found),
      () => live && setLayout(null),
    );
    return () => {
      live = false;
    };
  }, [layoutId]);
  if (!layout) return null;
  const matras = matraKeys(layout.id);
  const key = (value: string) => (
    <button
      type="button"
      class="key"
      tabIndex={-1}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => onKey(value)}
      title={value}
      data-testid="keyboard-key"
    >
      {keyLabel(value)}
    </button>
  );
  return (
    <div class="keyboard" dir={layout.rtl ? 'rtl' : 'ltr'} style={{ fontFamily: font }} data-testid="keyboard">
      <div class="keyboard-caption">{layout.name} keyboard · keys go into the pane you used last</div>
      {layout.rows.map((row, index) => {
        const keys = row.filter((value) => !SKIP.has(value));
        return keys.length ? (
          <div class="keyboard-row" key={index}>
            {keys.map((value) => key(value))}
          </div>
        ) : null;
      })}
      {matras.length > 0 && <div class="keyboard-row">{matras.map((value) => key(value))}</div>}
      <div class="keyboard-row keyboard-controls" dir="ltr">
        <button type="button" class="key key-wide" tabIndex={-1} onMouseDown={(event) => event.preventDefault()} onClick={() => onKey('\b')}>
          ⌫ Backspace
        </button>
        <button type="button" class="key key-space" tabIndex={-1} onMouseDown={(event) => event.preventDefault()} onClick={() => onKey(' ')}>
          Space
        </button>
        <button type="button" class="key key-wide" tabIndex={-1} onMouseDown={(event) => event.preventDefault()} onClick={() => onKey('\n')}>
          ↵ Enter
        </button>
      </div>
    </div>
  );
}

/** Types `value` into a text area at its caret, keeping its undo history (Backspace as "\b"). */
export function typeInto(area: HTMLTextAreaElement, value: string) {
  area.focus();
  if (value === '\b') {
    if (area.selectionStart === area.selectionEnd && area.selectionStart > 0) {
      // Delete one character, a whole surrogate pair when there is one.
      const before = area.value.slice(0, area.selectionStart);
      const last = Array.from(before).pop() ?? '';
      area.setSelectionRange(area.selectionStart - last.length, area.selectionEnd);
    }
    if (!document.execCommand('delete')) {
      area.setRangeText('', area.selectionStart, area.selectionEnd, 'end');
      area.dispatchEvent(new Event('input', { bubbles: true }));
    }
    return;
  }
  if (!document.execCommand('insertText', false, value)) {
    area.setRangeText(value, area.selectionStart, area.selectionEnd, 'end');
    area.dispatchEvent(new Event('input', { bubbles: true }));
  }
}
