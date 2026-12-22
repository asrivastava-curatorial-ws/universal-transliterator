/**
 * Languages, subtitles and chat replies for the translator.
 * From Benchtop (lib/dubbing.ts, MIT, by the same author), trimmed to what
 * translation needs.
 */

export interface Line {
  readonly start: number;
  readonly end: number;
  readonly text: string;
  /** The translation, edited by hand or filled by a translator. */
  readonly translation: string;
}

export interface Language {
  readonly code: string;
  readonly name: string;
  /** ISO 639-2 code, for audio and subtitle track labels. */
  readonly iso3: string;
  /** FLORES-200 code (language and script), as IndicTrans2 names languages. */
  readonly flores: string;
}

/** The languages offered as targets: India's scheduled languages first, then widely used others. */
export const LANGUAGES: readonly Language[] = [
  { code: 'en', name: 'English', iso3: 'eng', flores: 'eng_Latn' },
  { code: 'hi', name: 'Hindi', iso3: 'hin', flores: 'hin_Deva' },
  { code: 'kn', name: 'Kannada', iso3: 'kan', flores: 'kan_Knda' },
  { code: 'ta', name: 'Tamil', iso3: 'tam', flores: 'tam_Taml' },
  { code: 'te', name: 'Telugu', iso3: 'tel', flores: 'tel_Telu' },
  { code: 'ml', name: 'Malayalam', iso3: 'mal', flores: 'mal_Mlym' },
  { code: 'bn', name: 'Bengali', iso3: 'ben', flores: 'ben_Beng' },
  { code: 'mr', name: 'Marathi', iso3: 'mar', flores: 'mar_Deva' },
  { code: 'gu', name: 'Gujarati', iso3: 'guj', flores: 'guj_Gujr' },
  { code: 'pa', name: 'Punjabi', iso3: 'pan', flores: 'pan_Guru' },
  { code: 'or', name: 'Odia', iso3: 'ori', flores: 'ory_Orya' },
  { code: 'as', name: 'Assamese', iso3: 'asm', flores: 'asm_Beng' },
  { code: 'ur', name: 'Urdu', iso3: 'urd', flores: 'urd_Arab' },
  { code: 'ne', name: 'Nepali', iso3: 'nep', flores: 'npi_Deva' },
  { code: 'sa', name: 'Sanskrit', iso3: 'san', flores: 'san_Deva' },
  { code: 'kok', name: 'Konkani', iso3: 'kok', flores: 'gom_Deva' },
  { code: 'mai', name: 'Maithili', iso3: 'mai', flores: 'mai_Deva' },
  { code: 'fr', name: 'French', iso3: 'fre', flores: 'fra_Latn' },
  { code: 'de', name: 'German', iso3: 'ger', flores: 'deu_Latn' },
  { code: 'es', name: 'Spanish', iso3: 'spa', flores: 'spa_Latn' },
  { code: 'ja', name: 'Japanese', iso3: 'jpn', flores: 'jpn_Jpan' },
  { code: 'zh', name: 'Chinese', iso3: 'chi', flores: 'zho_Hans' },
  { code: 'ar', name: 'Arabic', iso3: 'ara', flores: 'arb_Arab' },
  { code: 'ru', name: 'Russian', iso3: 'rus', flores: 'rus_Cyrl' },
];

export const languageOf = (code: string): Language => LANGUAGES.find((l) => l.code === code) ?? { code, name: code, iso3: 'und', flores: '' };

/* ------------------------------------------------------------- subtitles -- */

const stamp = (seconds: number, sep: string) => {
  const ms = Math.max(0, Math.round(seconds * 1000));
  const h = Math.floor(ms / 3_600_000);
  const m = Math.floor((ms % 3_600_000) / 60_000);
  const s = Math.floor((ms % 60_000) / 1000);
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}${sep}${String(ms % 1000).padStart(3, '0')}`;
};

export function toSrt(lines: readonly Line[], which: 'text' | 'translation'): string {
  return `${lines
    .filter((l) => l[which].trim())
    .map((l, i) => `${i + 1}\n${stamp(l.start, ',')} --> ${stamp(l.end, ',')}\n${l[which].trim()}\n`)
    .join('\n')}`;
}

export function toVtt(lines: readonly Line[], which: 'text' | 'translation'): string {
  return `WEBVTT\n\n${lines
    .filter((l) => l[which].trim())
    .map((l) => `${stamp(l.start, '.')} --> ${stamp(l.end, '.')}\n${l[which].trim()}\n`)
    .join('\n')}`;
}

/** Reads SRT or WebVTT into lines (the text goes in `text`). */
export function parseSubtitles(source: string): Line[] {
  const time = (t: string) => {
    const m = /(?:(\d+):)?(\d{1,2}):(\d{2})[,.](\d{1,3})/.exec(t);
    if (!m) return Number.NaN;
    return Number(m[1] ?? 0) * 3600 + Number(m[2]) * 60 + Number(m[3]) + Number((m[4] ?? '0').padEnd(3, '0')) / 1000;
  };
  const lines: Line[] = [];
  for (const block of source.replace(/\r/g, '').split(/\n{2,}/)) {
    const rows = block.split('\n').filter((r) => r.trim() !== '');
    const at = rows.findIndex((r) => r.includes('-->'));
    if (at < 0) continue;
    const [a, b] = (rows[at] as string).split('-->');
    const start = time(a ?? '');
    const end = time(b ?? '');
    const text = rows
      .slice(at + 1)
      .join(' ')
      .replace(/<[^>]+>/g, '')
      .trim();
    if (Number.isFinite(start) && Number.isFinite(end) && text) lines.push({ start, end, text, translation: '' });
  }
  return lines;
}

/* ------------------------------------------------------------ chat reply -- */

/** The translated lines in a chat reply, or null when the reply is not a JSON array of `count` strings. */
export function parseChatReply(body: string, count: number): string[] | null {
  let content = body;
  try {
    const json = JSON.parse(body) as { choices?: { message?: { content?: string } }[]; message?: { content?: string } };
    content = json.choices?.[0]?.message?.content ?? json.message?.content ?? body;
  } catch {
    // A bare reply.
  }
  const text = content.replace(/^[\s\S]*?(\[)/, '$1').replace(/\][^\]]*$/, ']');
  try {
    const list = JSON.parse(text) as unknown;
    if (Array.isArray(list) && list.length === count && list.every((x) => typeof x === 'string')) return list as string[];
  } catch {
    return null;
  }
  return null;
}
