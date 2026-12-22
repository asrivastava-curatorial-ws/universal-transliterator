/** The output language: a button that opens a searchable list grouped by region, recent ones first. */
import { Fragment } from 'preact';
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import type { Language } from '../api';
import { fontStack } from '../lib/text';
import { Icon } from '../ui/icons';

const matches = (language: Language, query: string) => {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return [language.id, language.name, language.native, language.groupLabel].some((field) => field.toLowerCase().includes(q));
};

export function LanguagePicker({
  languages,
  current,
  recent,
  onPick,
  openSignal,
  installedFor,
}: {
  languages: readonly Language[];
  current: Language | undefined;
  recent: readonly string[];
  onPick: (id: string) => void;
  /** Changes when Ctrl+L asks the list to open. */
  openSignal: number;
  /** Whether a language's downloads are in place (shown as a small note when not). */
  installedFor: (language: Language) => boolean;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (openSignal) setOpen(true);
  }, [openSignal]);

  useEffect(() => {
    if (!open) return;
    setQuery('');
    setActive(0);
    window.setTimeout(() => search.current?.focus(), 0);
    const away = (event: MouseEvent) => {
      if (box.current && !box.current.contains(event.target as Node)) setOpen(false);
    };
    window.addEventListener('mousedown', away);
    return () => window.removeEventListener('mousedown', away);
  }, [open]);

  const list = useMemo(() => {
    const found = languages.filter((language) => matches(language, query));
    if (query.trim()) return found;
    const recents = recent.map((id) => found.find((language) => language.id === id)).filter((language): language is Language => !!language && language.id !== current?.id);
    return [...recents.slice(0, 5), ...found];
  }, [languages, query, recent, current?.id]);

  const recentCount = query.trim() ? 0 : recent.filter((id) => id !== current?.id && languages.some((language) => language.id === id)).slice(0, 5).length;

  const pick = (id: string) => {
    setOpen(false);
    onPick(id);
  };

  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      setActive((index) => Math.min(list.length - 1, index + 1));
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      setActive((index) => Math.max(0, index - 1));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const language = list[active];
      if (language) pick(language.id);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
    }
  };

  useEffect(() => {
    box.current?.querySelector('.lang-option.is-active')?.scrollIntoView({ block: 'nearest' });
  }, [active, open]);

  let lastGroup = '';
  return (
    <div class="lang-picker" ref={box}>
      <button
        type="button"
        class="lang-button"
        aria-haspopup="listbox"
        aria-expanded={open}
        title="Choose the output language (Ctrl+L)"
        onClick={() => setOpen(!open)}
        data-testid="language-button"
      >
        <span class="lang-native" style={{ fontFamily: current ? fontStack(current.font) : undefined }}>
          {current?.native ?? '…'}
        </span>
        <span class="lang-name">{current?.name}</span>
        <Icon name="down" size={14} />
      </button>
      {open && (
        <div class="lang-popover" role="dialog" aria-label="Languages">
          <input
            ref={search}
            class="input lang-search"
            placeholder="Search 42 languages…"
            value={query}
            onInput={(event) => {
              setQuery(event.currentTarget.value);
              setActive(0);
            }}
            onKeyDown={onKey}
            aria-label="Search languages"
            data-testid="language-search"
          />
          <ul class="lang-list" role="listbox">
            {list.map((language, index) => {
              const group = index < recentCount ? 'Recent' : language.groupLabel;
              const header = group !== lastGroup;
              lastGroup = group;
              return (
                <Fragment key={`${language.id}-${index}`}>
                  {header && (
                    <li class="lang-group" role="presentation">
                      {group}
                    </li>
                  )}
                  <li
                    role="option"
                    aria-selected={language.id === current?.id}
                    class={`lang-option${index === active ? ' is-active' : ''}${language.id === current?.id ? ' is-current' : ''}`}
                    onMouseEnter={() => setActive(index)}
                    onClick={() => pick(language.id)}
                    data-testid={`language-${language.id}`}
                  >
                    <span class="lang-option-native" style={{ fontFamily: fontStack(language.font) }} dir={language.rtl ? 'rtl' : 'ltr'}>
                      {language.native}
                    </span>
                    <span class="lang-option-name">{language.name}</span>
                    <span class="lang-option-engine">
                      {installedFor(language) ? language.engineLabel.split(' · ')[0] : 'needs setup'}
                    </span>
                  </li>
                </Fragment>
              );
            })}
            {list.length === 0 && <li class="lang-empty">No language matches “{query}”.</li>}
          </ul>
        </div>
      )}
    </div>
  );
}
