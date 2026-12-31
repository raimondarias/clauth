import { onBeforeUnmount, watch, type Ref } from "vue";

interface DialogEntry {
  container: HTMLElement;
  opener: HTMLElement | null;
  onEscape?: () => void;
}

/** Open dialogs, topmost last. Only the top one reacts to the keyboard. */
const stack: DialogEntry[] = [];

const FOCUSABLE =
  'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';
const FIELDS = 'input:not([type="checkbox"]):not([type="hidden"]):not([type="file"]), textarea, select';

export function isDialogOpen(): boolean {
  return stack.length > 0;
}

function focusables(container: HTMLElement): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.getClientRects().length > 0);
}

function onKeydown(e: KeyboardEvent) {
  const top = stack[stack.length - 1];
  if (!top) return;
  if (e.key === "Escape") {
    e.preventDefault();
    if (!e.repeat && !e.isComposing) top.onEscape?.();
    return;
  }
  if (e.key !== "Tab") return;
  const list = focusables(top.container);
  const active = document.activeElement as HTMLElement | null;
  const index = active ? list.indexOf(active) : -1;
  const edge = e.shiftKey ? index <= 0 : index === -1 || index === list.length - 1;
  if (!edge) return;
  e.preventDefault();
  (e.shiftKey ? list[list.length - 1] : list[0])?.focus();
}

/**
 * Dialog behaviour for the element behind `container`: focuses the first
 * field, traps Tab, handles Escape (only if `onEscape` is given) and returns
 * focus to the opener on close.
 */
export function useDialog(container: Ref<HTMLElement | null>, options: { onEscape?: () => void } = {}) {
  let entry: DialogEntry | null = null;

  function close() {
    if (!entry) return;
    const index = stack.indexOf(entry);
    const above = stack[index + 1];
    stack.splice(index, 1);
    if (above) {
      // A dialog opened from this one must return focus past it.
      if (above.opener && entry.container.contains(above.opener)) above.opener = entry.opener;
    } else if (entry.opener?.isConnected) {
      entry.opener.focus();
    }
    entry = null;
    if (stack.length === 0) document.removeEventListener("keydown", onKeydown, true);
  }

  watch(
    container,
    (el) => {
      close();
      if (!el) return;
      entry = { container: el, opener: document.activeElement as HTMLElement | null, onEscape: options.onEscape };
      if (stack.length === 0) document.addEventListener("keydown", onKeydown, true);
      stack.push(entry);
      (el.querySelector<HTMLElement>(FIELDS) ?? focusables(el)[0])?.focus();
    },
    { flush: "post" },
  );

  onBeforeUnmount(close);
}
