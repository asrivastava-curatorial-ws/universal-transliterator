/**
 * A plain text area with highlights drawn behind it: the word whose
 * alternatives are shown, and find matches.  The highlights are a copy of the
 * text laid out exactly like the text area (same font, padding and width),
 * scrolled with it, with transparent text and coloured marks.
 */
import type { Ref } from 'preact';
import { useLayoutEffect, useRef } from 'preact/hooks';

export interface Mark {
  /** UTF-16 offsets into the text. */
  start: number;
  end: number;
  kind: 'word' | 'match' | 'current';
}

export interface EditorProps {
  value: string;
  onInput: (value: string) => void;
  marks?: readonly Mark[];
  font: string;
  fontSize: number;
  dir?: 'ltr' | 'rtl' | 'auto';
  lang?: string;
  readOnly?: boolean;
  placeholder?: string;
  label: string;
  textareaRef?: Ref<HTMLTextAreaElement>;
  onCaret?: () => void;
  onFocus?: () => void;
  onKeyDown?: (event: KeyboardEvent) => void;
  testId?: string;
  spellcheck?: boolean;
  lineHeight?: number;
}

/** The segments of `text` with marks (sorted, overlaps dropped). */
function segments(text: string, marks: readonly Mark[]) {
  const sorted = [...marks].filter((m) => m.end > m.start && m.start < text.length).sort((a, b) => a.start - b.start);
  const out: { text: string; kind: Mark['kind'] | null }[] = [];
  let at = 0;
  for (const mark of sorted) {
    if (mark.start < at) continue;
    if (mark.start > at) out.push({ text: text.slice(at, mark.start), kind: null });
    const end = Math.min(mark.end, text.length);
    out.push({ text: text.slice(mark.start, end), kind: mark.kind });
    at = end;
  }
  if (at < text.length) out.push({ text: text.slice(at), kind: null });
  return out;
}

export function Editor(props: EditorProps) {
  const own = useRef<HTMLTextAreaElement>(null);
  const backdrop = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const marks = props.marks ?? [];

  const setRef = (element: HTMLTextAreaElement | null) => {
    own.current = element;
    const ref = props.textareaRef;
    if (typeof ref === 'function') ref(element);
    else if (ref) ref.current = element;
  };

  const sync = () => {
    const area = own.current;
    const back = backdrop.current;
    const content = inner.current;
    if (!area || !back || !content) return;
    back.style.width = `${area.clientWidth}px`;
    back.style.height = `${area.clientHeight}px`;
    content.style.transform = `translate(${-area.scrollLeft}px, ${-area.scrollTop}px)`;
  };

  useLayoutEffect(sync);
  useLayoutEffect(() => {
    const area = own.current;
    if (!area || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(sync);
    observer.observe(area);
    return () => observer.disconnect();
  }, []);

  const style = {
    fontFamily: props.font,
    fontSize: `${props.fontSize}px`,
    lineHeight: String(props.lineHeight ?? 1.6),
  };

  return (
    <div class={`editor${props.readOnly ? ' is-readonly' : ''}`}>
      <div class="editor-backdrop" ref={backdrop} aria-hidden="true" dir={props.dir} style={style}>
        <div class="editor-backdrop-text" ref={inner}>
          {marks.length > 0 &&
            segments(props.value, marks).map((segment, index) =>
              segment.kind ? (
                <mark key={index} class={`mark-${segment.kind}`} data-mark={segment.kind}>
                  {segment.text}
                </mark>
              ) : (
                segment.text
              ),
            )}
          {'\n\u200b'}
        </div>
      </div>
      <textarea
        ref={setRef}
        class="editor-input"
        value={props.value}
        dir={props.dir}
        lang={props.lang}
        style={style}
        readOnly={props.readOnly}
        placeholder={props.placeholder}
        aria-label={props.label}
        spellcheck={props.spellcheck ?? false}
        autocomplete="off"
        autocapitalize="off"
        data-testid={props.testId}
        onInput={(event) => props.onInput(event.currentTarget.value)}
        onScroll={sync}
        onSelect={() => props.onCaret?.()}
        onKeyUp={() => props.onCaret?.()}
        onMouseUp={() => props.onCaret?.()}
        onFocus={() => {
          props.onFocus?.();
          props.onCaret?.();
        }}
        onKeyDown={(event) => props.onKeyDown?.(event)}
      />
    </div>
  );
}

/** Scrolls a text area so that the mark of `kind` drawn behind it is in view. */
export function revealMark(area: HTMLTextAreaElement | null, kind: Mark['kind'] = 'current') {
  const mark = area?.parentElement?.querySelector<HTMLElement>(`.editor-backdrop mark[data-mark="${kind}"]`);
  if (!area || !mark) return;
  const top = mark.offsetTop;
  const bottom = top + mark.offsetHeight;
  if (top < area.scrollTop + 8 || bottom > area.scrollTop + area.clientHeight - 8) {
    area.scrollTop = Math.max(0, top - area.clientHeight / 3);
  }
}
