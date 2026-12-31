// Clauth browser extension. Holds no passwords: everything is asked of the
// desktop app at the moment of use, and the app decides what a page may have.

const api = globalThis.browser ?? globalThis.chrome;
const HOST = "io.github.raimondarias.clauth";
/** Lowest app protocol with search, copy and saving. */
const PROTOCOL = 2;
const LANGUAGES = {
  en: "English",
  es: "Español",
  "pt-BR": "Português (Brasil)",
  fr: "Français",
  de: "Deutsch",
  it: "Italiano",
  ru: "Русский",
  "zh-CN": "简体中文",
  ja: "日本語",
  ko: "한국어",
  hi: "हिन्दी",
  ar: "العربية",
};
const DEFAULTS = {
  language: "",
  theme: "system",
  clearAfter: 45,
  generator: {
    length: 20,
    include_uppercase: true,
    include_lowercase: true,
    include_digits: true,
    include_symbols: true,
    exclude_ambiguous: false,
  },
};

const view = document.getElementById("view");
const nav = document.getElementById("nav");
const lockButton = document.getElementById("lock");
const openButton = document.getElementById("open");
const toastBox = document.getElementById("toast");

let prefs = DEFAULTS;
let words = {};
let tab = null;
let page = null; // the active tab's URL, only if it is a web page
let fullAccess = false;
let current = "site";

const t = (key) => words[key] ?? key;

/** Builds DOM nodes; text is never parsed as HTML. */
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function button(label, onClick, className = "") {
  const node = el("button", { type: "button", className, textContent: label });
  node.addEventListener("click", onClick);
  return node;
}

const ICONS = {
  lock: "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3",
  open: "M14 5h5v5M19 5l-8 8M17 14v5H5V7h5",
  user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0",
  key: "M9 18a5 5 0 1 1 4.6-7H22v4h-3v3h-4v-3h-1.4A5 5 0 0 1 9 18zM8 13h.01",
  code: "M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6zM9 12l2 2 4-4",
};

function icon(name) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

function iconButton(name, label, onClick) {
  const node = el("button", { type: "button", className: "icon", title: label }, icon(name));
  node.setAttribute("aria-label", label);
  node.addEventListener("click", onClick);
  return node;
}

function show(...nodes) {
  view.replaceChildren(...nodes);
}

const note = (text) => el("p", { textContent: text });

let toastTimer;
function toast(text) {
  toastBox.textContent = text;
  toastBox.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (toastBox.hidden = true), 1800);
}

/** A random secret that identifies this browser once the user allows it. */
async function getToken() {
  const stored = await api.storage.local.get("token");
  if (stored.token) return stored.token;
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  const token = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  await api.storage.local.set({ token });
  return token;
}

async function ask(type, extra = {}) {
  try {
    return await api.runtime.sendNativeMessage(HOST, { type, token: await getToken(), ...extra });
  } catch {
    return { ok: false, error: "no_host" };
  }
}

const PROBLEMS = {
  no_host: "noHost",
  app_not_running: "appNotRunning",
  locked: "locked",
  busy: "busy",
  full_access_off: "fullAccessOff",
};

const problem = (error) => t(PROBLEMS[error] ?? "error");

/** Replaces the whole popup with a message the user has to act on. */
function block(text, ...extra) {
  nav.hidden = true;
  lockButton.hidden = true;
  show(note(text), ...extra);
}

async function savePrefs(change) {
  prefs = { ...prefs, ...change };
  await api.storage.local.set({ prefs });
}

async function loadWords() {
  const wanted = prefs.language || api.i18n.getUILanguage();
  const code =
    Object.keys(LANGUAGES).find((k) => k.toLowerCase() === wanted.toLowerCase()) ??
    Object.keys(LANGUAGES).find((k) => k.split("-")[0] === wanted.split("-")[0]) ??
    "en";
  words = await (await fetch(`locales/${code}.json`)).json();
  document.documentElement.lang = code;
  document.documentElement.dir = code === "ar" ? "rtl" : "ltr";
}

