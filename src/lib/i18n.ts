import { createI18n } from "vue-i18n";
import en from "@/locales/en.json";
import es from "@/locales/es.json";
import zhCN from "@/locales/zh-CN.json";
import hi from "@/locales/hi.json";
import ar from "@/locales/ar.json";
import ptBR from "@/locales/pt-BR.json";
import fr from "@/locales/fr.json";
import ru from "@/locales/ru.json";
import de from "@/locales/de.json";
import ja from "@/locales/ja.json";
import ko from "@/locales/ko.json";
import it from "@/locales/it.json";

export type LanguageCode =
  | "en"
  | "es"
  | "zh-CN"
  | "hi"
  | "ar"
  | "pt-BR"
  | "fr"
  | "ru"
  | "de"
  | "ja"
  | "ko"
  | "it";

export interface LanguageOption {
  code: LanguageCode;
  /** Endonym shown in the picker in every locale. */
  nativeName: string;
  /** Flag file name under flag-icons/flags/4x3. */
  flag: string;
}

export const LANGUAGES: LanguageOption[] = [
  { code: "en", nativeName: "English", flag: "gb" },
  { code: "es", nativeName: "Español", flag: "es" },
  { code: "zh-CN", nativeName: "简体中文", flag: "cn" },
  { code: "hi", nativeName: "हिन्दी", flag: "in" },
  { code: "ar", nativeName: "العربية", flag: "sa" },
  { code: "pt-BR", nativeName: "Português (Brasil)", flag: "br" },
  { code: "fr", nativeName: "Français", flag: "fr" },
  { code: "ru", nativeName: "Русский", flag: "ru" },
  { code: "de", nativeName: "Deutsch", flag: "de" },
  { code: "ja", nativeName: "日本語", flag: "jp" },
  { code: "ko", nativeName: "한국어", flag: "kr" },
  { code: "it", nativeName: "Italiano", flag: "it" },
];

export function languageOption(code: string): LanguageOption {
  return LANGUAGES.find((l) => l.code === code) ?? LANGUAGES[0];
}

/** Plural categories in the order they appear in locale messages. */
const PLURAL_CATEGORIES: Record<LanguageCode, string[]> = {
  en: ["one", "other"],
  es: ["one", "other"],
  "zh-CN": ["other"],
  hi: ["one", "other"],
  ar: ["zero", "one", "two", "few", "many", "other"],
  "pt-BR": ["one", "other"],
  fr: ["one", "other"],
  ru: ["one", "few", "many", "other"],
  de: ["one", "other"],
  ja: ["other"],
  ko: ["other"],
  it: ["one", "other"],
};

function pluralRule(locale: LanguageCode) {
  const categories = PLURAL_CATEGORIES[locale];
  const rules = new Intl.PluralRules(locale);
  return (choice: number, choicesLength: number): number => {
    const index = categories.indexOf(rules.select(choice));
    const clamped = index < 0 ? Math.max(categories.length - 1, 0) : index;
    return Math.min(clamped, Math.max(choicesLength - 1, 0));
  };
}

const pluralRules = Object.fromEntries(
  (Object.keys(PLURAL_CATEGORIES) as LanguageCode[]).map((code) => [code, pluralRule(code)]),
);

export const i18n = createI18n({
  legacy: false,
  globalInjection: true,
  locale: "en",
  fallbackLocale: "en",
  messages: { en, es, "zh-CN": zhCN, hi, ar, "pt-BR": ptBR, fr, ru, de, ja, ko, it },
  pluralRules,
});

function isSupported(code: string): code is LanguageCode {
  return LANGUAGES.some((l) => l.code.toLowerCase() === code.toLowerCase());
}

/** Resolves "auto" (or an unavailable code) using the browser's language preferences. */
export function resolveLocale(setting: string): LanguageCode {
  if (setting && setting !== "auto" && isSupported(setting)) {
    return LANGUAGES.find((l) => l.code.toLowerCase() === setting.toLowerCase())!.code;
  }
  const candidates =
    typeof navigator !== "undefined"
      ? [...(navigator.languages ?? []), navigator.language].filter(Boolean)
      : [];
  for (const raw of candidates) {
    const tag = raw.toLowerCase();
    const exact = LANGUAGES.find((l) => l.code.toLowerCase() === tag);
    if (exact) return exact.code;
    const base = tag.split(/[-_]/)[0];
    if (base === "zh") return "zh-CN";
    if (base === "pt") return "pt-BR";
    const byBase = LANGUAGES.find((l) => l.code.toLowerCase().split("-")[0] === base);
    if (byBase) return byBase.code;
  }
  return "en";
}

export function activeLocale(): LanguageCode {
  return i18n.global.locale.value as LanguageCode;
}

/** Applies the locale to vue-i18n and to the document (lang, dir, title). */
export function applyLocale(setting: string): LanguageCode {
  const locale = resolveLocale(setting);
  i18n.global.locale.value = locale;
  if (typeof document !== "undefined") {
    const html = document.documentElement;
    html.lang = locale;
    html.dir = locale === "ar" ? "rtl" : "ltr";
    document.title = translate("app.title");
  }
  return locale;
}

/** Translation helper for stores and plain TypeScript modules. */
export function translate(
  key: string,
  named?: Record<string, unknown>,
  plural?: number,
): string {
  const t = i18n.global.t as unknown as (
    key: string,
    named?: Record<string, unknown>,
    plural?: number,
  ) => string;
  if (plural !== undefined) return t(key, named ?? {}, plural);
  if (named) return t(key, named);
  return t(key);
}

export function formatDate(
  unixSeconds: number,
  options: Intl.DateTimeFormatOptions = { year: "numeric", month: "short", day: "numeric" },
): string {
  return new Intl.DateTimeFormat(activeLocale(), options).format(new Date(unixSeconds * 1000));
}

export function formatDateTime(unixSeconds: number): string {
  return formatDate(unixSeconds, { dateStyle: "medium", timeStyle: "short" });
}

export function formatDateTimeString(value: string): string {
  return new Intl.DateTimeFormat(activeLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(value));
}

export function formatNumber(value: number): string {
  return new Intl.NumberFormat(activeLocale()).format(value);
}

export function formatPercent(ratio: number): string {
  return new Intl.NumberFormat(activeLocale(), { style: "percent", maximumFractionDigits: 0 }).format(ratio);
}
