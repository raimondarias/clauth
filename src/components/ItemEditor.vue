<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { CreditCard, KeyRound, RefreshCw, ShieldCheck, StickyNote, ChevronRight } from "lucide-vue-next";
import PasswordField from "./PasswordField.vue";
import Switch from "./Switch.vue";
import StrengthMeter from "./StrengthMeter.vue";
import ConfirmDialog from "./ConfirmDialog.vue";
import Disclosure from "./Disclosure.vue";
import Modal from "./Modal.vue";
import TotpSetup, { type TotpDraft } from "./TotpSetup.vue";
import { useVaultStore, newId, nowSeconds } from "@/stores/vault";
import { addressToUrl, formatCardNumber, formatExpiry, looksLikeAddress, nameFromUrl } from "@/lib/format";
import type { ItemKind, TotpAlgorithm, VaultItem } from "@/lib/types";

const props = defineProps<{
  /** Existing item to edit, or null for a new item. */
  item: VaultItem | null;
  /** Skips the chooser for new items. */
  presetKind?: ItemKind;
  prefillPassword?: string;
  prefillTitle?: string;
}>();

const emit = defineEmits<{ cancel: []; saved: [] }>();
const vault = useVaultStore();

/** Null while the chooser is shown. */
const kind = ref<ItemKind | null>(props.item?.kind ?? props.presetKind ?? null);
const title = ref(props.item?.title ?? props.prefillTitle ?? "");
const username = ref(props.item?.username ?? "");
const password = ref<string>(props.prefillPassword ?? "");
const url = ref(props.item?.url ?? "");
const cardholderName = ref(props.item?.cardholderName ?? "");
const cardNumber = ref("");
const cardExpiry = ref(props.item?.cardExpiry ?? "");
const cardCvc = ref("");
const notes = ref(props.item?.notes ?? "");
const tagsText = ref((props.item?.tags ?? []).join(", "));
const folder = ref(props.item?.folder ?? "");
const favorite = ref(props.item?.favorite ?? false);
const saving = ref(false);
const error = ref("");
/** False until stored secrets are loaded; unloaded secrets are never overwritten. */
const secretsLoaded = ref(!props.item);

const showTotp = ref(!!props.item?.totp);
const totpSecret = ref("");
const totpIssuer = ref(props.item?.totp?.issuer ?? "");
const totpAccount = ref(props.item?.totp?.account ?? props.item?.username ?? "");
const totpDigits = ref(props.item?.totp?.digits ?? 6);
const totpPeriod = ref(props.item?.totp?.period ?? 30);
const totpAlgorithm = ref<TotpAlgorithm>(props.item?.totp?.algorithm ?? "SHA1");

/** The 2FA setup panel inside an existing form, and what is typed in it. */
const setupOpen = ref(false);
const setupDirty = ref(false);
const setupDraft = ref<TotpDraft | null>(null);
const keyReplaced = ref(false);

const moreOpen = ref(
  !!props.item &&
    !!(
      props.item.folder ||
      props.item.tags.length ||
      props.item.favorite ||
      (props.item.kind !== "note" && props.item.notes) ||
      (props.item.kind === "login" && (props.item.url || props.item.totp))
    ),
);

const isEdit = computed(() => !!props.item);
const fromChooser = !props.item && !props.presetKind;

const choices = [
  { kind: "login" as ItemKind, label: "Password", desc: "For a website or app you sign in to", icon: KeyRound, tint: "bg-accent-soft text-accent-2" },
  { kind: "totp" as ItemKind, label: "2FA code", desc: "The 6-digit codes some sites ask for", icon: ShieldCheck, tint: "bg-mint/12 text-mint" },
  { kind: "card" as ItemKind, label: "Card", desc: "A credit or debit card", icon: CreditCard, tint: "bg-amber2/12 text-amber2" },
  { kind: "note" as ItemKind, label: "Note", desc: "Any private text", icon: StickyNote, tint: "bg-rose2/12 text-rose2" },
];

const heading = computed(() => {
  if (!kind.value) return "What do you want to add?";
  const label = choices.find((c) => c.kind === kind.value)!.label;
  return `${isEdit.value ? "Edit" : "New"} ${label === "2FA code" ? label : label.toLowerCase()}`;
});

