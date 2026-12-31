import { defineStore } from "pinia";
import { ref } from "vue";
import type { ItemKind, VaultItem } from "@/lib/types";

export interface EditorRequest {
  item: VaultItem | null;
  kind?: ItemKind;
  prefillPassword?: string;
  prefillTitle?: string;
  key: number;
}

export const useUiStore = defineStore("ui", () => {
  const query = ref("");
  /** Sidebar filter: "all" | "favorites" | "trash" | "folder:<name>" | "tag:<name>" */
  const filter = ref("all");
  const editor = ref<EditorRequest | null>(null);
  const importOpen = ref(false);
  const searchInputEl = ref<HTMLInputElement | null>(null);

  function openEditor(req: Omit<EditorRequest, "key">) {
    editor.value = { ...req, key: Date.now() };
  }

  function closeEditor() {
    editor.value = null;
  }

  function focusSearch() {
    searchInputEl.value?.focus();
    searchInputEl.value?.select();
  }

  /** Forgets everything tied to the unlocked session. */
  function reset() {
    query.value = "";
    filter.value = "all";
    editor.value = null;
    importOpen.value = false;
  }

  return { reset, query, filter, editor, importOpen, searchInputEl, openEditor, closeEditor, focusSearch };
});