function applyTheme() {
  document.documentElement.dataset.theme = prefs.theme;
}

const browserName = () => {
  const agent = navigator.userAgent;
  if (agent.includes("Firefox")) return "Firefox";
  if (agent.includes("Edg/")) return "Edge";
  return navigator.brave ? "Brave" : "Chrome";
};

function offerPairing() {
  const connect = button(t("connect"), async () => {
    const reply = await ask("pair", { browser: browserName() });
    if (!reply.ok) return block(problem(reply.error));
    block(t("checkCode"), el("span", { className: "code", textContent: reply.code }));
    for (let i = 0; i < 80; i++) {
      await new Promise((resolve) => setTimeout(resolve, 1500));
      const status = await ask("status");
      if (status.paired) return start();
    }
    block(t("expired"));
  }, "wide");
  block(t("allowPrompt"), connect);
}

/**
 * Runs inside the page. Must be self-contained: the browser serialises it.
 * Refuses if the tab moved to another origin after the app approved it.
 */
function fillPage(origin, username, password, code) {
  if (location.origin !== origin) return "moved";
  const usable = (input) => input.getClientRects().length > 0 && !input.disabled && !input.readOnly;
  const inputs = [...document.querySelectorAll("input")].filter(usable);
  const set = (input, value) => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    input.focus();
    setter.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  };
  const hint = (input) => `${input.autocomplete} ${input.name} ${input.id}`.toLowerCase();

  const otp = inputs.find((i) => /one-time-code|otp|totp|2fa|mfa/.test(hint(i)) && i.type !== "password");
  if (code && otp) {
    set(otp, code);
    return "code";
  }

  const passwordInput = inputs.find((i) => i.type === "password" && i.autocomplete !== "new-password");
  const textual = inputs.filter((i) => ["text", "email", "tel"].includes(i.type));
  let userInput;
  if (passwordInput) {
    const scope = passwordInput.form;
    userInput = textual
      .filter((i) => (!scope || i.form === scope) && i.compareDocumentPosition(passwordInput) & Node.DOCUMENT_POSITION_FOLLOWING)
      .pop();
  } else {
    // Two-step sign-in pages ask for the username first.
    userInput = textual.find((i) => i.type === "email" || /username|email|login|identifier/.test(hint(i)));
  }

  if (userInput && username) set(userInput, username);
  if (passwordInput && password) set(passwordInput, password);
  return passwordInput || userInput ? "filled" : "nothing";
}

async function fill(id) {
  const reply = await ask("fill", { url: tab.url, id });
  if (!reply.ok) return toast(problem(reply.error));
  let result;
  try {
    [{ result }] = await api.scripting.executeScript({
      target: { tabId: tab.id },
      func: fillPage,
      args: [new URL(tab.url).origin, reply.username ?? "", reply.password ?? "", reply.totp ?? ""],
    });
  } catch {
    // Some pages, such as the extension stores, refuse scripts.
    result = "nothing";
  }
  if (result === "filled" || result === "code") window.close();
  else toast(t(result === "moved" ? "pageChanged" : "noFields"));
}

/** The app puts the value on the clipboard and clears it later. */
async function copy(id, field) {
  const reply = await ask("copy", { id, field, url: page, clear_after: prefs.clearAfter });
  toast(reply.ok ? t("copied") : problem(reply.error));
}

function row(item, canFill) {
  const actions = el("div", { className: "actions" });
  if (item.username) actions.append(iconButton("user", t("copyUser"), () => copy(item.id, "username")));
  if (item.hasPassword !== false) actions.append(iconButton("key", t("copyPassword"), () => copy(item.id, "password")));
  if (item.hasTotp) actions.append(iconButton("code", t("copyCode"), () => copy(item.id, "totp")));
  if (canFill) actions.append(button(t("fill"), () => fill(item.id), "small"));
  return el(
    "div",
    { className: "item" },
    el("span", { className: "avatar", textContent: [...item.title][0]?.toUpperCase() ?? "?" }),
    el(
      "div",
      { className: "names" },
      el("strong", { textContent: item.title }),
      el("span", { textContent: item.username ?? "" }),
    ),
    actions,
  );
}

