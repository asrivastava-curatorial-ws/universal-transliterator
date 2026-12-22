/** Small text helpers: fonts per script, on-screen keyboard extras, counts and positions. */

/** Font stacks for the families the engine names (bundled fonts first, then each system's own). */
const STACKS: Readonly<Record<string, string>> = {
  'Noto Sans Devanagari': '"Noto Sans Devanagari Variable", "Noto Sans Devanagari", "Nirmala UI", Mangal, sans-serif',
  'Noto Sans Bengali': '"Noto Sans Bengali Variable", "Noto Sans Bengali", "Nirmala UI", Vrinda, sans-serif',
  'Noto Sans Gurmukhi': '"Noto Sans Gurmukhi Variable", "Noto Sans Gurmukhi", "Nirmala UI", Raavi, sans-serif',
  'Noto Sans Gujarati': '"Noto Sans Gujarati Variable", "Noto Sans Gujarati", "Nirmala UI", Shruti, sans-serif',
  'Noto Sans Oriya': '"Noto Sans Oriya Variable", "Noto Sans Oriya", "Nirmala UI", Kalinga, sans-serif',
  'Noto Sans Tamil': '"Noto Sans Tamil Variable", "Noto Sans Tamil", "Nirmala UI", Latha, sans-serif',
  'Noto Sans Telugu': '"Noto Sans Telugu Variable", "Noto Sans Telugu", "Nirmala UI", Gautami, sans-serif',
  'Noto Sans Kannada': '"Noto Sans Kannada Variable", "Noto Sans Kannada", "Nirmala UI", Tunga, sans-serif',
  'Noto Sans Malayalam': '"Noto Sans Malayalam Variable", "Noto Sans Malayalam", "Nirmala UI", Kartika, sans-serif',
  'Noto Sans Sinhala': '"Noto Sans Sinhala Variable", "Noto Sans Sinhala", "Nirmala UI", "Iskoola Pota", sans-serif',
  'Noto Naskh Arabic': '"Noto Naskh Arabic Variable", "Noto Naskh Arabic", "Segoe UI", Tahoma, sans-serif',
  'Noto Nastaliq Urdu': '"Noto Nastaliq Urdu Variable", "Noto Nastaliq Urdu", "Urdu Typesetting", "Noto Naskh Arabic Variable", "Segoe UI", sans-serif',
  'Noto Sans Hebrew': '"Noto Sans Hebrew Variable", "Noto Sans Hebrew", "Segoe UI", Arial, sans-serif',
  'Noto Sans Armenian': '"Noto Sans Armenian Variable", "Noto Sans Armenian", "Segoe UI", sans-serif',
  'Noto Sans Georgian': '"Noto Sans Georgian Variable", "Noto Sans Georgian", "Segoe UI", Sylfaen, sans-serif',
  'Noto Sans Thai': '"Noto Sans Thai Variable", "Noto Sans Thai", "Leelawadee UI", Tahoma, sans-serif',
  'Noto Sans Ethiopic': '"Noto Sans Ethiopic Variable", "Noto Sans Ethiopic", Ebrima, "Nyala", sans-serif',
  'Noto Sans Ol Chiki': '"Noto Sans Ol Chiki Variable", "Noto Sans Ol Chiki", "Nirmala UI", sans-serif',
  'Noto Sans Meetei Mayek': '"Noto Sans Meetei Mayek Variable", "Noto Sans Meetei Mayek", "Nirmala UI", sans-serif',
  'Noto Sans Myanmar': '"Noto Sans Myanmar Variable", "Noto Sans Myanmar", "Myanmar Text", sans-serif',
  'Noto Sans Khmer': '"Noto Sans Khmer Variable", "Noto Sans Khmer", "Khmer UI", "Leelawadee UI", sans-serif',
  'Noto Serif Tibetan': '"Noto Serif Tibetan", "Noto Sans Tibetan", "Microsoft Himalaya", "Jomolhari", serif',
  'Noto Sans CJK SC': '"Noto Sans CJK SC", "Noto Sans SC", "Source Han Sans SC", "Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", sans-serif',
  'Noto Sans CJK TC': '"Noto Sans CJK TC", "Noto Sans TC", "Source Han Sans TC", "Microsoft JhengHei UI", "Microsoft JhengHei", "PingFang TC", sans-serif',
  'Noto Sans CJK JP': '"Noto Sans CJK JP", "Noto Sans JP", "Source Han Sans JP", "Yu Gothic UI", Meiryo, "Hiragino Sans", sans-serif',
  'Noto Sans CJK KR': '"Noto Sans CJK KR", "Noto Sans KR", "Source Han Sans KR", "Malgun Gothic", "Apple SD Gothic Neo", sans-serif',
};

