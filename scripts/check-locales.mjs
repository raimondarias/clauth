import fs from "node:fs";
import path from "node:path";

const dir = path.resolve(process.cwd(), "src/locales");
const reference = "en";
const localeFiles = {
  en: "en.json",
  es: "es.json",
  "zh-CN": "zh-CN.json",
  hi: "hi.json",
  ar: "ar.json",
  "pt-BR": "pt-BR.json",
  fr: "fr.json",
  ru: "ru.json",
  de: "de.json",
  ja: "ja.json",
  ko: "ko.json",
  it: "it.json",
};

// Number of pipe-separated plural forms per locale, matching the CLDR
// categories used in src/lib/i18n.ts.
const pluralForms = {
  en: 2,
  es: 2,
  "zh-CN": 1,
  hi: 2,
  ar: 6,
  "pt-BR": 2,
  fr: 2,
  ru: 4,
  de: 2,
  ja: 1,
  ko: 1,
  it: 2,
};

function flatten(value, prefix = "", out = {}) {
  for (const [key, item] of Object.entries(value)) {
    const full = prefix ? `${prefix}.${key}` : key;
    if (item && typeof item === "object" && !Array.isArray(item)) flatten(item, full, out);
    else out[full] = item;
  }
  return out;
}

function placeholders(value) {
  return new Set([...String(value).matchAll(/\{([A-Za-z0-9_]+)\}/g)].map((m) => m[1]));
}

function splitForms(value) {
  return String(value).split(" | ");
}

const errors = [];
const parsed = {};

for (const [locale, file] of Object.entries(localeFiles)) {
  const full = path.join(dir, file);
  if (!fs.existsSync(full)) {
    errors.push(`${locale}: missing locale file ${file}`);
    continue;
  }
  try {
    const flat = flatten(JSON.parse(fs.readFileSync(full, "utf8")));
    parsed[locale] = flat;
    for (const [key, value] of Object.entries(flat)) {
      if (typeof value !== "string" || value.trim() === "") {
        errors.push(`${locale}: ${key} must be a non-empty string`);
      }
    }
  } catch (e) {
    errors.push(`${locale}: invalid JSON (${e.message})`);
  }
}

const en = parsed[reference];
if (!en) {
  console.error("Locale check failed: English reference file is unreadable.");
  process.exit(1);
}

for (const [locale, flat] of Object.entries(parsed)) {
  if (locale === reference) continue;
  for (const key of Object.keys(en)) {
    if (!(key in flat)) errors.push(`${locale}: missing key ${key}`);
  }
  for (const key of Object.keys(flat)) {
    if (!(key in en)) errors.push(`${locale}: unexpected key ${key}`);
  }
  for (const [key, enValue] of Object.entries(en)) {
    if (!(key in flat)) continue;
    const value = flat[key];
    const expected = placeholders(enValue);
    const actual = placeholders(value);
    for (const name of expected) {
      if (!actual.has(name)) errors.push(`${locale}: ${key} is missing placeholder {${name}}`);
    }
    for (const name of actual) {
      if (!expected.has(name)) errors.push(`${locale}: ${key} has unexpected placeholder {${name}}`);
    }
    const enForms = splitForms(enValue);
    if (enForms.length > 1) {
      const forms = splitForms(value);
      const required = pluralForms[locale];
      if (forms.length !== required) {
        errors.push(`${locale}: ${key} has ${forms.length} plural form(s), expected ${required}`);
      }
    }
  }
}

// The browser extension ships its own, smaller set.
const extensionDir = path.resolve(process.cwd(), "extension/locales");
const readExtension = (file) => flatten(JSON.parse(fs.readFileSync(path.join(extensionDir, file), "utf8")));
const extensionKeys = Object.keys(readExtension("en.json"));
for (const locale of Object.keys(localeFiles)) {
  let flat;
  try {
    flat = readExtension(`${locale}.json`);
  } catch (e) {
    errors.push(`extension ${locale}: unreadable (${e.message})`);
    continue;
  }
  for (const key of extensionKeys) {
    if (!flat[key]) errors.push(`extension ${locale}: missing key ${key}`);
  }
  for (const key of Object.keys(flat)) {
    if (!extensionKeys.includes(key)) errors.push(`extension ${locale}: unexpected key ${key}`);
  }
}

if (errors.length) {
  console.error(`Locale check failed (${errors.length} problem(s)):`);
  for (const error of errors.slice(0, 200)) console.error(`  - ${error}`);
  if (errors.length > 200) console.error(`  … and ${errors.length - 200} more`);
  process.exit(1);
}

console.log(`Locale check passed: ${Object.keys(parsed).length} locales, ${Object.keys(en).length} keys.`);
