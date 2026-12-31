<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { Eye, EyeOff, Copy, RefreshCw } from "lucide-vue-next";
import { copyText } from "@/lib/clipboard";

const model = defineModel<string>({ default: "" });
const { t } = useI18n();
withDefaults(
  defineProps<{
    label?: string;
    placeholder?: string;
    autocomplete?: string;
    showGenerate?: boolean;
    showCopy?: boolean;
    hint?: string;
  }>(),
  { label: undefined, placeholder: "", autocomplete: "off", showGenerate: false, showCopy: false, hint: undefined },
);
defineEmits<{ generate: [] }>();

const visible = ref(false);
defineExpose({ reveal: () => (visible.value = true) });
const capsLock = ref(false);

function checkCapsLock(e: KeyboardEvent | MouseEvent) {
  // Autofill can dispatch plain events without modifier information.
  if (typeof e.getModifierState === "function") capsLock.value = e.getModifierState("CapsLock");
}
</script>

<template>
  <div>
    <label v-if="label" class="field-label">{{ label }}</label>
    <div
      class="flex items-center gap-0.5 rounded-xl border border-line bg-panel-2 pe-1.5 ps-3.5 transition-colors duration-150 ease-soft hover:border-line-2 has-[input:focus]:border-accent"
    >
      <input
        v-model="model"
        dir="ltr"
        :type="visible ? 'text' : 'password'"
        :placeholder="placeholder"
        :autocomplete="autocomplete"
        class="min-w-0 flex-1 bg-transparent py-3 font-mono text-[15px] text-zinc-50 outline-none placeholder:font-sans placeholder:text-zinc-600"
        @keydown="checkCapsLock"
        @keyup="checkCapsLock"
        @mousedown="checkCapsLock"
        @blur="capsLock = false"
      />
      <button v-if="showGenerate" type="button" class="icon-btn shrink-0" :title="t('common.generate')" :aria-label="t('common.generate')" @click="$emit('generate')">
        <RefreshCw class="h-4 w-4" />
      </button>
      <button v-if="showCopy && model" type="button" class="icon-btn shrink-0" :title="t('common.copy')" :aria-label="t('common.copy')" @click="copyText(model, t('copy.copied'))">
        <Copy class="h-4 w-4" />
      </button>
      <button type="button" class="icon-btn shrink-0" :title="visible ? t('common.hide') : t('common.show')" :aria-label="visible ? t('common.hide') : t('common.show')" @click="visible = !visible">
        <EyeOff v-if="visible" class="h-4 w-4" />
        <Eye v-else class="h-4 w-4" />
      </button>
    </div>
    <p v-if="capsLock" class="mt-1.5 text-xs text-amber2" role="status">{{ t("passwordField.capsLock") }}</p>
    <p v-if="hint" class="field-hint">{{ hint }}</p>
  </div>
</template>
