<script setup lang="ts">
import CopyGlyph from "./CopyGlyph.vue";
import { useCopied } from "@/lib/useCopied";

const props = defineProps<{
  label: string;
  /** What is on screen, which may be masked. */
  value: string;
  mono?: boolean;
  /** Omit for rows that cannot be copied. */
  copy?: () => Promise<boolean>;
}>();

const { copied, run } = useCopied();

function onCopy() {
  if (props.copy) void run("row", props.copy);
}
</script>

<template>
  <div class="group flex min-w-0 items-center gap-1 pr-3 transition-colors duration-150" :class="copy ? 'hover:bg-panel-2' : ''">
    <component
      :is="copy ? 'button' : 'div'"
      :type="copy ? 'button' : undefined"
      class="min-w-0 flex-1 px-5 py-3 text-left -outline-offset-2"
      :class="copy ? 'cursor-pointer' : ''"
      :title="copy ? `Copy ${label.toLowerCase()}` : undefined"
      @click="onCopy"
    >
      <span class="block text-xs transition-colors" :class="copied ? 'text-mint' : 'text-zinc-500'">{{ copied ? "Copied" : label }}</span>
      <span class="mt-0.5 block truncate text-[15px] text-zinc-100" :class="mono ? 'font-mono' : ''">{{ value }}</span>
    </component>
    <slot />
    <button v-if="copy" type="button" class="icon-btn" :aria-label="`Copy ${label.toLowerCase()}`" @click="onCopy">
      <CopyGlyph :copied="!!copied" />
    </button>
  </div>
</template>