const folders = computed(() => {
  const set = new Set<string>();
  for (const i of vault.items) if (i.folder) set.add(i.folder);
  return [...set].sort();
});

/** Every editable value, to detect unsaved changes. */
function formValues() {
  return {
    title: title.value,
    username: username.value,
    password: password.value,
    url: url.value,
    cardholderName: cardholderName.value,
    cardNumber: cardNumber.value,
    cardExpiry: cardExpiry.value,
    cardCvc: cardCvc.value,
    notes: notes.value,
    tags: tagsText.value,
    folder: folder.value,
    favorite: favorite.value,
    showTotp: showTotp.value,
    totpSecret: totpSecret.value,
    totpIssuer: totpIssuer.value,
    totpAccount: totpAccount.value,
    totpDigits: totpDigits.value,
    totpPeriod: totpPeriod.value,
    totpAlgorithm: totpAlgorithm.value,
  };
}

// A prefilled (generated) password is not saved yet, so it counts as a change.
const baseline = { ...formValues(), password: "", title: props.item?.title ?? "" };
const confirmDiscard = ref(false);
const body = ref<HTMLElement | null>(null);
const passwordField = ref<InstanceType<typeof PasswordField> | null>(null);

function requestClose() {
  if (saving.value) return;
  const current = formValues();
  const dirty =
    setupDirty.value || (Object.keys(current) as (keyof typeof current)[]).some((k) => current[k] !== baseline[k]);
  if (dirty) confirmDiscard.value = true;
  else emit("cancel");
}

async function focusFirst() {
  await nextTick();
  body.value?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
}

function choose(next: ItemKind) {
  kind.value = next;
  error.value = "";
  void focusFirst();
}

function backToChooser() {
  kind.value = null;
  error.value = "";
  closeSetup();
}

onMounted(async () => {
  // Editing an existing item: load secrets on demand (the app redacts them
  // from list payloads).
  if (!props.item) return;
  try {
    const revealed = await vault.reveal(props.item.id);
    // Never replace something typed while the secrets were on their way.
    password.value ||= revealed.password ?? "";
    cardNumber.value ||= revealed.cardNumber ?? "";
    cardCvc.value ||= revealed.cardCvc ?? "";
    totpSecret.value ||= revealed.totpSecret ?? "";
    secretsLoaded.value = true;
    Object.assign(baseline, {
      password: revealed.password ?? "",
      cardNumber: revealed.cardNumber ?? "",
      cardCvc: revealed.cardCvc ?? "",
      totpSecret: keyReplaced.value ? baseline.totpSecret : totpSecret.value,
    });
  } catch (e) {
    error.value = `Stored secrets could not be loaded and will be left unchanged. ${vault.errMessage(e)}`;
  }
});

/** `undefined` preserves the stored value, an empty string clears it. */
function secretValue(value: string): string | undefined {
  if (secretsLoaded.value) return value;
  return value || undefined;
}

async function generatePassword() {
  password.value = await vault.generatePassword({
    length: 20,
    includeUppercase: true,
    includeLowercase: true,
    includeDigits: true,
    includeSymbols: true,
    excludeAmbiguous: false,
  });
  passwordField.value?.reveal();
}

function onCardNumber(event: Event) {
  const input = event.target as HTMLInputElement;
  // Keep the caret behind the same number of digits.
  let digitsBefore = input.value.slice(0, input.selectionStart ?? input.value.length).replace(/\D/g, "").length;
  const formatted = formatCardNumber(input.value);
  let caret = 0;
  while (digitsBefore > 0 && caret < formatted.length) {
    if (formatted[caret] !== " ") digitsBefore--;
    caret++;
  }
  cardNumber.value = input.value = formatted;
  input.setSelectionRange(caret, caret);
}

function onExpiry(event: Event) {
  const input = event.target as HTMLInputElement;
  cardExpiry.value = input.value = formatExpiry(input.value);
}

function closeSetup() {
  setupOpen.value = false;
  setupDirty.value = false;
  setupDraft.value = null;
}

function applyTotp({ name, config }: TotpDraft) {
  totpSecret.value = config.secret;
  totpIssuer.value = config.issuer;
  totpAccount.value = config.account;
  totpDigits.value = config.digits;
  totpPeriod.value = config.period;
  totpAlgorithm.value = config.algorithm;
  showTotp.value = true;
  if (!title.value.trim()) title.value = name;
  if (props.item?.totp) keyReplaced.value = true;
  closeSetup();
}

