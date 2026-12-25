/** The app's commands (src-tauri/src/commands.rs, indic.rs) and events, typed. */
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Settings {
  version: number;
  language: string;
  fontSize: number;
  showKeyboard: boolean;
  theme: 'dark' | 'light' | 'system';
  autosave: boolean;
  learningEnabled: boolean;
  chineseVariant: 'simplified' | 'traditional';
  japaneseMode: 'hiragana' | 'katakana';
  exactLanguages: string[];
  recentLanguages: string[];
  nativeDigits: boolean;
  verticalLayout: boolean;
  modelsDir: string;
  translationDir: string;
  setupSeen: boolean;
  view: 'transliterate' | 'translate';
  translateFrom: string;
  translateTo: string;
  translateServer: string;
  translateModel: string;
  translateContext: string;
  allowRemoteServer: boolean;
  /** Underline misspelled words (Hunspell dictionaries from Setup). */
  spellCheck: boolean;
  /** Check grammar with LanguageTool after a pause in typing (F7 checks at any time). */
  grammarCheck: boolean;
  englishVariant: 'en-GB' | 'en-US';
}

export interface Session {
  version: number;
  language: string;
  exact: boolean;
  roman: string;
  output: string;
  autoOutput: string;
  path: string | null;
  modified: boolean;
  source: string;
  translation: string;
}

export interface AppInfo {
  version: string;
  platform: string;
  repository: string;
  configDir: string;
  dataDir: string;
  modelsDir: string;
  translationDir: string;
  defaultModelsDir: string;
  defaultTranslationDir: string;
}

export type EngineKind = 'neural' | 'pinyin' | 'japanese' | 'rules' | 'keyboard';

export interface Language {
  id: string;
  name: string;
  native: string;
  group: string;
  groupLabel: string;
  keyboard: string;
  engine: EngineKind;
  engineLabel: string;
  exactLabel: string;
  supportsExact: boolean;
  rtl: boolean;
  example: string;
  note: string;
  exactNote: string;
  font: string;
  nativeDigits: boolean;
  /** Downloads that make this language work fully. */
  needs: string[];
}

export interface Options {
  exact: boolean;
  nativeDigits: boolean;
  traditional: boolean;
  katakana: boolean;
}

export interface Span {
  /** UTF-16 ranges in the Roman text and the automatic output. */
  roman: [number, number];
  output: [number, number];
  key: string;
  word: string;
  text: string;
  pending: boolean;
}

export interface RenderResponse {
  auto: string;
  merged: string;
  edit: { start: number; end: number; text: string } | null;
  words: Span[];
  pending: number;
  status: { kind: 'ready' | 'busy' | 'warning'; text: string };
  truncated: boolean;
}

export interface Candidate {
  text: string;
  hint: string;
}

export interface Layout {
  id: string;
  name: string;
  rtl: boolean;
  rows: string[][];
}

export interface ScriptTarget {
  id: string;
  name: string;
  roman: boolean;
}

export interface DocumentFile {
  path: string;
  name: string;
  text: string;
  roman: boolean;
}

export interface Part {
  file: string;
  urls: string[];
  sha256: string;
  size: number;
  archive: 'none' | 'zip' | 'targz';
}

export interface ModelItem {
  id: string;
  kind: 'runtime' | 'xlit' | 'simplified' | 'traditional' | 'japanese' | 'tool' | 'spelling' | 'java' | 'grammar';
  name: string;
  description: string;
  languages: string;
  licence: string;
  homepage: string;
  parts: Part[];
  installedSize: number;
  installed: boolean;
  downloadSize: number;
  folder: string;
  files: string[];
}

export interface ModelsStatus {
  folder: string;
  defaultFolder: string;
  translationFolder: string;
  defaultTranslationFolder: string;
  items: ModelItem[];
}

export interface ModelProgress {
  id: string;
  stage: 'downloading' | 'checking' | 'unpacking' | 'compiling' | 'done' | 'error' | 'cancelled';
  received: number;
  total: number;
  message: string | null;
}

export interface IndicInstalled {
  version: number;
  python: string;
  torch: string;
  gpu: boolean;
  models: string[];
}

export interface IndicStatus {
  supported: boolean;
  gpuChoice: boolean;
  installed: IndicInstalled | null;
  outdated: boolean;
  busy: boolean;
  running: boolean;
  ready: boolean;
  port: number | null;
  missing: string[];
  message: string | null;
  folder: string;
}

export interface IndicSetupEvent {
  kind: 'step' | 'log' | 'progress' | 'done' | 'error' | 'cancelled';
  step: string | null;
  message: string | null;
  done: number;
  total: number;
}

export interface IndicServerEvent {
  ready: boolean;
  port?: number | null;
  missing?: string[];
  message?: string | null;
}

export interface Misspelling {
  /** UTF-16 offsets into the checked text. */
  start: number;
  end: number;
  word: string;
}

export interface GrammarIssue {
  /** UTF-16 offsets into the checked text. */
  start: number;
  end: number;
  message: string;
  shortMessage: string;
  replacements: string[];
  rule: string;
  ruleDescription: string;
  /** misspelling, grammar, style, typographical, uncategorized… */
  issueType: string;
  category: string;
  /** Found by LanguageTool's own spell checker. */
  spelling: boolean;
}

export interface GrammarStatus {
  /** Java and LanguageTool are both downloaded. */
  installed: boolean;
  running: boolean;
  starting: boolean;
  port: number | null;
  message: string | null;
  /** The app's language codes LanguageTool checks. */
  languages: string[];
}

