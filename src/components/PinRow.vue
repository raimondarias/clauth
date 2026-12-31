<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { Grid3x3 } from "lucide-vue-next";
import Modal from "./Modal.vue";
import PasswordField from "./PasswordField.vue";
import Switch from "./Switch.vue";
import { useVaultStore } from "@/stores/vault";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const { t } = useI18n();
const open = ref(false);
const password = ref("");
const pin = ref("");
const confirm = ref("");
const error = ref("");
const working = ref(false);

const ready = computed(() => !working.value && !!password.value && /^\d{4,8}$/.test(pin.value) && pin.value === confirm.value);

async function onSwitch(on: boolean) {
  if (on) {
    password.value = pin.value = confirm.value = error.value = "";
    open.value = true;
    return;
  }
  try {
    await vault.setPin("", null);
  } catch (e) {
    toast(vault.errMessage(e), "error");
  }
}

async function onSubmit() {
  if (!ready.value) return;
  error.value = "";
  working.value = true;
  try {
    await vault.setPin(password.value, pin.value);
    toast(t("pin.setToast"), "success");
    open.value = false;
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    working.value = false;
  }
}

onMounted(() => void vault.refreshPin());
</script>

<template>
  <div class="row">
    <span class="row-icon"><Grid3x3 class="h-4.5 w-4.5" /></span>
    <div class="min-w-0 flex-1">
      <p class="text-[15px] text-zinc-100">{{ t("pin.title") }}</p>
      <p class="text-[13px] text-zinc-500">{{ t("pin.description") }}</p>
    </div>
    <Switch :model-value="vault.pin.enabled" :label="t('pin.title')" @update:model-value="onSwitch" />

    <Modal v-if="open" :title="t('pin.setTitle')" :busy="working" @close="!working && (open = false)">
      <form class="space-y-4 overflow-y-auto px-5 pt-2 pb-6 sm:px-6" @submit.prevent="onSubmit">
        <p v-if="error" class="alert-error" role="alert">{{ error }}</p>
        <PasswordField v-model="password" :label="t('password.yourMasterPassword')" autocomplete="current-password" />
        <div v-for="field in ['pin', 'confirm']" :key="field">
          <label class="field-label" :for="`quick-${field}`">{{ field === "pin" ? t("pin.newPin") : t("unlock.repeatIt") }}</label>
          <input
            :id="`quick-${field}`"
            :value="field === 'pin' ? pin : confirm"
            type="password"
            dir="ltr"
            inputmode="numeric"
            autocomplete="off"
            maxlength="8"
            class="field font-mono tracking-[0.4em]"
            @input="(field === 'pin' ? (pin = ($event.target as HTMLInputElement).value) : (confirm = ($event.target as HTMLInputElement).value))"
          />
        </div>
        <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!ready">{{ t("pin.setPin") }}</button>
      </form>
    </Modal>
  </div>
</template>
