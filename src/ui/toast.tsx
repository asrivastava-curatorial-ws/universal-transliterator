/** Short notices at the bottom of the window, and a helper that turns errors into notices. */
import { useEffect, useState } from 'preact/hooks';
import { errorText } from '../api';

export type Tone = 'info' | 'ok' | 'error';

interface Notice {
  id: number;
  text: string;
  tone: Tone;
}

let next = 1;
const listeners = new Set<(notices: Notice[]) => void>();
let notices: Notice[] = [];

function publish() {
  for (const listener of listeners) listener(notices);
}

export function notify(text: string, tone: Tone = 'ok', ms = tone === 'error' ? 7000 : 2600) {
  const id = next++;
  notices = [...notices.slice(-2), { id, text, tone }];
  publish();
  window.setTimeout(() => {
    notices = notices.filter((n) => n.id !== id);
    publish();
  }, ms);
}

/** Runs `work`, showing any error as a notice; resolves to its result or undefined. */
export async function attempt<T>(work: () => Promise<T> | T): Promise<T | undefined> {
  try {
    return await work();
  } catch (error) {
    notify(errorText(error), 'error');
    return undefined;
  }
}

export function Toasts() {
  const [list, setList] = useState<Notice[]>(notices);
  useEffect(() => {
    listeners.add(setList);
    return () => void listeners.delete(setList);
  }, []);
  return (
    <div class="toasts" role="status" aria-live="polite">
      {list.map((n) => (
        <div key={n.id} class={`toast toast-${n.tone}`}>
          {n.text}
        </div>
      ))}
    </div>
  );
}
