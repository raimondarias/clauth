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
</script>

<template>
  <div>
    <label v-if="label" class="mb-1.5 block text-xs font-medium tracking-wide text-zinc-400 uppercase">{{ label }}</label>
    <div class="group relative">
      <input
        v-model="model"
        :type="visible ? 'text' : 'password'"
        :placeholder="placeholder"
        :autocomplete="autocomplete"
        class="w-full rounded-lg border border-line bg-panel-2 px-3 py-2.5 pr-24 font-mono text-sm text-zinc-100 placeholder:font-sans placeholder:text-zinc-600 focus:border-accent focus:outline-none"
      />
      <div class="absolute inset-y-0 right-1.5 flex items-center gap-0.5">
        <button
          v-if="showGenerate"
          type="button"
          class="rounded-md p-1.5 text-zinc-500 transition hover:bg-panel-3 hover:text-zinc-200"
          title="Generate password"
          @click="$emit('generate')"
        >
          <RefreshCw class="h-4 w-4" />
        </button>
        <button
          v-if="showCopy && model"
          type="button"
          class="rounded-md p-1.5 text-zinc-500 transition hover:bg-panel-3 hover:text-zinc-200"
          title="Copy password"
          @click="copyText(model, 'Password copied')"
        >
          <Copy class="h-4 w-4" />
        </button>
        <button
          type="button"
          class="rounded-md p-1.5 text-zinc-500 transition hover:bg-panel-3 hover:text-zinc-200"
          :title="visible ? 'Hide password' : 'Reveal password'"
          @click="visible = !visible"
        >
          <EyeOff v-if="visible" class="h-4 w-4" />
          <Eye v-else class="h-4 w-4" />
        </button>
      </div>
    </div>
    <p v-if="hint" class="mt-1.5 text-xs text-zinc-500">{{ hint }}</p>
  </div>
</template>
