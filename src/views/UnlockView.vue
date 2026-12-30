<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import { Lock, Loader2, ShieldCheck, Fingerprint, KeyRound, Download, Copy, TriangleAlert } from "lucide-vue-next";
import Logo from "@/components/Logo.vue";
import PasswordField from "@/components/PasswordField.vue";
import StrengthMeter from "@/components/StrengthMeter.vue";
import { useVaultStore } from "@/stores/vault";
import { MIN_MASTER_PASSWORD_LENGTH } from "@/lib/strength";
import { copyText } from "@/lib/clipboard";
import { toast } from "@/lib/toast";

const vault = useVaultStore();
const router = useRouter();

const mode = ref<"unlock" | "recovery">("unlock");
const password = ref("");
const confirm = ref("");
const recoveryInput = ref("");
const error = ref("");
const acknowledged = ref(false);

const isCreate = computed(() => !vault.exists);
const canSubmit = computed(() => {
  if (vault.busy || vault.loading) return false;
  if (isCreate.value) {
    return (
      password.value.length >= MIN_MASTER_PASSWORD_LENGTH &&
      password.value === confirm.value &&
      password.value.length > 0
    );
  }
  if (mode.value === "recovery") return recoveryInput.value.trim().length > 0;
  return password.value.length > 0;
});

async function onSubmit() {
  error.value = "";
  try {
    if (isCreate.value) {
      if (password.value.length < MIN_MASTER_PASSWORD_LENGTH) {
        error.value = `Use at least ${MIN_MASTER_PASSWORD_LENGTH} characters for your master password.`;
        return;
      }
      if (password.value !== confirm.value) {
        error.value = "Passwords do not match.";
        return;
      }
      await vault.createVault(password.value);
      // Recovery code modal is rendered by App.vue from vault.recoveryCode.
    } else if (mode.value === "recovery") {
      await vault.unlockWithRecovery(recoveryInput.value);
      toast("Unlocked with recovery code — set a new master password", "info");
      await router.replace({ name: "settings" });
      return;
    } else {
      await vault.unlock(password.value);
    }
    await router.replace({ name: "vault" });
  } catch (e) {
    error.value = vault.errMessage(e);
  }
}

function downloadRecovery() {
  if (!vault.recoveryCode) return;
  const blob = new Blob(
    [
      "CLAUTH RECOVERY CODE\n",
      "=====================\n\n",
      `${vault.recoveryCode}\n\n`,
      "Keep this offline and secret. Anyone with this code can open your vault.\n",
      "Clauth can never recover it for you.\n",
    ],
    { type: "text/plain" },
  );
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = "clauth-recovery-code.txt";
  a.click();
  URL.revokeObjectURL(url);
}
</script>

