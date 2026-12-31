<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { useDialog } from "@/lib/useDialog";

defineProps<{ title: string; message: string; confirmLabel: string }>();
const emit = defineEmits<{ confirm: []; cancel: [] }>();

const { t } = useI18n();
const dialog = ref<HTMLElement | null>(null);
useDialog(dialog, { onEscape: () => emit("cancel") });
</script>

<template>
  <div class="overlay anim-fade z-[60]" @click.self="emit('cancel')">
    <div
      ref="dialog"
      class="anim-pop sheet w-full max-w-sm p-6"
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-title"
      aria-describedby="confirm-message"
    >
      <h2 id="confirm-title" class="text-base font-semibold break-words text-zinc-50">{{ title }}</h2>
      <p id="confirm-message" class="mt-2 text-sm leading-relaxed text-zinc-400">{{ message }}</p>
      <div class="mt-5 flex flex-wrap justify-end gap-2">
        <button type="button" class="btn btn-ghost" @click="emit('cancel')">{{ t("common.cancel") }}</button>
        <button type="button" class="btn btn-danger-solid" @click="emit('confirm')">{{ confirmLabel }}</button>
      </div>
    </div>
  </div>
</template>
