import { defineStore } from "pinia";
import { ref } from "vue";
import type { ItemKind, VaultItem } from "@/lib/types";
import { useVaultStore } from "@/stores/vault";

export interface EditorRequest {
  item: VaultItem | null;
  kind?: ItemKind;
  prefillPassword?: string;
  prefillTitle?: string;
  key: number;
}

export interface GroupEditorRequest {
  /** Group to edit, or null for a new one. */
  name: string | null;
  onSaved?: (name: string) => void;
}

export const useUiStore = defineStore("ui", () => {
  const query = ref("");
  /** Sidebar filter: "all" | "favorites" | "trash" | "group:<name>" | "tag:<name>" */
  const filter = ref("all");
  const editor = ref<EditorRequest | null>(null);
  const importOpen = ref(false);
  const quickSearchOpen = ref(false);
  /** Group chip selected on the 2FA codes view; empty means all. */
  const codesGroup = ref("");
  const groupEditor = ref<GroupEditorRequest | null>(null);

  function openGroupEditor(req: GroupEditorRequest) {
    groupEditor.value = req;
  }

  function closeGroupEditor() {
    groupEditor.value = null;
  }

  /** Keeps the active filters on a renamed group; an empty name clears them. */
  function renameGroup(from: string, to: string) {
    if (filter.value === `group:${from}`) filter.value = to ? `group:${to}` : "all";
    if (codesGroup.value === from) codesGroup.value = to;
  }

  /** Does nothing unless the vault is open and nothing more urgent is on screen. */
  function openQuickSearch() {
    const vault = useVaultStore();
    if (!vault.unlocked || vault.needsNewPassword || vault.pairRequest || vault.recoveryCode) return;
    quickSearchOpen.value = true;
  }

  function openEditor(req: Omit<EditorRequest, "key">) {
    editor.value = { ...req, key: Date.now() };
  }

  function closeEditor() {
    editor.value = null;
  }

  /** Forgets everything tied to the unlocked session. */
  function reset() {
    query.value = "";
    filter.value = "all";
    editor.value = null;
    importOpen.value = false;
    quickSearchOpen.value = false;
    codesGroup.value = "";
    groupEditor.value = null;
  }

  return {
    reset,
    query,
    filter,
    editor,
    importOpen,
    quickSearchOpen,
    openQuickSearch,
    codesGroup,
    groupEditor,
    openEditor,
    closeEditor,
    openGroupEditor,
    closeGroupEditor,
    renameGroup,
  };
});
