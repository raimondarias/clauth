<script setup lang="ts">
import { computed, ref } from "vue";
import PasswordField from "./PasswordField.vue";
import StrengthMeter from "./StrengthMeter.vue";
import { useVaultStore } from "@/stores/vault";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { toast } from "@/lib/toast";

const emit = defineEmits<{ done: [] }>();
const vault = useVaultStore();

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
    error.value = "Passwords do not match.";
    return;
  }
  changing.value = true;
  try {
    await vault.setNewPassword(vault.needsNewPassword ? null : currentPassword.value, newPassword.value);
    currentPassword.value = "";
    newPassword.value = "";
    confirmPassword.value = "";
    toast("Master password updated", "success");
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
    <PasswordField v-if="!vault.needsNewPassword" v-model="currentPassword" label="Current password" autocomplete="current-password" />
    <div>
      <PasswordField v-model="newPassword" label="New password" placeholder="At least 12 characters" autocomplete="new-password" />
      <StrengthMeter class="mt-2" :password="newPassword" :min="MIN_MASTER_PASSWORD_LENGTH" />
    </div>
    <PasswordField v-model="confirmPassword" label="Repeat new password" autocomplete="new-password" />
    <button type="submit" class="btn btn-primary btn-lg w-full" :disabled="!canChange">
      {{ vault.needsNewPassword ? "Set password" : "Change password" }}
    </button>
    <p class="text-center text-xs text-zinc-500">Your recovery code keeps working.</p>
  </form>
</template>
