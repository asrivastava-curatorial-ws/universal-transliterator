/** Find and replace in a text pane: matches are highlighted behind the text. */
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { Icon } from '../ui/icons';
import type { Mark } from './Editor';

export interface FindState {
  marks: Mark[];
}

/** Offsets of every match of `query` in `text`. */
export function findAll(text: string, query: string, matchCase: boolean): [number, number][] {
  if (!query) return [];
  const haystack = matchCase ? text : text.toLocaleLowerCase();
  const needle = matchCase ? query : query.toLocaleLowerCase();
  // Lower-casing can change lengths (rarely); then fall back to exact matching.
  const same = haystack.length === text.length && needle.length === query.length;
  const h = same ? haystack : text;
  const n = same ? needle : query;
  const out: [number, number][] = [];
  let at = h.indexOf(n);
  while (at >= 0 && out.length < 10_000) {
    out.push([at, at + n.length]);
    at = h.indexOf(n, at + Math.max(1, n.length));
  }
  return out;
}

export function FindBar({
  text,
  replaceMode,
  focusSignal,
  onMarks,
  onReplace,
  onClose,
  onReveal,
  readOnly,
}: {
  text: string;
  replaceMode: boolean;
  focusSignal: number;
  onMarks: (marks: Mark[]) => void;
  /** Replaces [start, end) with `value` (one edit). */
  onReplace: (edits: { start: number; end: number; value: string }[]) => void;
  onClose: () => void;
  onReveal: () => void;
  readOnly?: boolean;
}) {
  const [query, setQuery] = useState('');
  const [replacement, setReplacement] = useState('');
  const [matchCase, setMatchCase] = useState(false);
  const [index, setIndex] = useState(0);
  const [showReplace, setShowReplace] = useState(replaceMode);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => setShowReplace((shown) => shown || replaceMode), [replaceMode, focusSignal]);
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, [focusSignal]);

  const found = useMemo(() => findAll(text, query, matchCase), [text, query, matchCase]);
  const current = found.length ? Math.min(index, found.length - 1) : -1;

  useEffect(() => {
    onMarks(found.map(([start, end], i) => ({ start, end, kind: i === current ? 'current' : 'match' })));
    if (current >= 0) window.requestAnimationFrame(onReveal);
  }, [found, current]);
  useEffect(() => () => onMarks([]), []);

  const step = (by: number) => {
    if (!found.length) return;
    setIndex((i) => (Math.min(i, found.length - 1) + by + found.length) % found.length);
  };

  const replaceOne = () => {
    const match = found[current];
    if (!match) return;
    onReplace([{ start: match[0], end: match[1], value: replacement }]);
  };
  const replaceAll = () => {
    if (!found.length) return;
    onReplace([...found].reverse().map(([start, end]) => ({ start, end, value: replacement })));
  };

  return (
    <div class="findbar" data-testid="findbar">
      <div class="findbar-row">
        <button type="button" class="icon-button" title={showReplace ? 'Hide replace' : 'Show replace (Ctrl+H)'} aria-label="Toggle replace" onClick={() => setShowReplace(!showReplace)}>
          <Icon name={showReplace ? 'down' : 'right'} size={14} />
        </button>
        <input
          ref={input}
          class="input findbar-input"
          placeholder="Find"
          value={query}
          onInput={(event) => {
            setQuery(event.currentTarget.value);
            setIndex(0);
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter' || event.key === 'F3') {
              event.preventDefault();
              step(event.shiftKey ? -1 : 1);
            } else if (event.key === 'Escape') {
              event.preventDefault();
              onClose();
            }
          }}
          aria-label="Find"
          data-testid="find-input"
        />
        <span class="findbar-count">{query ? (found.length ? `${current + 1} of ${found.length}` : 'No matches') : ''}</span>
        <label class="findbar-case" title="Match case">
          <input type="checkbox" checked={matchCase} onChange={(event) => setMatchCase(event.currentTarget.checked)} /> Aa
        </label>
        <button type="button" class="icon-button" title="Previous (Shift+F3)" aria-label="Previous match" onClick={() => step(-1)} disabled={!found.length}>
          <Icon name="up" size={14} />
        </button>
        <button type="button" class="icon-button" title="Next (F3)" aria-label="Next match" onClick={() => step(1)} disabled={!found.length}>
          <Icon name="down" size={14} />
        </button>
        <button type="button" class="icon-button" title="Close (Esc)" aria-label="Close find" onClick={onClose}>
          <Icon name="close" size={14} />
        </button>
      </div>
      {showReplace && (
        <div class="findbar-row">
          <span class="findbar-spacer" />
          <input
            class="input findbar-input"
            placeholder="Replace with"
            value={replacement}
            onInput={(event) => setReplacement(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                event.preventDefault();
                if (event.ctrlKey || event.metaKey) replaceAll();
                else replaceOne();
              } else if (event.key === 'Escape') {
                event.preventDefault();
                onClose();
              }
            }}
            aria-label="Replace with"
            data-testid="replace-input"
          />
          <button type="button" class="button button-small" onClick={replaceOne} disabled={!found.length || readOnly}>
            Replace
          </button>
          <button type="button" class="button button-small" onClick={replaceAll} disabled={!found.length || readOnly} title="Ctrl+Enter">
            All
          </button>
        </div>
      )}
    </div>
  );
}
