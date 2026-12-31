<script setup lang="ts">
import { RefreshCw } from "lucide-vue-next";
import Switch from "./Switch.vue";
import { useUpdatesStore } from "@/stores/updates";
import { useSettingsStore } from "@/stores/settings";

const updates = useUpdatesStore();
const settings = useSettingsStore();
</script>

<template>
  <div v-if="updates.supported" class="row items-start">
    <span class="row-icon"><RefreshCw class="h-4.5 w-4.5" :class="updates.busy ? 'animate-spin' : ''" /></span>
    <div class="min-w-0 flex-1">
      <p class="text-[15px] text-zinc-100">Updates</p>
      <p class="text-[13px] text-zinc-500" role="status">
        {{
          updates.busy === "installing"
            ? "Downloading and installing. Clauth will restart."
            : updates.available
              ? `Version ${updates.available.version} is available`
              : updates.message || "Look for new versions of Clauth"
        }}
      </p>
      <p v-if="updates.available && updates.message" class="mt-1 text-[13px] text-amber2">{{ updates.message }}</p>

      <div class="mt-3 flex flex-wrap gap-2">
        <button v-if="updates.available" type="button" class="btn btn-primary btn-sm" :disabled="!!updates.busy" @click="updates.install()">
          Install and restart
        </button>
        <button type="button" class="btn btn-secondary btn-sm" :disabled="!!updates.busy" @click="updates.check()">
          Check for updates
        </button>
      </div>

      <div class="mt-3 flex items-center justify-between gap-3">
        <span class="text-[13px] text-zinc-400">Check when Clauth opens</span>
        <Switch v-model="settings.checkUpdates" label="Check for updates when Clauth opens" />
      </div>
    </div>
  </div>
</template>