export interface SpellingLanguage {
  /** The app's language code (typed or translated). */
  language: string;
  /** Its dictionary's item id (spell-hi…). */
  id: string;
  name: string;
  installed: boolean;
}

export interface ProofingStatus {
  spelling: SpellingLanguage[];
  grammar: GrammarStatus;
}

/** Errors from commands arrive as strings; this keeps them readable. */
export function errorText(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

export const api = {
  appInfo: () => invoke<AppInfo>('app_info'),
  getSettings: () => invoke<Settings>('get_settings'),
  setSettings: (settings: Settings) => invoke<Settings>('set_settings', { settings }),
  languages: () => invoke<Language[]>('languages'),
  keyboard: (id: string) => invoke<Layout>('keyboard', { id }),
  render: (request: { language: string; roman: string; options: Options; base: string; ours: string }) => invoke<RenderResponse>('render', { request }),
  alternatives: (language: string, options: Options, span: Pick<Span, 'key' | 'word' | 'text'>) =>
    invoke<Candidate[] | null>('alternatives', { language, options, span: { key: span.key, word: span.word, text: span.text } }),
  choose: (language: string, options: Options, span: Pick<Span, 'key' | 'word' | 'text'>, text: string) =>
    invoke<void>('choose', { language, options, span: { key: span.key, word: span.word, text: span.text }, text }),
  forgetLearned: () => invoke<void>('forget_learned'),
  learnedCount: () => invoke<number>('learned_count'),
  scriptTargets: () => invoke<ScriptTarget[]>('script_targets'),
  convertScript: (text: string, target: string) => invoke<string>('convert_script', { text, target }),
  detectScript: (text: string) => invoke<string | null>('detect_script', { text }),
  takeIncoming: () => invoke<string[]>('take_incoming'),
  openDocument: () => invoke<DocumentFile | null>('open_document'),
  readDocument: (path: string) => invoke<DocumentFile>('read_document', { path }),
  saveDocument: (text: string, path: string | null, suggested: string) => invoke<string | null>('save_document', { request: { text, path, suggested } }),
  exportDocx: (text: string, rtl: boolean, font: string, suggested: string) => invoke<string | null>('export_docx', { text, rtl, font, suggested }),
  loadSession: () => invoke<Session | null>('load_session'),
  saveSession: (session: Session) => invoke<void>('save_session', { session }),
  modelsStatus: () => invoke<ModelsStatus>('models_status'),
  modelsInstall: (id: string) => invoke<void>('models_install', { id }),
  modelsCancel: (id: string) => invoke<void>('models_cancel', { id }),
  modelsRemove: (id: string) => invoke<void>('models_remove', { id }),
  modelsImport: () => invoke<{ imported: string[]; rejected: string[] } | null>('models_import'),
  chooseFolder: (kind: 'models' | 'translation') => invoke<string | null>('choose_folder', { kind }),
  resetFolder: (kind: 'models' | 'translation') => invoke<string>('reset_folder', { kind }),
  openFolder: (kind: 'models' | 'translation' | 'data') => invoke<void>('open_folder', { kind }),
  downloadCommands: () => invoke<string>('download_commands'),
  translateRequest: (url: string, body: string) => invoke<string>('translate_request', { url, body }),
  openLink: (url: string) => invoke<void>('open_link', { url }),
  proofingStatus: () => invoke<ProofingStatus>('proofing_status'),
  spellCheck: (language: string, text: string) => invoke<Misspelling[] | null>('spell_check', { language, text }),
  spellSuggest: (language: string, word: string) => invoke<string[]>('spell_suggest', { language, word }),
  spellAdd: (language: string, word: string) => invoke<void>('spell_add', { language, word }),
  grammarCheck: (language: string, text: string) => invoke<GrammarIssue[] | null>('grammar_check', { language, text }),
  grammarStop: () => invoke<void>('grammar_stop'),
  indicStatus: () => invoke<IndicStatus>('indic_status'),
  indicSize: () => invoke<number>('indic_size'),
  indicSetup: (options: { token?: string; gpu: boolean; modelsOnly?: boolean; models?: string[] }) => invoke<void>('indic_setup', { options }),
  indicCancel: () => invoke<void>('indic_cancel'),
  indicStart: () => invoke<void>('indic_start'),
  indicStop: () => invoke<void>('indic_stop'),
  indicRemove: () => invoke<void>('indic_remove'),
};

/** The chat address of the translation server listening on `port`. */
export const indicAddress = (port: number): string => `http://127.0.0.1:${port}/v1/chat/completions`;

export const on = {
  xlit: (handler: () => void): Promise<UnlistenFn> => listen('ut://xlit', () => handler()),
  incoming: (handler: () => void): Promise<UnlistenFn> => listen('ut://incoming', () => handler()),
  models: (handler: (progress: ModelProgress) => void): Promise<UnlistenFn> => listen<ModelProgress>('ut://models', (event) => handler(event.payload)),
  indicSetup: (handler: (event: IndicSetupEvent) => void): Promise<UnlistenFn> => listen<IndicSetupEvent>('ut://indic-setup', (event) => handler(event.payload)),
  indicServer: (handler: (event: IndicServerEvent) => void): Promise<UnlistenFn> => listen<IndicServerEvent>('ut://indic-server', (event) => handler(event.payload)),
};
