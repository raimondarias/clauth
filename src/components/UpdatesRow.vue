<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { RefreshCw } from "lucide-vue-next";
import Switch from "./Switch.vue";
import { useUpdatesStore } from "@/stores/updates";
import { useSettingsStore } from "@/stores/settings";

const { t } = useI18n();
const updates = useUpdatesStore();
const settings = useSettingsStore();
</script>

<template>
  <div v-if="updates.supported" class="row items-start">
    <span class="row-icon"><RefreshCw class="h-4.5 w-4.5" :class="updates.busy ? 'animate-spin' : ''" /></span>
    <div class="min-w-0 flex-1">
      <p class="text-[15px] text-zinc-100">{{ t("updates.title") }}</p>
      <p class="text-[13px] text-zinc-500" role="status">
        {{
          updates.busy === "installing"
            ? t("updates.installing")
            : updates.available
              ? t("updates.versionAvailable", { version: updates.available.version })
              : updates.message || t("updates.lookFor")
        }}
      </p>
      <p v-if="updates.available && updates.message" class="mt-1 text-[13px] text-amber2">{{ updates.message }}</p>

      <div class="mt-3 flex flex-wrap gap-2">
        <button v-if="updates.available" type="button" class="btn btn-primary btn-sm" :disabled="!!updates.busy" @click="updates.install()">
          {{ t("updates.installRestart") }}
        </button>
        <button type="button" class="btn btn-secondary btn-sm" :disabled="!!updates.busy" @click="updates.check()">
          {{ t("updates.check") }}
        </button>
      </div>

      <div class="mt-3 flex items-center justify-between gap-3">
        <span class="text-[13px] text-zinc-400">{{ t("updates.checkOnOpen") }}</span>
        <Switch v-model="settings.checkUpdates" :label="t('updates.checkOnOpenLabel')" />
      </div>
    </div>
  </div>
</template>