/** Every bundled script font, so text in any script still finds a good font when the pane's own lacks it. */
const BUNDLED =
  '"Noto Sans Devanagari Variable", "Noto Sans Bengali Variable", "Noto Sans Gurmukhi Variable", "Noto Sans Gujarati Variable", "Noto Sans Oriya Variable", "Noto Sans Tamil Variable", ' +
  '"Noto Sans Telugu Variable", "Noto Sans Kannada Variable", "Noto Sans Malayalam Variable", "Noto Sans Sinhala Variable", "Noto Naskh Arabic Variable", "Noto Sans Hebrew Variable", ' +
  '"Noto Sans Armenian Variable", "Noto Sans Georgian Variable", "Noto Sans Thai Variable", "Noto Sans Ethiopic Variable", "Noto Sans Ol Chiki Variable", "Noto Sans Meetei Mayek Variable", ' +
  '"Noto Sans Myanmar Variable", "Noto Sans Khmer Variable", "Nirmala UI", "Noto Sans CJK SC", "Microsoft YaHei UI", "Yu Gothic UI", "Malgun Gothic"';

export const MONO_STACK = `"JetBrains Mono Variable", "JetBrains Mono", ${BUNDLED}, ui-monospace, "Cascadia Mono", Consolas, monospace`;

/** The CSS font stack for an engine font family (JetBrains Mono for Latin, Greek and Cyrillic). */
export function fontStack(family: string): string {
  const own = STACKS[family];
  if (!own) return MONO_STACK;
  // The generic family goes last, after the other bundled scripts.
  const generic = own.endsWith('serif') ? own.slice(own.lastIndexOf(',') + 1).trim() : 'sans-serif';
  return `${own.slice(0, own.lastIndexOf(','))}, ${BUNDLED}, ${generic}`;
}

/** Engine font families by translation language, for the translation panes. */
const TRANSLATION_FONTS: Readonly<Record<string, string>> = {
  hi: 'Noto Sans Devanagari',
  mr: 'Noto Sans Devanagari',
  ne: 'Noto Sans Devanagari',
  sa: 'Noto Sans Devanagari',
  kok: 'Noto Sans Devanagari',
  mai: 'Noto Sans Devanagari',
  brx: 'Noto Sans Devanagari',
  doi: 'Noto Sans Devanagari',
  bn: 'Noto Sans Bengali',
  as: 'Noto Sans Bengali',
  pa: 'Noto Sans Gurmukhi',
  gu: 'Noto Sans Gujarati',
  or: 'Noto Sans Oriya',
  ta: 'Noto Sans Tamil',
  te: 'Noto Sans Telugu',
  kn: 'Noto Sans Kannada',
  ml: 'Noto Sans Malayalam',
  si: 'Noto Sans Sinhala',
  ur: 'Noto Nastaliq Urdu',
  ks: 'Noto Naskh Arabic',
  sd: 'Noto Naskh Arabic',
  ar: 'Noto Naskh Arabic',
  fa: 'Noto Naskh Arabic',
  he: 'Noto Sans Hebrew',
  hy: 'Noto Sans Armenian',
  ka: 'Noto Sans Georgian',
  th: 'Noto Sans Thai',
  am: 'Noto Sans Ethiopic',
  ti: 'Noto Sans Ethiopic',
  sat: 'Noto Sans Ol Chiki',
  mni: 'Noto Sans Meetei Mayek',
  my: 'Noto Sans Myanmar',
  km: 'Noto Sans Khmer',
  bo: 'Noto Serif Tibetan',
  zh: 'Noto Sans CJK SC',
  'zh-hant': 'Noto Sans CJK TC',
  ja: 'Noto Sans CJK JP',
  ko: 'Noto Sans CJK KR',
};