async function siteView() {
  if (!page) return show(note(t("noSite")));
  const reply = await ask("find", { url: page });
  if (current !== "site") return;
  if (!reply.ok) return show(note(problem(reply.error)));
  const add = button(t("newLogin"), newLoginView, "wide quiet");
  if (!reply.items.length) return show(note(t("noLogin")), add);
  show(...reply.items.map((item) => row(item, true)), add);
}

async function generate() {
  const reply = await ask("generate", { options: prefs.generator });
  return reply.ok ? reply.password : "";
}

function field(label, input) {
  return el("label", { className: "field" }, el("span", { textContent: label }), input);
}

function newLoginView() {
  const url = new URL(page);
  const title = el("input", { value: url.hostname.replace(/^www\./, ""), maxLength: 120 });
  const username = el("input", { autocomplete: "off", maxLength: 500 });
  const password = el("input", { type: "password", autocomplete: "new-password", maxLength: 1000, required: true });
  const suggest = button(t("generate"), async () => {
    password.value = await generate();
    password.type = "text";
  }, "small quiet");
  const form = el(
    "form",
    {},
    el("h2", { textContent: t("newLogin") }),
    field(t("title"), title),
    field(t("username"), username),
    field(t("password"), password),
    suggest,
    el("div", { className: "buttons" }, button(t("cancel"), siteView, "quiet"), el("button", { textContent: t("save") })),
  );
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    const reply = await ask("save", {
      url: page,
      title: title.value,
      username: username.value,
      password: password.value,
    });
    if (!reply.ok) return toast(problem(reply.error));
    toast(t("saved"));
    await siteView();
  });
  show(form);
  username.focus();
}

function searchView() {
  if (!fullAccess) return show(note(t("fullAccessOff")));
  const input = el("input", { type: "search", placeholder: t("searchPlaceholder") });
  input.setAttribute("aria-label", t("searchPlaceholder"));
  const list = el("div", { className: "list" });
  let latest = 0;
  let timer;
  const run = async () => {
    const mine = ++latest;
    const reply = await ask("search", { query: input.value });
    if (mine !== latest) return;
    if (!reply.ok) return list.replaceChildren(note(problem(reply.error)));
    if (!reply.items.length) return list.replaceChildren(note(t("noResults")));
    list.replaceChildren(...reply.items.map((item) => row(item, false)));
  };
  input.addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(run, 150);
  });
  show(input, list);
  input.focus();
  void run();
}

function generatorView() {
  const output = el("output", { className: "secret" });
  let latest = 0;
  const run = async () => {
    const mine = ++latest;
    const value = await generate();
    if (mine === latest) output.textContent = value;
  };
  const change = async (key, value) => {
    await savePrefs({ generator: { ...prefs.generator, [key]: value } });
    await run();
  };

  const lengthText = el("strong", { textContent: String(prefs.generator.length) });
  const length = el("input", { type: "range", min: 8, max: 64, value: prefs.generator.length });
  length.setAttribute("aria-label", t("length"));
  length.addEventListener("input", () => {
    lengthText.textContent = length.value;
    void change("length", Number(length.value));
  });

  const toggle = (label, key) => {
    const box = el("input", { type: "checkbox", checked: prefs.generator[key] });
    box.addEventListener("change", () => change(key, box.checked));
    return el("label", { className: "check" }, el("span", { textContent: label }), box);
  };

  show(
    output,
    el(
      "div",
      { className: "buttons" },
      button(t("generate"), run, "quiet"),
      button(t("copy"), async () => {
        await navigator.clipboard.writeText(output.textContent);
        toast(t("copied"));
      }),
    ),
    el("label", { className: "check" }, el("span", { textContent: t("length") }), lengthText),
    length,
    toggle(t("uppercase"), "include_uppercase"),
    toggle(t("lowercase"), "include_lowercase"),
    toggle(t("digits"), "include_digits"),
    toggle(t("symbols"), "include_symbols"),
    toggle(t("noAmbiguous"), "exclude_ambiguous"),
  );
  void run();
}

