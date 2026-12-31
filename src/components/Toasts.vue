<script setup lang="ts">
import { CheckCircle2, AlertCircle, Info, X } from "lucide-vue-next";
import { toasts, dismissToast } from "@/lib/toast";
</script>

<template>
  <TransitionGroup
    tag="div"
    name="toast"
    class="pointer-events-none fixed bottom-20 left-1/2 z-[100] flex w-full max-w-sm -translate-x-1/2 flex-col gap-2 px-4 md:right-4 md:bottom-4 md:left-auto md:translate-x-0 md:px-0"
  >
    <div
      v-for="t in toasts"
      :key="t.id"
      class="pointer-events-auto flex items-center gap-2.5 rounded-xl bg-panel-3 py-2.5 pr-2 pl-3.5 shadow-pop"
      role="status"
    >
      <CheckCircle2 v-if="t.kind === 'success'" class="h-4.5 w-4.5 shrink-0 text-mint" />
      <AlertCircle v-else-if="t.kind === 'error'" class="h-4.5 w-4.5 shrink-0 text-rose2" />
      <Info v-else class="h-4.5 w-4.5 shrink-0 text-accent-2" />
      <p class="min-w-0 flex-1 text-sm break-words text-zinc-100">{{ t.message }}</p>
      <button class="icon-btn h-7 w-7" @click="dismissToast(t.id)" aria-label="Dismiss">
        <X class="h-4 w-4" />
      </button>
    </div>
  </TransitionGroup>
</template>
