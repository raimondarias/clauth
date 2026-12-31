import { onBeforeUnmount, onMounted } from "vue";
import { useVaultStore } from "@/stores/vault";
import { useUiStore } from "@/stores/ui";
import { isDialogOpen } from "@/lib/useDialog";
import { isMobile } from "@/lib/api";

export const isMac = /Mac|iPhone|iPad/.test(navigator.platform);

export function modShortcut(key: string): string {
  return isMac ? `⌘${key}` : `Ctrl+${key}`;
}

export const SHORTCUTS = [
  { keys: modShortcut("N"), labelKey: "shortcuts.newPassword" },
  { keys: modShortcut("L"), labelKey: "shortcuts.lockVault" },
  { keys: modShortcut("K"), labelKey: "shortcuts.search" },
  { keys: modShortcut("P"), labelKey: "shortcuts.quickSearch" },
  ...(isMobile ? [] : [{ keys: isMac ? "⌘⇧Space" : "Ctrl+Shift+Space", labelKey: "shortcuts.quickSearchAnywhere" }]),
  { keys: "↑ / ↓", labelKey: "shortcuts.moveList" },
  { keys: "Enter", labelKey: "shortcuts.copySelected" },
];

interface ListActions {
  move: (delta: 1 | -1) => void;
  copyPassword: () => void;
}

let listActions: ListActions | null = null;

/** Lets the vault list receive the arrow and Enter shortcuts while mounted. */
export function useVaultListShortcuts(actions: ListActions) {
  onMounted(() => (listActions = actions));
  onBeforeUnmount(() => (listActions = null));
}

function focusSearch() {
  // There is a desktop and a mobile search box; only one is visible.
  const input = [...document.querySelectorAll<HTMLInputElement>('input[type="search"]')].find(
    (el) => el.getClientRects().length > 0,
  );
  input?.focus();
  input?.select();
}

/** Installs the global keyboard shortcuts for the unlocked app. */
export function useShortcuts() {
  const vault = useVaultStore();
  const ui = useUiStore();

  function onKeydown(e: KeyboardEvent) {
    // Handled even over a dialog, so the webview never opens its print sheet.
    if (vault.unlocked && (isMac ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "p") {
      e.preventDefault();
      if (!e.repeat) ui.openQuickSearch();
      return;
    }
    if (!vault.unlocked || isDialogOpen() || e.defaultPrevented || e.altKey || e.shiftKey) return;
    const target = e.target as HTMLElement;

    if (isMac ? e.metaKey : e.ctrlKey) {
      const actions: Record<string, () => void> = {
        n: () => ui.openEditor({ item: null, kind: "login" }),
        l: () => void vault.lock(),
        k: focusSearch,
      };
      const action = actions[e.key.toLowerCase()];
      if (!action) return;
      e.preventDefault();
      if (!e.repeat) action();
      return;
    }
    if (e.ctrlKey || e.metaKey || !listActions) return;

    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      if (target.closest('input:not([type="search"]), textarea, select, [role="menu"]')) return;
      e.preventDefault();
      listActions.move(e.key === "ArrowDown" ? 1 : -1);
    } else if (e.key === "Enter" && !e.repeat) {
      if (target.closest("input, textarea, select, button, a")) return;
      e.preventDefault();
      listActions.copyPassword();
    }
  }

  onMounted(() => window.addEventListener("keydown", onKeydown));
  onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
}
