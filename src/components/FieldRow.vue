<script setup lang="ts">
import { useI18n } from "vue-i18n";
import CopyGlyph from "./CopyGlyph.vue";
import { useCopied } from "@/lib/useCopied";
import { activeLocale } from "@/lib/i18n";

const props = defineProps<{
  label: string;
  /** What is on screen, which may be masked. */
  value: string;
  mono?: boolean;
  /** Values such as usernames, URLs, passwords and card numbers stay LTR. */
  ltr?: boolean;
  /** Omit for rows that cannot be copied. */
  copy?: () => Promise<boolean>;
}>();

const { t } = useI18n();
const { copied, run } = useCopied();

function onCopy() {
  if (props.copy) void run("row", props.copy);
}

function copyLabel(): string {
  return t("common.copyField", { field: props.label.toLocaleLowerCase(activeLocale()) });
}
</script>

<template>
  <div class="group flex min-w-0 items-center gap-1 pe-3 transition-colors duration-150" :class="copy ? 'hover:bg-panel-2' : ''">
    <component
      :is="copy ? 'button' : 'div'"
      :type="copy ? 'button' : undefined"
      class="min-w-0 flex-1 px-5 py-3 text-start -outline-offset-2"
      :class="copy ? 'cursor-pointer' : ''"
      :title="copy ? copyLabel() : undefined"
      @click="onCopy"
    >
      <span class="block text-xs transition-colors" :class="copied ? 'text-mint' : 'text-zinc-500'">{{ copied ? t("common.copied") : label }}</span>
      <span class="mt-0.5 block truncate text-[15px] text-zinc-100" :class="mono ? 'font-mono' : ''" :dir="ltr ? 'ltr' : 'auto'">{{ value }}</span>
    </component>
    <slot />
    <button v-if="copy" type="button" class="icon-btn" :aria-label="copyLabel()" @click="onCopy">
      <CopyGlyph :copied="!!copied" />
    </button>
  </div>
</template>