function choice(label, value, options, onChange) {
  const select = el(
    "select",
    {},
    ...options.map(([id, text]) => el("option", { value: id, textContent: text })),
  );
  select.value = value;
  select.addEventListener("change", () => onChange(select.value));
  return field(label, select);
}

function settingsView() {
  const disconnect = button(t("disconnect"), () => {
    show(
      note(t("disconnectConfirm")),
      el(
        "div",
        { className: "buttons" },
        button(t("cancel"), settingsView, "quiet"),
        button(t("confirm"), async () => {
          const reply = await ask("unpair");
          if (!reply.ok) return toast(problem(reply.error));
          await api.storage.local.remove("token");
          await start();
        }, "danger"),
      ),
    );
  }, "wide danger");

  show(
    choice(t("language"), prefs.language, [["", t("system")], ...Object.entries(LANGUAGES)], async (language) => {
      await savePrefs({ language });
      await loadWords();
      labelChrome();
      settingsView();
    }),
    choice(t("theme"), prefs.theme, [["system", t("system")], ["dark", t("dark")], ["light", t("light")]], async (theme) => {
      await savePrefs({ theme });
      applyTheme();
    }),
    choice(t("clearAfter"), String(prefs.clearAfter), [["30", "30 s"], ["45", "45 s"], ["60", "60 s"], ["120", "120 s"]], (seconds) =>
      savePrefs({ clearAfter: Number(seconds) }),
    ),
    disconnect,
    el("p", { className: "version", textContent: `Clauth ${api.runtime.getManifest().version}` }),
  );
}

const VIEWS = { site: siteView, search: searchView, generator: generatorView, settings: settingsView };

function go(name) {
  current = name;
  for (const node of nav.children) node.setAttribute("aria-selected", String(node.dataset.view === name));
  void VIEWS[name]();
}

function labelChrome() {
  for (const node of nav.children) node.textContent = t(node.dataset.view);
  for (const [node, key] of [[lockButton, "lock"], [openButton, "open"]]) {
    node.title = t(key);
    node.setAttribute("aria-label", t(key));
  }
}

async function start() {
  const status = await ask("status");
  if (!status.ok) return block(problem(status.error));
  openButton.hidden = false;
  if ((status.version ?? 1) < PROTOCOL) return block(t("updateApp"));
  if (!status.unlocked) return block(t("locked"));
  if (!status.paired) return offerPairing();

  fullAccess = status.fullAccess;
  [tab] = await api.tabs.query({ active: true, currentWindow: true });
  page = /^https?:/.test(tab?.url ?? "") ? tab.url : null;
  nav.hidden = false;
  lockButton.hidden = false;
  // Without a web page there is nothing to fill, so start at the search.
  go(page || !fullAccess ? "site" : "search");
}

async function init() {
  const stored = await api.storage.local.get("prefs");
  prefs = { ...DEFAULTS, ...stored.prefs, generator: { ...DEFAULTS.generator, ...stored.prefs?.generator } };
  applyTheme();
  await loadWords();
  labelChrome();

  lockButton.append(icon("lock"));
  openButton.append(icon("open"));
  lockButton.addEventListener("click", async () => {
    await ask("lock");
    await start();
  });
  openButton.addEventListener("click", async () => {
    await ask("open");
    window.close();
  });
  for (const node of nav.children) node.addEventListener("click", () => go(node.dataset.view));
  await start();
}

void init();
