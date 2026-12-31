<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Check, Trash2 } from "lucide-vue-next";
import ConfirmDialog from "./ConfirmDialog.vue";
import Modal from "./Modal.vue";
import { useVaultStore } from "@/stores/vault";
import { DEFAULT_ICON, defaultColor, GROUP_COLORS, GROUP_ICONS, groupColor, groupIcon } from "@/lib/groups";

const props = defineProps<{
  /** Name of the group to edit, or null for a new one. */
  name: string | null;
}>();

const emit = defineEmits<{ cancel: []; saved: [name: string]; deleted: [] }>();
const vault = useVaultStore();
const { t } = useI18n();

const existing = vault.groups.find((g) => g.name === props.name);
const name = ref(existing?.name ?? "");
/** Null until picked: a new group follows the color derived from its name. */
const picked = ref<string | null>(existing ? existing.color || defaultColor(existing.name) : null);
const color = computed(() => picked.value ?? defaultColor(name.value));
const icon = ref(existing?.icon || DEFAULT_ICON);
const saving = ref(false);
const error = ref("");
const confirmDiscard = ref(false);
const confirmDelete = ref(false);
watch(name, () => (error.value = ""));

function requestClose() {
  if (saving.value) return;
  const dirty = existing
    ? name.value !== existing.name || color.value !== (existing.color || defaultColor(existing.name)) || icon.value !== (existing.icon || DEFAULT_ICON)
    : !!name.value || picked.value !== null || icon.value !== DEFAULT_ICON;
  if (dirty) confirmDiscard.value = true;
  else emit("cancel");
}

async function save() {
  if (saving.value) return;
  error.value = "";
  saving.value = true;
  try {
    const group = { name: name.value, color: color.value, icon: icon.value };
    const saved = props.name === null ? await vault.createGroup(group) : await vault.updateGroup(props.name, group);
    emit("saved", saved);
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    saving.value = false;
  }
}

async function remove() {
  confirmDelete.value = false;
  if (props.name === null) return;
  saving.value = true;
  try {
    await vault.deleteGroup(props.name);
    emit("deleted");
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <Modal :title="props.name === null ? t('groupEditor.titleNew') : t('groupEditor.titleEdit')" :busy="saving" @close="requestClose">
    <form class="flex min-h-0 flex-col" @submit.prevent="save">
      <div class="min-h-0 flex-1 space-y-4 overflow-y-auto px-5 pt-2 pb-5 sm:px-6">
        <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

        <div class="flex items-center gap-3 rounded-2xl bg-panel-2 px-4 py-3 shadow-surface" aria-hidden="true">
          <span
            class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl transition-colors duration-150"
            :style="{ color: groupColor(color), background: `${groupColor(color)}26` }"
          >
            <component :is="groupIcon(icon)" class="h-5 w-5" />
          </span>
          <span class="min-w-0 flex-1 truncate text-[15px] font-semibold text-zinc-50" dir="auto">{{ name.trim() || t("groupEditor.titleNew") }}</span>
        </div>

        <div>
          <label class="field-label" for="group-name">{{ t("editor.name") }}</label>
          <input id="group-name" v-model="name" class="field" :placeholder="t('groupEditor.placeholder')" autocomplete="off" maxlength="40" dir="auto" />
        </div>

        <div role="group" :aria-label="t('groupEditor.color')">
          <span class="field-label">{{ t("groupEditor.color") }}</span>
          <div class="grid grid-cols-8 justify-items-center gap-1">
            <button
              v-for="(hex, key) in GROUP_COLORS"
              :key="key"
              type="button"
              class="flex h-8 w-8 cursor-pointer items-center justify-center rounded-full text-zinc-950 transition-transform duration-150 ease-soft active:scale-90"
              :style="{ background: hex }"
              :aria-label="t(`groupColors.${key}`)"
              :aria-pressed="color === key"
              @click="picked = String(key)"
            >
              <Check v-if="color === key" class="h-4 w-4" />
            </button>
          </div>
        </div>

        <div role="group" :aria-label="t('groupEditor.icon')">
          <span class="field-label">{{ t("groupEditor.icon") }}</span>
          <div class="grid grid-cols-8 justify-items-center gap-1">
            <button
              v-for="(component, key) in GROUP_ICONS"
              :key="key"
              type="button"
              class="icon-btn"
              :class="icon === key ? 'bg-panel-3' : ''"
              :style="icon === key ? { color: groupColor(color) } : undefined"
              :aria-label="t(`groupIcons.${key}`)"
              :aria-pressed="icon === key"
              @click="icon = String(key)"
            >
              <component :is="component" class="h-4.5 w-4.5" />
            </button>
          </div>
        </div>
      </div>

      <div class="flex items-center gap-2 border-t border-line px-5 py-4 sm:px-6">
        <button v-if="props.name !== null" type="button" class="btn btn-danger-ghost -ms-2" :disabled="saving" @click="confirmDelete = true">
          <Trash2 class="h-4 w-4" /> {{ t("common.delete") }}
        </button>
        <button type="button" class="btn btn-ghost ms-auto" @click="requestClose">{{ t("common.cancel") }}</button>
        <button type="submit" class="btn btn-primary min-w-24" :disabled="saving">
          {{ saving ? t("common.saving") : t("common.save") }}
        </button>
      </div>
    </form>
  </Modal>

  <ConfirmDialog
    v-if="confirmDiscard"
    :title="t('editor.discardTitle')"
    :message="t('editor.discardMessage')"
    :confirm-label="t('common.discard')"
    @confirm="emit('cancel')"
    @cancel="confirmDiscard = false"
  />
  <ConfirmDialog
    v-if="confirmDelete"
    :title="t('groupEditor.deleteTitle', { name: props.name })"
    :message="t('groupEditor.deleteMessage')"
    :confirm-label="t('groupEditor.deleteConfirm')"
    @confirm="remove"
    @cancel="confirmDelete = false"
  />
</template>
