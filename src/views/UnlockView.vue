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
          <p class="mt-1 text-sm text-zinc-400">Passwords &amp; two-factor authentication,<br />encrypted end to end.</p>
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
              ? "Your master password never leaves this device. There is no account and no way back in without it."
              : mode === "recovery"
                ? "Enter the recovery code you saved when creating the vault. You will set a new master password next."
                : "Enter your master password. Everything is decrypted locally — no server is involved."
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
              :hint="isCreate ? 'A long passphrase works well, e.g. correct-horse-battery-staple.' : undefined"
            />
            <StrengthMeter v-if="isCreate" :password="password" show-checks />
            <div v-if="isCreate">
              <PasswordField v-model="confirm" label="Confirm master password" placeholder="Repeat it exactly" autocomplete="new-password" />
            </div>
          </template>

          <div v-else>
            <label class="mb-1.5 block text-xs font-medium tracking-wide text-zinc-400 uppercase">Recovery code</label>
            <textarea
              v-model="recoveryInput"
              rows="3"
              class="w-full rounded-lg border border-line bg-panel-2 px-3 py-2.5 font-mono text-sm tracking-wider text-zinc-100 placeholder:text-zinc-600 focus:border-accent focus:outline-none"
              placeholder="XXXX-XXXX-XXXX-…"
              autocomplete="off"
              spellcheck="false"
            />
          </div>
        </div>

        <button
          type="submit"
          class="mt-6 flex w-full items-center justify-center gap-2 rounded-xl bg-accent px-4 py-3 text-sm font-medium text-white shadow-lg shadow-accent/25 transition hover:bg-accent-2 disabled:cursor-not-allowed disabled:opacity-40"
          :disabled="!canSubmit"
        >
          <Loader2 v-if="vault.busy" class="h-4 w-4 animate-spin" />
          <Lock v-else class="h-4 w-4" />
          {{ isCreate ? "Create vault" : mode === "recovery" ? "Unlock with recovery code" : "Unlock" }}
        </button>

        <div v-if="!isCreate" class="mt-4 flex items-center justify-between gap-3">
          <button
            type="button"
            class="text-sm text-accent-2 hover:text-white"
            @click="mode = mode === 'unlock' ? 'recovery' : 'unlock'; error = ''"
          >
            {{ mode === "unlock" ? "Use recovery code instead" : "Back to master password" }}
          </button>
          <button
            type="button"
            disabled
            title="Biometric unlock arrives with the mobile builds (platform keystore). Your master password always works."
            class="flex items-center gap-1.5 text-sm text-zinc-500"
          >
            <Fingerprint class="h-4 w-4" /> Biometrics
          </button>
        </div>

        <p v-if="vault.mode === 'demo'" class="mt-5 flex gap-2 rounded-lg border border-amber2/30 bg-amber2/10 px-3 py-2.5 text-xs text-amber2">
          <TriangleAlert class="mt-0.5 h-3.5 w-3.5 shrink-0" />
          Browser demo mode: sample data in memory only. Install the desktop app for encrypted storage.
        </p>
      </form>

      <p class="mt-5 flex items-center justify-center gap-1.5 text-center text-xs text-zinc-600">
        <ShieldCheck class="h-3.5 w-3.5" />
        Argon2id + XChaCha20-Poly1305 · Your vault is encrypted before it ever touches disk or cloud.
      </p>
    </div>

    <!-- One-time recovery code sheet -->
    <div v-if="vault.recoveryCode" class="fixed inset-0 z-50 flex items-end justify-center bg-black/70 backdrop-blur-sm sm:items-center sm:p-4">
      <div class="anim-pop w-full max-w-md rounded-t-2xl border border-line-2 bg-panel p-6 shadow-2xl sm:rounded-2xl">
        <div class="flex items-start gap-3">
          <span class="rounded-xl bg-amber2/15 p-2.5 text-amber2"><KeyRound class="h-5 w-5" /></span>
          <div>
            <h2 class="text-base font-semibold text-zinc-50">Save your recovery code</h2>
            <p class="mt-0.5 text-sm text-zinc-400">
              This is the <strong class="text-zinc-200">only</strong> way back in if you forget your master password. We cannot recover it for you — write it down or save the file somewhere safe and offline.
            </p>
          </div>
        </div>

        <div class="mt-4 rounded-xl border border-line bg-panel-2 px-4 py-3.5">
          <p class="font-mono text-[13px] leading-relaxed break-all text-zinc-100">{{ vault.recoveryCode }}</p>
        </div>

        <div class="mt-3 flex gap-2">
          <button class="flex flex-1 items-center justify-center gap-2 rounded-lg border border-line-2 bg-panel-3 px-3 py-2.5 text-sm text-zinc-200 hover:border-accent" @click="copyText(vault.recoveryCode!, 'Recovery code copied')">
            <Copy class="h-4 w-4" /> Copy
          </button>
          <button class="flex flex-1 items-center justify-center gap-2 rounded-lg border border-line-2 bg-panel-3 px-3 py-2.5 text-sm text-zinc-200 hover:border-accent" @click="downloadRecovery">
            <Download class="h-4 w-4" /> Download .txt
          </button>
        </div>

        <label class="mt-4 flex cursor-pointer items-start gap-2.5 text-sm text-zinc-300">
          <input v-model="acknowledged" type="checkbox" class="mt-0.5 h-4 w-4 rounded accent-[#6e6bf2]" />
          I saved my recovery code somewhere safe
        </label>

        <button
          class="mt-5 w-full rounded-xl bg-accent px-4 py-3 text-sm font-medium text-white shadow hover:bg-accent-2 disabled:cursor-not-allowed disabled:opacity-40"
          :disabled="!acknowledged"
          @click="vault.dismissRecoveryCode()"
        >
          Continue to my vault
        </button>
      </div>
    </div>
  </div>
</template>
