// Clauth browser extension. Holds no passwords: everything is asked of the
// desktop app at the moment of use, and the app decides what a page may have.

const api = globalThis.browser ?? globalThis.chrome;
const HOST = "io.github.raimondarias.clauth";
const view = document.getElementById("view");

/** Builds DOM nodes; text is never parsed as HTML. */
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function show(...nodes) {
  view.replaceChildren(...nodes);
}

const message = (text) => show(el("p", { textContent: text }));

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
  no_host: "Open Clauth, go to Settings and choose “Connect browsers”. Then restart this browser.",
  app_not_running: "Open Clauth on your computer.",
  locked: "Unlock Clauth, then open this again.",
  busy: "Another browser is waiting for approval in Clauth.",
};

function explain(error) {
  message(PROBLEMS[error] ?? "Something went wrong. Try again.");
}

const browserName = () => {
  const agent = navigator.userAgent;
  if (agent.includes("Firefox")) return "Firefox";
  if (agent.includes("Edg/")) return "Edge";
  return navigator.brave ? "Brave" : "Chrome";
};

function offerPairing() {
  const button = el("button", { className: "wide", textContent: "Connect to Clauth" });
  button.addEventListener("click", async () => {
    const reply = await ask("pair", { browser: browserName() });
    if (!reply.ok) return explain(reply.error);
    show(
      el("p", { textContent: "Check that Clauth shows this code, then allow it." }),
      el("span", { className: "code", textContent: reply.code }),
    );
    for (let i = 0; i < 80; i++) {
      await new Promise((resolve) => setTimeout(resolve, 1500));
      const status = await ask("status");
      if (status.paired) return start();
    }
    message("The request expired. Open this again to retry.");
  });
  show(el("p", { textContent: "Allow this browser to fill your passwords." }), button);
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

async function fill(tab, id) {
  const reply = await ask("fill", { url: tab.url, id });
  if (!reply.ok) return explain(reply.error);
  const [{ result }] = await api.scripting.executeScript({
    target: { tabId: tab.id },
    func: fillPage,
    args: [new URL(tab.url).origin, reply.username ?? "", reply.password ?? "", reply.totp ?? ""],
  });
  if (result === "filled" || result === "code") window.close();
  else if (result === "moved") message("The page changed. Open this again.");
  else message("No sign-in fields were found on this page.");
}

async function showCode(tab, id) {
  const reply = await ask("fill", { url: tab.url, id });
  if (!reply.ok || !reply.totp) return explain(reply.error);
  const copy = el("button", { className: "wide", textContent: "Copy code" });
  copy.addEventListener("click", async () => {
    await navigator.clipboard.writeText(reply.totp);
    copy.textContent = "Copied";
  });
  show(el("span", { className: "code", textContent: reply.totp }), copy);
}

async function start() {
  const status = await ask("status");
  if (!status.ok) return explain(status.error);
  if (!status.unlocked) return explain("locked");
  if (!status.paired) return offerPairing();

  const [tab] = await api.tabs.query({ active: true, currentWindow: true });
  if (!tab?.url?.startsWith("http")) return message("Open a website to fill a password.");
  const reply = await ask("find", { url: tab.url });
  if (!reply.ok) return explain(reply.error);
  if (!reply.items.length) return message(`No saved password for ${new URL(tab.url).hostname}.`);

  show(
    ...reply.items.map((item) => {
      const fillButton = el("button", { textContent: "Fill" });
      fillButton.addEventListener("click", () => fill(tab, item.id));
      const row = el(
        "div",
        { className: "item" },
        el("div", {}, el("strong", { textContent: item.title }), el("span", { textContent: item.username ?? "" })),
      );
      if (item.hasTotp) {
        const codeButton = el("button", { className: "quiet", textContent: "2FA" });
        codeButton.addEventListener("click", () => showCode(tab, item.id));
        row.append(codeButton);
      }
      row.append(fillButton);
      return row;
    }),
  );
}

void start();