/** "Add" on the setup screen of a new 2FA code saves right away. */
function addCode(draft: TotpDraft) {
  title.value = draft.name || draft.config.account || "2FA code";
  applyTotp(draft);
  void save();
}

function onMigrated() {
  if (kind.value === "totp" && !isEdit.value) emit("saved");
  else closeSetup();
}

function removeTotp() {
  showTotp.value = false;
  totpSecret.value = "";
  keyReplaced.value = false;
}

/** Fills in what the person did not have to type. */
function deriveFields() {
  if (kind.value === "login") {
    if (!title.value.trim() && url.value.trim()) title.value = nameFromUrl(url.value);
    else if (!props.item && !url.value.trim() && looksLikeAddress(title.value)) url.value = addressToUrl(title.value);
  } else if (kind.value === "card" && !title.value.trim()) {
    const last = cardNumber.value.replace(/\D/g, "").slice(-4);
    title.value = last ? `Card ••${last}` : "Card";
  } else if (kind.value === "note" && !title.value.trim()) {
    title.value = notes.value.trim().split("\n")[0].slice(0, 40);
  }
}

async function save() {
  if (saving.value || !kind.value) return;
  error.value = "";
  // Do not drop a 2FA code that was entered but not confirmed.
  if (setupOpen.value) {
    if (setupDraft.value) applyTotp(setupDraft.value);
    else if (setupDirty.value) {
      error.value = "Finish or cancel the 2FA code first.";
      return;
    }
  }
  deriveFields();
  if (!title.value.trim()) {
    error.value = "Give it a name.";
    return;
  }
  if (kind.value === "totp") showTotp.value = true;
  if (showTotp.value && !totpSecret.value.trim() && !props.item?.hasTotp) {
    error.value = "Add the 2FA code first.";
    return;
  }
  saving.value = true;
  try {
    const tags = tagsText.value
      .split(",")
      .map((t) => t.trim().toLowerCase())
      .filter(Boolean);

    const base: VaultItem = props.item
      ? { ...props.item }
      : {
          id: newId(),
          kind: kind.value,
          title: "",
          tags: [],
          favorite: false,
          hasPassword: false,
          hasTotp: false,
          createdAt: nowSeconds(),
          updatedAt: nowSeconds(),
        };

    const item: VaultItem = {
      ...base,
      kind: kind.value,
      title: title.value.trim(),
      username: username.value.trim() || undefined,
      url: url.value.trim() || undefined,
      notes: notes.value || undefined,
      tags,
      folder: folder.value.trim() || undefined,
      favorite: favorite.value,
      updatedAt: nowSeconds(),
      password: kind.value === "login" ? secretValue(password.value) : undefined,
      cardholderName: kind.value === "card" ? secretValue(cardholderName.value.trim()) : undefined,
      cardNumber: kind.value === "card" ? secretValue(cardNumber.value.trim()) : undefined,
      cardExpiry: kind.value === "card" ? cardExpiry.value.trim() || undefined : undefined,
      cardCvc: kind.value === "card" ? secretValue(cardCvc.value.trim()) : undefined,
    };

    if (kind.value === "totp" || showTotp.value) {
      // A renamed 2FA item is renamed in the code list too.
      const renamed = kind.value === "totp" && !!props.item && totpIssuer.value === props.item.title;
      item.totp = {
        secret: totpSecret.value.trim(),
        issuer: renamed ? item.title : totpIssuer.value.trim(),
        account: totpAccount.value.trim(),
        digits: Number(totpDigits.value) || 6,
        period: Number(totpPeriod.value) || 30,
        algorithm: totpAlgorithm.value,
      };
      if (!item.totp.secret && props.item?.totp) {
        item.totp.secret = props.item.totp.secret;
      }
    } else {
      // Explicit removal: flag it so the backend clears the stored
      // secret instead of preserving it as a redacted save would.
      item.totp = undefined;
      item.hasTotp = false;
    }

    await vault.saveItem(item);
    emit("saved");
  } catch (e) {
    error.value = vault.errMessage(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <Modal :title="heading" :back="fromChooser && !!kind" :busy="saving" @close="requestClose" @back="backToChooser">
    <div v-if="!kind" class="grid gap-2.5 overflow-y-auto px-5 pt-2 pb-6 sm:px-6">
      <button
        v-for="c in choices"
        :key="c.kind"
        type="button"
        class="lift flex items-center gap-4 rounded-2xl bg-panel-2 p-4 text-left shadow-surface hover:bg-panel-3"
        @click="choose(c.kind)"
      >
        <span class="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl" :class="c.tint">
          <component :is="c.icon" class="h-6 w-6" />
        </span>
        <span class="min-w-0 flex-1">
          <span class="block text-base font-semibold text-zinc-50">{{ c.label }}</span>
          <span class="block text-sm text-zinc-400">{{ c.desc }}</span>
        </span>
        <ChevronRight class="h-5 w-5 shrink-0 text-zinc-600" />
      </button>
    </div>

    <form v-else ref="body" class="flex min-h-0 flex-col" @submit.prevent="save">
      <div class="min-h-0 flex-1 space-y-4 overflow-y-auto px-5 pt-2 pb-5 sm:px-6">
        <p v-if="error" class="alert-error" role="alert">{{ error }}</p>

        <TotpSetup
          v-if="kind === 'totp' && !isEdit"
          :busy="saving"
          @submit="addCode"
          @dirty="setupDirty = $event"
          @migrated="onMigrated"
        />

        <template v-if="kind === 'login'">
          <div>
            <label class="field-label" for="item-title">Name or website</label>
            <input id="item-title" v-model="title" data-autofocus class="field" placeholder="For example github.com" autocomplete="off" />
          </div>
          <div>
            <label class="field-label" for="item-user">Username or email</label>
            <input id="item-user" v-model="username" class="field" placeholder="you@example.com" autocomplete="username" autocapitalize="off" />
          </div>
          <div>
            <PasswordField ref="passwordField" v-model="password" label="Password" placeholder="Type one or generate it" autocomplete="new-password" />
            <StrengthMeter class="mt-2" :password="password" />
            <button type="button" class="mt-2 flex cursor-pointer items-center gap-1.5 rounded-lg text-sm font-medium text-accent-2 hover:text-white" @click="generatePassword">
              <RefreshCw class="h-3.5 w-3.5" /> Generate a strong password
            </button>
          </div>
        </template>

        <template v-else-if="kind === 'card'">
          <div>
            <label class="field-label" for="card-name">Name on card</label>
            <input id="card-name" v-model="cardholderName" data-autofocus class="field" autocomplete="off" />
          </div>
          <div>
            <label class="field-label" for="card-number">Card number</label>
            <input id="card-number" :value="cardNumber" class="field field-mono" placeholder="1234 5678 9012 3456" autocomplete="off" inputmode="numeric" @input="onCardNumber" />
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="field-label" for="card-expiry">Expiry</label>
              <input id="card-expiry" :value="cardExpiry" class="field field-mono" placeholder="MM/YY" autocomplete="off" inputmode="numeric" @input="onExpiry" />
            </div>
            <div>
              <label class="field-label" for="card-cvc">CVC</label>
              <input id="card-cvc" v-model="cardCvc" class="field field-mono" placeholder="123" autocomplete="off" inputmode="numeric" maxlength="4" />
            </div>
          </div>
          <div>
            <label class="field-label" for="item-title">Label <span class="font-normal text-zinc-500">(optional)</span></label>
            <input id="item-title" v-model="title" class="field" placeholder="For example Travel card" autocomplete="off" />
          </div>
        </template>

        <template v-else-if="kind === 'note'">
          <div>
            <label class="field-label" for="item-title">Title</label>
            <input id="item-title" v-model="title" data-autofocus class="field" placeholder="For example Wi-Fi at home" autocomplete="off" />
          </div>
          <div>
            <label class="field-label" for="item-notes">Text</label>
            <textarea id="item-notes" v-model="notes" class="field min-h-40 resize-y" placeholder="Write anything private" />
          </div>
        </template>

        <template v-else-if="isEdit">
          <div>
            <label class="field-label" for="item-title">Name</label>
            <input id="item-title" v-model="title" data-autofocus class="field" autocomplete="off" />
          </div>
          <div>
            <label class="field-label" for="totp-account">Account</label>
            <input id="totp-account" v-model="totpAccount" class="field" autocomplete="off" />
          </div>
          <div v-if="!setupOpen" class="flex items-center gap-3 rounded-2xl bg-panel-2 px-4 py-3 shadow-surface">
            <ShieldCheck class="h-5 w-5 shrink-0 text-mint" />
            <p class="flex-1 text-sm text-zinc-300">{{ keyReplaced ? "New key ready. Press Save." : "The secret key stays hidden." }}</p>
            <button type="button" class="btn btn-secondary btn-sm" @click="setupOpen = true">Replace key</button>
          </div>
          <div v-else class="space-y-2">
            <TotpSetup
              :default-name="title"
              :default-account="totpAccount"
              submit-label="Use this key"
              @submit="applyTotp"
              @draft="setupDraft = $event"
              @dirty="setupDirty = $event"
              @migrated="onMigrated"
            />
            <button type="button" class="btn btn-ghost w-full" @click="closeSetup">Keep the current key</button>
          </div>
        </template>

        <Disclosure v-if="kind !== 'totp' || isEdit" v-model="moreOpen" label="More options">
          <div class="space-y-4">
            <div v-if="kind === 'login'">
              <label class="field-label" for="item-url">Website</label>
              <input id="item-url" v-model="url" class="field" placeholder="https://example.com" autocomplete="off" inputmode="url" autocapitalize="off" />
            </div>

            <div v-if="kind === 'login'">
              <span class="field-label">Two-factor code (2FA)</span>
              <template v-if="setupOpen">
                <TotpSetup
                  :default-name="title"
                  :default-account="username"
                  submit-label="Add to this password"
                  @submit="applyTotp"
                  @draft="setupDraft = $event"
                  @dirty="setupDirty = $event"
                  @migrated="onMigrated"
                />
                <button type="button" class="btn btn-ghost mt-2 w-full" @click="closeSetup">Cancel 2FA</button>
              </template>
              <div v-else-if="showTotp" class="flex flex-wrap items-center gap-2 rounded-2xl bg-panel-2 px-4 py-3 shadow-surface">
                <ShieldCheck class="h-5 w-5 shrink-0 text-mint" />
                <p class="flex-1 text-sm text-zinc-300">2FA is on</p>
                <button type="button" class="btn btn-secondary btn-sm" @click="setupOpen = true">Replace key</button>
                <button type="button" class="btn btn-danger-ghost btn-sm" @click="removeTotp">Remove</button>
              </div>
              <button v-else type="button" class="btn btn-secondary w-full" @click="setupOpen = true">
                <ShieldCheck class="h-4 w-4" /> Add a 2FA code
              </button>
            </div>

            <div v-if="kind !== 'note'">
              <label class="field-label" for="item-notes">Notes</label>
              <textarea id="item-notes" v-model="notes" class="field min-h-24 resize-y" />
            </div>

            <div class="grid gap-3 sm:grid-cols-2">
              <div>
                <label class="field-label" for="item-folder">Folder</label>
                <input id="item-folder" v-model="folder" class="field" placeholder="Personal" list="clauth-folders" autocomplete="off" />
                <datalist id="clauth-folders">
                  <option v-for="f in folders" :key="f" :value="f" />
                </datalist>
              </div>
              <div>
                <label class="field-label" for="item-tags">Tags</label>
                <input id="item-tags" v-model="tagsText" class="field" placeholder="work, important" autocomplete="off" />
              </div>
            </div>

            <div class="flex items-center justify-between gap-3">
              <span class="text-sm text-zinc-200">Show in Favorites</span>
              <Switch v-model="favorite" label="Show in Favorites" />
            </div>
          </div>
        </Disclosure>
      </div>

      <div v-if="kind !== 'totp' || isEdit" class="flex items-center justify-end gap-2 border-t border-line px-5 py-4 sm:px-6">
        <button type="button" class="btn btn-ghost" @click="requestClose">Cancel</button>
        <button type="submit" class="btn btn-primary min-w-28" :disabled="saving">
          {{ saving ? "Saving…" : "Save" }}
        </button>
      </div>
    </form>
  </Modal>

  <ConfirmDialog
    v-if="confirmDiscard"
    title="Discard changes?"
    message="Your unsaved changes will be lost."
    confirm-label="Discard"
    @confirm="emit('cancel')"
    @cancel="confirmDiscard = false"
  />
</template>