export const translationFont = (code: string): string => fontStack(TRANSLATION_FONTS[code] ?? 'JetBrains Mono');

const RTL_TRANSLATION = new Set(['ar', 'fa', 'ur', 'he', 'sd', 'ks']);
export const isRtlLanguage = (code: string): boolean => RTL_TRANSLATION.has(code);
export const translationFontFamily = (code: string): string => TRANSLATION_FONTS[code] ?? '';

/** The translation language for a typing language (Konkani and traditional Chinese differ). */
export function translationCode(typing: string, traditional: boolean): string {
  if (typing === 'gom') return 'kok';
  if (typing === 'zh') return traditional ? 'zh-hant' : 'zh';
  return typing;
}

// Long lines of Indic text: one row of vowel signs and marks per keyboard.
const MATRAS: Readonly<Record<string, readonly string[]>> = {
  devanagari: ['ा', 'ि', 'ी', 'ु', 'ू', 'ृ', 'े', 'ै', 'ो', 'ौ', 'ं', 'ः', 'ँ', '़', '्', '।', '॥', 'ॐ'],
  bengali: ['া', 'ি', 'ী', 'ু', 'ূ', 'ৃ', 'ে', 'ৈ', 'ো', 'ৌ', 'ং', 'ঃ', 'ঁ', '়', '্', 'ৎ', '।'],
  assamese: ['া', 'ি', 'ী', 'ু', 'ূ', 'ৃ', 'ে', 'ৈ', 'ো', 'ৌ', 'ং', 'ঃ', 'ঁ', '়', '্', 'ৎ', '।'],
  gujarati: ['ા', 'િ', 'ી', 'ુ', 'ૂ', 'ૃ', 'ે', 'ૈ', 'ો', 'ૌ', 'ં', 'ઃ', 'ઁ', '઼', '્', 'ૐ'],
  gurmukhi: ['ਾ', 'ਿ', 'ੀ', 'ੁ', 'ੂ', 'ੇ', 'ੈ', 'ੋ', 'ੌ', 'ਂ', 'ੰ', 'ੱ', '਼', '੍', 'ੴ'],
  odia: ['ା', 'ି', 'ୀ', 'ୁ', 'ୂ', 'ୃ', 'େ', 'ୈ', 'ୋ', 'ୌ', 'ଂ', 'ଃ', 'ଁ', '଼', '୍'],
  tamil: ['ா', 'ி', 'ீ', 'ு', 'ூ', 'ெ', 'ே', 'ை', 'ொ', 'ோ', 'ௌ', 'ஃ', '்'],
  telugu: ['ా', 'ి', 'ీ', 'ు', 'ూ', 'ృ', 'ె', 'ే', 'ై', 'ొ', 'ో', 'ౌ', 'ం', 'ః', 'ఁ', '్'],
  kannada: ['ಾ', 'ಿ', 'ೀ', 'ು', 'ೂ', 'ೃ', 'ೆ', 'ೇ', 'ೈ', 'ೊ', 'ೋ', 'ೌ', 'ಂ', 'ಃ', '಼', '್'],
  malayalam: ['ാ', 'ി', 'ീ', 'ു', 'ൂ', 'ൃ', 'െ', 'േ', 'ൈ', 'ൊ', 'ോ', 'ൌ', 'ം', 'ഃ', '്', 'ൺ', 'ൻ', 'ർ', 'ൽ', 'ൾ'],
  sinhala: ['ා', 'ැ', 'ෑ', 'ි', 'ී', 'ු', 'ූ', 'ෘ', 'ෙ', 'ේ', 'ෛ', 'ො', 'ෝ', 'ෞ', 'ං', 'ඃ', '්'],
  arabic: ['َ', 'ِ', 'ُ', 'ّ', 'ْ', 'ً', 'ٍ', 'ٌ', '،', '؟', '؛'],
  perso_arabic: ['َ', 'ِ', 'ُ', 'ّ', 'ْ', 'ً', 'ٍ', 'ٌ', '،', '؟', '؛'],
  persian: ['َ', 'ِ', 'ُ', 'ّ', 'ْ', 'ً', 'ٍ', 'ٌ', '،', '؟', '؛'],
  hebrew: ['ְ', 'ַ', 'ָ', 'ֶ', 'ֵ', 'ִ', 'ֹ', 'ֻ', 'ּ', '״', '׳'],
};

