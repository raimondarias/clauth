<script setup lang="ts">
import { CheckCircle2, AlertCircle, Info, X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { toasts, dismissToast } from "@/lib/toast";

const { t } = useI18n();
</script>

<template>
  <TransitionGroup
    tag="div"
    name="toast"
    class="pointer-events-none fixed bottom-20 inset-x-0 z-[100] mx-auto flex w-full max-w-sm flex-col gap-2 px-4 md:inset-x-auto md:end-4 md:bottom-4 md:mx-0 md:px-0"
  >
    <div
      v-for="toast in toasts"
      :key="toast.id"
      class="pointer-events-auto flex items-center gap-2.5 rounded-xl bg-panel-3 py-2.5 pe-2 ps-3.5 shadow-pop"
      role="status"
    >
      <CheckCircle2 v-if="toast.kind === 'success'" class="h-4.5 w-4.5 shrink-0 text-mint" />
      <AlertCircle v-else-if="toast.kind === 'error'" class="h-4.5 w-4.5 shrink-0 text-rose2" />
      <Info v-else class="h-4.5 w-4.5 shrink-0 text-accent-2" />
      <p class="min-w-0 flex-1 text-sm break-words text-zinc-100">{{ toast.message }}</p>
      <button class="icon-btn h-7 w-7" @click="dismissToast(toast.id)" :aria-label="t('common.dismiss')">
        <X class="h-4 w-4" />
      </button>
    </div>
  </TransitionGroup>
</template>
