<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import PasswordField from "./PasswordField.vue";
import StrengthMeter from "./StrengthMeter.vue";
import { useVaultStore } from "@/stores/vault";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { toast } from "@/lib/toast";
import { formatNumber } from "@/lib/i18n";

const emit = defineEmits<{ done: [] }>();
const vault = useVaultStore();
const { t } = useI18n();

const currentPassword = ref("");
const newPassword = ref("");
const confirmPassword = ref("");
const error = ref("");
const changing = ref(false);

const canChange = computed(
  () =>
    newPassword.value.length >= MIN_MASTER_PASSWORD_LENGTH &&
    newPassword.value === confirmPassword.value &&
    (vault.needsNewPassword || currentPassword.value.length > 0) &&
    !changing.value,
);

async function changePassword() {
  error.value = "";
  if (newPassword.value !== confirmPassword.value) {
    error.value = t("password.mismatch");
    return;
  }
  changing.value = true;
  try {
    await vault.setNewPassword(vault.needsNewPassword ? null : currentPassword.value, newPassword.value);
    currentPassword.value = "";
    newPassword.value = "";
    confirmPassword.value = "";
    toast(t("password.updatedToast"), "success");
    emit("done");
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    changing.value = false;
  }
}
</script>

<template>
  <form class="space-y-4" @submit.prevent="changePassword">
    <p v-if="error" class="alert-error" role="alert">{{ error }}</p>
    <PasswordField v-if="!vault.needsNewPassword" v-model="currentPassword" :label="t('password.current')" autocomplete="current-password" />
    <div>
      <PasswordField v-model="newPassword" :label="t('password.new')" :placeholder="t('password.atLeastChars', { count: formatNumber(MIN_MASTER_PASSWORD_LENGTH) })" autocomplete="new-password" />
      <StrengthMeter class="mt-2" :password="newPassword" :min="MIN_MASTER_PASSWORD_LENGTH" />
    </div>
    <PasswordField v-model="confirmPassword" :label="t('password.repeatNew')" autocomplete="new-password" />
    <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!canChange">
      {{ vault.needsNewPassword ? t("password.setPassword") : t("settings.changePassword") }}
    </button>
    <p class="text-center text-xs text-zinc-500">{{ t("password.recoveryWorks") }}</p>
  </form>
</template>