export const matraKeys = (layout: string): readonly string[] => MATRAS[layout] ?? [];

/** Whether a character is a combining mark (shown on a dotted circle on its key). */
export function isMark(char: string): boolean {
  const code = char.codePointAt(0) ?? 0;
  if (code >= 0x0900 && code <= 0x0dff) {
    const relative = code & 0x7f;
    return (
      relative <= 0x03 ||
      (relative >= 0x3a && relative <= 0x3c) ||
      (relative >= 0x3e && relative <= 0x4d) ||
      (relative >= 0x51 && relative <= 0x57) ||
      relative === 0x62 ||
      relative === 0x63 ||
      code === 0x0a70 ||
      code === 0x0a71
    );
  }
  return (
    (code >= 0x0300 && code <= 0x036f) ||
    (code >= 0x0591 && code <= 0x05bd) ||
    code === 0x05bf ||
    code === 0x05c1 ||
    code === 0x05c2 ||
    code === 0x05c4 ||
    code === 0x05c5 ||
    code === 0x05c7 ||
    (code >= 0x064b && code <= 0x0652) ||
    (code >= 0x1c78 && code <= 0x1c7d)
  );
}

/** A key's label: marks on a dotted circle so they can be seen. */
export const keyLabel = (value: string): string => (Array.from(value).every(isMark) ? `◌${value}` : value);

/** Line and column (both from 1) of a UTF-16 offset. */
export function lineCol(text: string, offset: number): { line: number; col: number } {
  const before = text.slice(0, Math.max(0, Math.min(offset, text.length)));
  const lastBreak = before.lastIndexOf('\n');
  let line = 1;
  for (let i = 0; i < before.length; i++) if (before.charCodeAt(i) === 10) line++;
  return { line, col: Array.from(before.slice(lastBreak + 1)).length + 1 };
}

let segmenter: Intl.Segmenter | null | undefined;

/** Characters as people count them (grapheme clusters), falling back to code points. */
export function charCount(text: string): number {
  if (segmenter === undefined) {
    try {
      segmenter = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : null;
    } catch {
      segmenter = null;
    }
  }
  if (!segmenter || text.length > 200_000) return Array.from(text).length;
  let count = 0;
  for (const _ of segmenter.segment(text)) count++;
  return count;
}

/** Words: runs of non-space characters (CJK text counts each run of characters as one). */
export function wordCount(text: string): number {
  return text.match(/\S+/gu)?.length ?? 0;
}

/** The file name without folders. */
export const baseName = (path: string): string => path.split(/[\\/]/).pop() ?? path;

/** A file name with its extension replaced. */
export function withExtension(name: string, extension: string): string {
  const stem = name.replace(/\.[^./\\]+$/, '') || 'text';
  return `${stem}.${extension}`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes;
  let unit = -1;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}
