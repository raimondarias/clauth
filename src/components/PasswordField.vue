<script setup lang="ts">
import { ref } from "vue";
import { Eye, EyeOff, Copy, RefreshCw } from "lucide-vue-next";
import { copyText } from "@/lib/clipboard";

const model = defineModel<string>({ default: "" });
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
      class="flex items-center gap-0.5 rounded-lg border border-line bg-panel-2 pr-1.5 pl-3 transition-[border-color,box-shadow] duration-150 ease-out hover:border-line-2 focus-within:border-accent/65 focus-within:shadow-[0_0_0_3px_rgba(110,107,242,0.22)]"
    >
      <input
        v-model="model"
        :type="visible ? 'text' : 'password'"
        :placeholder="placeholder"
        :autocomplete="autocomplete"
        class="min-w-0 flex-1 bg-transparent py-2.5 font-mono text-sm text-zinc-100 outline-none placeholder:font-sans placeholder:text-zinc-600"
        @keydown="checkCapsLock"
        @keyup="checkCapsLock"
        @mousedown="checkCapsLock"
        @blur="capsLock = false"
      />
      <button v-if="showGenerate" type="button" class="icon-btn shrink-0" title="Generate" @click="$emit('generate')">
        <RefreshCw class="h-4 w-4" />
      </button>
      <button v-if="showCopy && model" type="button" class="icon-btn shrink-0" title="Copy" @click="copyText(model, 'Copied')">
        <Copy class="h-4 w-4" />
      </button>
      <button type="button" class="icon-btn shrink-0" :title="visible ? 'Hide' : 'Show'" @click="visible = !visible">
        <EyeOff v-if="visible" class="h-4 w-4" />
        <Eye v-else class="h-4 w-4" />
      </button>
    </div>
    <p v-if="capsLock" class="mt-1.5 text-xs text-amber2" role="status">Caps Lock is on.</p>
    <p v-if="hint" class="field-hint">{{ hint }}</p>
  </div>
</template>