<template>
  <div class="relative flex min-h-dvh items-center justify-center overflow-hidden bg-ink px-4 py-10">
    <!-- Ambient glow -->
    <div class="pointer-events-none absolute -top-40 left-1/2 h-96 w-[42rem] -translate-x-1/2 rounded-full bg-accent/15 blur-3xl" aria-hidden="true" />

    <div class="anim-pop relative w-full max-w-md">
      <div class="mb-8 flex flex-col items-center gap-3 text-center">
        <Logo :size="44" :show-wordmark="false" />
        <div>
          <h1 class="text-2xl font-semibold tracking-tight text-zinc-50">Clauth</h1>
          <p class="mt-1 text-sm text-zinc-400">Passwords &amp; 2FA in one encrypted vault.</p>
        </div>
      </div>

      <div v-if="vault.loading" class="flex items-center justify-center gap-2 py-10 text-sm text-zinc-400">
        <Loader2 class="h-4 w-4 animate-spin" /> Loading vault…
      </div>

      <form v-else class="rounded-2xl border border-line bg-panel p-6 shadow-2xl shadow-black/40" @submit.prevent="onSubmit">
        <h2 class="text-base font-semibold text-zinc-50">
          {{ isCreate ? "Create your vault" : mode === "recovery" ? "Unlock with recovery code" : "Unlock your vault" }}
        </h2>
        <p class="mt-1 text-sm text-zinc-500">
          {{
            isCreate
              ? "One password for everything. No account, no way back without it."
              : mode === "recovery"
                ? "Enter your recovery code. You will set a new password next."
                : "Decrypted on this device only."
          }}
        </p>

        <p v-if="error" class="mt-4 rounded-lg border border-rose2/30 bg-rose2/10 px-3 py-2.5 text-sm text-rose2">{{ error }}</p>

        <div class="mt-5 space-y-4">
          <template v-if="isCreate || mode === 'unlock'">
            <PasswordField
              v-model="password"
              :label="isCreate ? 'Master password' : 'Master password'"
              placeholder="Master password"
              autocomplete="current-password"
              :hint="isCreate ? 'A passphrase works best, e.g. correct-horse-battery-staple.' : undefined"
            />
            <StrengthMeter v-if="isCreate" :password="password" show-checks />
            <div v-if="isCreate">
              <PasswordField v-model="confirm" label="Confirm master password" placeholder="Repeat it exactly" autocomplete="new-password" />
            </div>
          </template>

          <div v-else>
            <label class="field-label" for="recovery-input">Recovery code</label>
            <textarea
              id="recovery-input"
              v-model="recoveryInput"
              rows="3"
              class="field field-mono tracking-wider"
              placeholder="XXXX-XXXX-XXXX-…"
              autocomplete="off"
              spellcheck="false"
            />
          </div>
        </div>

        <button
          type="submit"
          class="btn btn-primary mt-6 w-full rounded-xl px-4 py-3 shadow-lg shadow-accent/25"
          :disabled="!canSubmit"
        >
          <Loader2 v-if="vault.busy" class="h-4 w-4 animate-spin" />
          <Lock v-else class="h-4 w-4" />
          {{ isCreate ? "Create vault" : mode === "recovery" ? "Unlock with recovery code" : "Unlock" }}
        </button>

        <div v-if="!isCreate" class="mt-4 flex items-center justify-between gap-3">
          <button
            type="button"
            class="text-sm text-accent-2 transition-colors duration-150 hover:text-white"
            @click="mode = mode === 'unlock' ? 'recovery' : 'unlock'; error = ''"
          >
            {{ mode === "unlock" ? "Use recovery code" : "Use master password" }}
          </button>
          <button
            type="button"
            disabled
            title="Fingerprint unlock. Coming soon."
            class="flex items-center gap-1.5 text-sm text-zinc-500"
          >
            <Fingerprint class="h-4 w-4" /> Biometrics
          </button>
        </div>

        <p v-if="vault.mode === 'demo'" class="mt-5 flex gap-2 rounded-lg border border-amber2/30 bg-amber2/10 px-3 py-2.5 text-xs text-amber2">
          <TriangleAlert class="mt-0.5 h-3.5 w-3.5 shrink-0" />
          Demo mode. Sample data only.
        </p>
      </form>

      <p class="mt-5 flex items-center justify-center gap-1.5 text-center text-xs text-zinc-600">
        <ShieldCheck class="h-3.5 w-3.5" />
        Encrypted before it touches disk or cloud.
      </p>
    </div>

    <!-- One-time recovery code sheet -->
    <Transition name="modal">
    <div v-if="vault.recoveryCode" class="fixed inset-0 z-50 flex items-end justify-center bg-black/70 backdrop-blur-sm sm:items-center sm:p-4">
      <div class="modal-card w-full max-w-md rounded-t-2xl border border-line-2 bg-panel p-6 shadow-pop sm:rounded-2xl">
        <div class="flex items-start gap-3">
          <span class="rounded-xl bg-amber2/15 p-2.5 text-amber2"><KeyRound class="h-5 w-5" /></span>
          <div>
            <h2 class="text-base font-semibold text-zinc-50">Save your recovery code</h2>
            <p class="mt-0.5 text-sm text-zinc-400">
              The <strong class="text-zinc-200">only</strong> way back in without your password. Save it offline.
            </p>
          </div>
        </div>

        <div class="mt-4 rounded-xl border border-line bg-panel-2 px-4 py-3.5">
          <p class="font-mono text-[13px] leading-relaxed break-all text-zinc-100">{{ vault.recoveryCode }}</p>
        </div>

        <div class="mt-3 flex gap-2">
          <button class="btn btn-secondary flex-1" @click="copyText(vault.recoveryCode!, 'Copied')">
            <Copy class="h-4 w-4" /> Copy
          </button>
          <button class="btn btn-secondary flex-1" @click="downloadRecovery">
            <Download class="h-4 w-4" /> Download
          </button>
        </div>

        <label class="mt-4 flex cursor-pointer items-start gap-2.5 text-sm text-zinc-300">
          <input v-model="acknowledged" type="checkbox" class="checkbox mt-0.5" />
          I saved it somewhere safe
        </label>

        <button
          class="btn btn-primary mt-5 w-full rounded-xl px-4 py-3"
          :disabled="!acknowledged"
          @click="vault.dismissRecoveryCode()"
        >
          Continue
        </button>
      </div>
    </div>
    </Transition>
  </div>
</template>
