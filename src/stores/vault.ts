import { defineStore } from "pinia";
import { computed, ref } from "vue";
import {
  isTauri,
  tauriAutoBackupSet,
  isMobile,
  tauriExportPlain,
  tauriGoogle,
  tauriPinStatus,
  tauriPinSet,
  tauriUnlockPin,
  tauriGoogleCancel,
  tauriGoogleRestore,
  tauriGoogleRestoreList,
  type GoogleAction,
  type PinStatus,
  type ExportFormat,
  tauriAutoBackupStatus,
  tauriBiometricDisable,
  tauriBiometricEnable,
  tauriBiometricStatus,
  tauriExtensionConnect,
  tauriExtensionDisconnect,
  tauriExtensionSetFullAccess,
  tauriExtensionPairDecide,
  tauriExtensionStatus,
  tauriPasswordHealth,
  tauriUnlockBiometric,
  tauriImportFile,
  tauriImportTotpText,
  tauriCreate,
  tauriExportBackup,
  tauriGeneratePassphrase,
  tauriGeneratePassword,
  tauriGetData,
  tauriImportBackup,
  tauriLock,
  tauriNewRecoveryCode,
  tauriSaveRecoveryCode,
  tauriParseOtpauth,
  tauriReveal,
  tauriSaveData,
  tauriSetPassword,
  tauriStatus,
  tauriTotpNow,
  tauriUnlock,
  tauriUnlockRecovery,
} from "@/lib/api";
import { seedDemoGroups, seedDemoItems } from "@/lib/demo";
import { defaultColor, DEFAULT_ICON } from "@/lib/groups";
import { generatePassphraseLocal, generatePasswordLocal, estimateEntropyBits } from "@/lib/generator";
import { parseGoogleMigration, parseOtpauthUri, totpNow as totpNowLocal } from "@/lib/totp";
import { toast } from "@/lib/toast";
import { translate as t, formatNumber } from "@/lib/i18n";
import { translateError } from "@/lib/errors";
import { useUiStore } from "@/stores/ui";
import type {
  AutoBackupStatus,
  DriveRestoreList,
  GoogleStatus,
  BiometricStatus,
  ExtensionStatus,
  Group,
  HealthReport,
  ItemKind,
  PairRequest,
  PasswordOptions,
  RevealResult,
  TotpConfig,
  TotpNow,
  VaultItem,
} from "@/lib/types";

export function newId(): string {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) return crypto.randomUUID();
  return `id-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

export function nowSeconds(): number {
  return Math.floor(Date.now() / 1000);
}

function rawErrorMessage(e: unknown): string {
  if (e instanceof Error) return e.message;
  return String(e);
}

function errMessage(e: unknown): string {
  return translateError(rawErrorMessage(e));
}

export const useVaultStore = defineStore("vault", () => {
  const mode = isTauri ? "tauri" : "demo";
  const exists = ref(false);
  const unlocked = ref(false);
  const needsNewPassword = ref(false);
  const revision = ref<number | null>(null);
  const items = ref<VaultItem[]>([]);
  /** Groups with a stored appearance; `groups` is what the UI shows. */
  const storedGroups = ref<Group[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  /** Set right after creation; shown once by the recovery modal. */
  const recoveryCode = ref<string | null>(null);
  const biometric = ref<BiometricStatus>({ name: "Biometrics", available: false, enabled: false });
  /** Browser waiting for the user to allow or refuse it. */
  const pairRequest = ref<PairRequest | null>(null);

  // Demo mode stand-ins for what the backend keeps.
  let demoBiometric = false;
  let demoBackup: AutoBackupStatus = { folder: null, last_success: null, last_error: null };
  let demoBrowsers: string[] = [];
  let demoFullAccess = true;

  async function refreshStatus() {
    if (mode === "tauri") {
      const s = await tauriStatus();
      exists.value = s.exists;
      unlocked.value = s.unlocked;
      needsNewPassword.value = s.needsNewPassword;
      revision.value = s.revision;
    }
    loading.value = false;
  }

  /** Stored groups plus folders that only items mention (imports create these). */
  const groups = computed<Group[]>(() => {
    const byName = new Map(storedGroups.value.map((g) => [g.name, g]));
    for (const i of items.value) {
      if (!i.deletedAt && i.folder && !byName.has(i.folder)) {
        byName.set(i.folder, { name: i.folder, color: defaultColor(i.folder), icon: DEFAULT_ICON });
      }
    }
    return [...byName.values()].sort((a, b) => a.name.localeCompare(b.name));
  });

  async function loadItems() {
    if (mode === "tauri") {
      const data = await tauriGetData();
      items.value = data.items;
      storedGroups.value = data.groups;
    }
  }

  function seedDemo() {
    items.value = seedDemoItems();
    storedGroups.value = seedDemoGroups();
  }

  async function persist() {
    if (mode !== "tauri") {
      // Lets views that watch the revision refresh in the demo too.
      revision.value = (revision.value ?? 0) + 1;
      return;
    }
    try {
      revision.value = await tauriSaveData(items.value, storedGroups.value);
    } catch (e) {
      // Never keep showing a change that did not reach the disk.
      await loadItems().catch(() => {});
      toast(errMessage(e), "error");
      throw e;
    }
  }

  async function createVault(password: string) {
    busy.value = true;
    try {
      if (mode === "tauri") {
        recoveryCode.value = await tauriCreate(password);
        exists.value = true;
        unlocked.value = true;
        items.value = [];
        storedGroups.value = [];
        revision.value = 1;
      } else {
        exists.value = true;
        unlocked.value = true;
        seedDemo();
        recoveryCode.value =
          "DEMO1-DEMO2-DEMO3-DEMO4-DEMO5-DEMO6-DEMO7-DEMO8-DEMO9-DEMO0-DEMOA-DEMOB";
      }
    } finally {
      busy.value = false;
    }
  }

  async function unlock(password: string) {
    busy.value = true;
    try {
      if (mode === "tauri") {
        await tauriUnlock(password);
        unlocked.value = true;
        needsNewPassword.value = false;
        await loadItems();
        await refreshStatus();
      } else {
        // Demo mode: any non-empty password opens the sample vault.
        if (!password) throw new Error(t("errors.enterMasterPassword"));
        unlocked.value = true;
        exists.value = true;
        if (items.value.length === 0) seedDemo();
      }
    } finally {
      busy.value = false;
    }
  }

  async function unlockWithRecovery(code: string) {
    busy.value = true;
    try {
      if (mode === "tauri") {
        await tauriUnlockRecovery(code);
        unlocked.value = true;
        needsNewPassword.value = true;
        await loadItems();
      } else {
        if (!code.trim()) throw new Error(t("errors.enterRecoveryCode"));
        unlocked.value = true;
        exists.value = true;
        needsNewPassword.value = true;
        if (items.value.length === 0) seedDemo();
      }
    } finally {
      busy.value = false;
    }
  }

  async function refreshBiometric() {
    if (mode !== "tauri") {
      biometric.value = { name: "Touch ID", available: true, enabled: demoBiometric };
      return;
    }
    try {
      biometric.value = await tauriBiometricStatus();
    } catch {
      biometric.value = { ...biometric.value, available: false, enabled: false };
    }
  }

  async function enableBiometric(password: string) {
    busy.value = true;
    try {
      if (mode === "tauri") await tauriBiometricEnable(password);
      else demoBiometric = true;
    } finally {
      busy.value = false;
      await refreshBiometric();
    }
  }

  async function disableBiometric() {
    try {
      if (mode === "tauri") await tauriBiometricDisable();
      else demoBiometric = false;
    } finally {
      await refreshBiometric();
    }
  }

  async function unlockWithBiometric() {
    busy.value = true;
    try {
      if (mode === "tauri") {
        await tauriUnlockBiometric();
        unlocked.value = true;
        needsNewPassword.value = false;
        await loadItems();
        await refreshStatus();
      } else {
        unlocked.value = true;
        if (items.value.length === 0) seedDemo();
      }
    } finally {
      busy.value = false;
    }
  }

  /** `current` is null only right after a recovery-code unlock. */
  async function setNewPassword(current: string | null, password: string) {
    busy.value = true;
    try {
      if (mode === "tauri") {
        await tauriSetPassword(current, password);
        needsNewPassword.value = false;
        await refreshStatus();
        await loadItems();
      }
    } finally {
      busy.value = false;
      // Changing the password turns biometric unlock off.
      demoBiometric = false;
      await refreshBiometric();
    }
  }

  /** Replaces the recovery code; the new one is shown once. */
  async function newRecoveryCode(password: string) {
    busy.value = true;
    try {
      recoveryCode.value =
        mode === "tauri" ? await tauriNewRecoveryCode(password) : "DEMO-ONLY-NOT-A-REAL-CODE";
    } finally {
      busy.value = false;
      demoBiometric = false;
      await refreshBiometric();
    }
  }

  /** Returns false if the user dismissed the save dialog. */
  async function saveRecoveryCode(): Promise<boolean> {
    const code = recoveryCode.value;
    if (!code) return false;
    if (mode !== "tauri") {
      toast(t("toasts.savingDesktopOnly"), "info");
      return false;
    }
    const { save } = await import("@tauri-apps/plugin-dialog");
    const destination = await save({
      title: t("dialogs.saveRecoveryCode"),
      defaultPath: "clauth-recovery-code.txt",
      filters: [{ name: t("dialogs.filterText"), extensions: ["txt"] }],
    });
    if (!destination) return false;
    await tauriSaveRecoveryCode(destination, code);
    return true;
  }

  async function lock() {
    if (mode === "tauri") {
      try {
        await tauriLock();
      } catch {
        /* already locked */
      }
    }
    resetSession();
  }

  /** Forgets everything from the unlocked session; the backend is already locked. */
  function resetSession() {
    unlocked.value = false;
    needsNewPassword.value = false;
    items.value = [];
    storedGroups.value = [];
    revision.value = null;
    // Nothing from the unlocked session may outlive it on screen.
    recoveryCode.value = null;
    pairRequest.value = null;
    useUiStore().reset();
  }

  function upsert(item: VaultItem) {
    const index = items.value.findIndex((i) => i.id === item.id);
    const stamped = { ...item, updatedAt: nowSeconds() };
    if (index >= 0) items.value[index] = stamped;
    else items.value.push(stamped);
  }

  async function saveItem(item: VaultItem) {
    const isNew = !items.value.some((i) => i.id === item.id);
    const stamped: VaultItem = {
      ...item,
      createdAt: item.createdAt || nowSeconds(),
      updatedAt: nowSeconds(),
      hasPassword:
        item.kind === "card"
          ? item.cardNumber !== undefined
            ? !!item.cardNumber
            : item.hasPassword
          : item.password !== undefined
            ? !!item.password
            : item.hasPassword,
      hasTotp: item.hasTotp || !!item.totp?.secret,
    };
    upsert(stamped);
    await persist();
    toast(t(isNew ? "toasts.itemCreated" : "toasts.itemSaved"), "success");
  }

  async function trashItem(id: string) {
    const item = items.value.find((i) => i.id === id);
    if (!item) return;
    item.deletedAt = nowSeconds();
    item.updatedAt = nowSeconds();
    await persist();
    toast(t("toasts.movedToTrash"), "success");
  }

  async function restoreItem(id: string) {
    const item = items.value.find((i) => i.id === id);
    if (!item) return;
    item.deletedAt = undefined;
    item.updatedAt = nowSeconds();
    await persist();
  }

  async function purgeItem(id: string) {
    items.value = items.value.filter((i) => i.id !== id);
    await persist();
    toast(t("toasts.itemDeleted"), "success");
  }

  async function emptyTrash() {
    items.value = items.value.filter((i) => !i.deletedAt);
    await persist();
    toast(t("toasts.trashEmptied"), "success");
  }

  async function toggleFavorite(id: string) {
    const item = items.value.find((i) => i.id === id);
    if (!item) return;
    item.favorite = !item.favorite;
    item.updatedAt = nowSeconds();
    await persist();
  }

  async function togglePinned(id: string) {
    const item = items.value.find((i) => i.id === id);
    if (!item) return;
    item.pinned = !item.pinned;
    item.updatedAt = nowSeconds();
    await persist();
  }

  /** Trimmed, required and unique regardless of case. */
  function cleanGroupName(name: string, current?: string): string {
    const clean = name.trim();
    if (!clean) throw new Error(t("errors.groupNameRequired"));
    const lower = clean.toLowerCase();
    if (clean !== current && groups.value.some((g) => g.name !== current && g.name.toLowerCase() === lower)) {
      throw new Error(t("errors.groupNameExists"));
    }
    return clean;
  }

  async function createGroup(group: Group): Promise<string> {
    const name = cleanGroupName(group.name);
    storedGroups.value = [...storedGroups.value.filter((g) => g.name !== name), { ...group, name }];
    await persist();
    toast(t("toasts.groupCreated"), "success");
    return name;
  }

  /** Renaming moves every item of the group, trashed ones included. */
  async function updateGroup(current: string, group: Group): Promise<string> {
    const name = cleanGroupName(group.name, current);
    storedGroups.value = [
      ...storedGroups.value.filter((g) => g.name !== current && g.name !== name),
      { ...group, name },
    ];
    if (name !== current) {
      for (const item of items.value) if (item.folder === current) item.folder = name;
      useUiStore().renameGroup(current, name);
    }
    await persist();
    toast(t("toasts.groupSaved"), "success");
    return name;
  }

  /** The items are kept, only ungrouped. */
  async function deleteGroup(name: string) {
    storedGroups.value = storedGroups.value.filter((g) => g.name !== name);
    for (const item of items.value) if (item.folder === name) item.folder = undefined;
    useUiStore().renameGroup(name, "");
    await persist();
    toast(t("toasts.groupDeleted"), "success");
  }

  async function moveToGroup(itemId: string, name: string | undefined) {
    const item = items.value.find((i) => i.id === itemId);
    if (!item || item.folder === name) return;
    item.folder = name;
    item.updatedAt = nowSeconds();
    await persist();
    toast(name ? t("toasts.movedToGroup", { name }) : t("toasts.removedFromGroup"), "success");
  }

  async function reveal(id: string): Promise<RevealResult> {
    if (mode === "tauri") {
      return tauriReveal(id);
    }
    const item = items.value.find((i) => i.id === id);
    if (!item) throw new Error(t("errors.itemNotFound"));
    return {
      password: item.password,
      cardNumber: item.cardNumber,
      cardCvc: item.cardCvc,
      totpSecret: item.totp?.secret,
    };
  }

  async function totpNow(id: string): Promise<TotpNow> {
    if (mode === "tauri") {
      return tauriTotpNow(id);
    }
    const item = items.value.find((i) => i.id === id);
    if (!item?.totp) throw new Error(t("errors.itemNoTotp"));
    return totpNowLocal(item.totp);
  }

  async function parseOtpauth(uri: string): Promise<TotpConfig> {
    if (mode === "tauri") return tauriParseOtpauth(uri);
    return parseOtpauthUri(uri);
  }

  async function generatePassword(opts: PasswordOptions): Promise<string> {
    if (mode === "tauri") return tauriGeneratePassword(opts);
    return generatePasswordLocal(opts);
  }

  async function generatePassphrase(words: number, separator: string): Promise<string> {
    if (mode === "tauri") return tauriGeneratePassphrase(words, separator);
    return generatePassphraseLocal(words, separator);
  }

  function entropy(password: string): number {
    return estimateEntropyBits(password);
  }

  /** Returns null if no file was imported (dialog dismissed, or demo mode). */
  async function importFromFile(passphrase?: string): Promise<{ added: number; skipped: number; warnings: string[] } | null> {
    if (mode === "tauri") {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        title: t("dialogs.importFile"),
        multiple: false,
        filters: [
          { name: t("dialogs.filterProton"), extensions: ["zip", "csv"] },
          { name: t("dialogs.filterAllFiles"), extensions: ["*"] },
        ],
      });
      if (!selected || typeof selected !== "string") return null;
      const result = await tauriImportFile(selected, passphrase);
      revision.value = result.revision;
      await loadItems();
      toast(t("toasts.importedItems", { count: formatNumber(result.added) }, result.added), "success");
      return result;
    }
    toast(t("toasts.fileImportDesktopOnly"), "info");
    return null;
  }

  async function importTotpText(text: string): Promise<{ added: number; skipped: number; warnings: string[] }> {
    if (mode === "tauri") {
      const result = await tauriImportTotpText(text);
      revision.value = result.revision;
      await loadItems();
      toast(t("toasts.importedCodes", { count: formatNumber(result.added) }, result.added), "success");
      return result;
    }
    // Demo: parse otpauth / migration lines into sample items.
    const added: VaultItem[] = [];
    const warnings: string[] = [];
    for (const raw of text.split(/\r?\n/)) {
      const line = raw.trim();
      if (!line) continue;
      try {
        const cfgs = line.startsWith("otpauth-migration://")
          ? parseGoogleMigration(line)
          : [parseOtpauthUri(line)];
        for (const cfg of cfgs) {
          added.push({
            id: newId(),
            kind: "totp",
            title: cfg.issuer || "Authenticator",
            tags: [],
            favorite: false,
            hasPassword: false,
            hasTotp: true,
            createdAt: nowSeconds(),
            updatedAt: nowSeconds(),
            totp: cfg,
          });
        }
      } catch (e) {
        warnings.push(translateError(rawErrorMessage(e)));
      }
    }
    for (const it of added) items.value.push(it);
    if (added.length) toast(t("toasts.importedCodes", { count: formatNumber(added.length) }, added.length), "success");
    return { added: added.length, skipped: 0, warnings };
  }

  async function exportBackup(): Promise<void> {
    if (mode === "tauri") {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const destination = await save({
        title: t("dialogs.exportBackup"),
        defaultPath: "clauth-backup.clauth.json",
        filters: [{ name: t("dialogs.filterClauthBackup"), extensions: ["clauth.json", "json"] }],
      });
      if (!destination) return;
      await tauriExportBackup(destination);
    } else {
      // Demo export: sample data as plain JSON, clearly labelled.
      const blob = new Blob(
        [
          JSON.stringify(
            { format: "clauth-demo-export", warning: t("demo.exportWarning"), items: items.value, groups: storedGroups.value },
            null,
            2,
          ),
        ],
        { type: "application/json" },
      );
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "clauth-demo-export.json";
      a.click();
      URL.revokeObjectURL(url);
    }
    toast(t("toasts.encryptedBackupSaved"), "success");
  }

  async function importBackup(): Promise<boolean> {
    if (mode === "tauri") {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        title: t("dialogs.importBackup"),
        multiple: false,
        filters: [{ name: t("dialogs.filterClauthBackup"), extensions: ["clauth.json", "json"] }],
      });
      if (!selected || typeof selected !== "string") return false;
      unlocked.value = false;
      items.value = [];
      storedGroups.value = [];
      try {
        await tauriImportBackup(selected);
      } finally {
        await refreshBiometric();
      }
      exists.value = true;
      toast(t("toasts.backupImported"), "success");
      return true;
    }
    toast(t("toasts.importDesktopOnly"), "info");
    return false;
  }

  const pin = ref<PinStatus>({ enabled: false, ready: false });
  /** The demo has nothing to protect, so it offers no PIN. */
  const pinSupported = mode === "tauri";

  async function refreshPin() {
    if (!pinSupported) return;
    try {
      pin.value = await tauriPinStatus();
    } catch {
      pin.value = { enabled: false, ready: false };
    }
  }

  async function setPin(password: string, value: string | null) {
    try {
      await tauriPinSet(password, value);
    } finally {
      await refreshPin();
    }
  }

  async function unlockWithPin(value: string) {
    busy.value = true;
    try {
      await tauriUnlockPin(value);
      unlocked.value = true;
      needsNewPassword.value = false;
      await loadItems();
      await refreshStatus();
    } finally {
      busy.value = false;
      await refreshPin();
    }
  }

  /** Readable export for other apps. Resolves to false if the user cancels. */
  async function exportPlain(format: ExportFormat, password: string, passphrase: string | null): Promise<boolean> {
    if (mode !== "tauri") throw new Error(t("errors.exportDesktopOnly"));
    const { save } = await import("@tauri-apps/plugin-dialog");
    const extension = format === "csv" ? "csv" : "pgp";
    const destination = await save({
      title: t("dialogs.exportItems"),
      defaultPath: format === "csv" ? "clauth-export.csv" : "clauth-export.csv.pgp",
      filters: [{ name: format.toUpperCase(), extensions: [extension] }],
    });
    if (!destination) return false;
    await tauriExportPlain({ destination, format, password, passphrase });
    return true;
  }

  /** Google Drive backups exist only in the desktop app. */
  async function google(action: GoogleAction): Promise<GoogleStatus> {
    if (mode === "tauri" && !isMobile) return tauriGoogle(action);
    return { configured: false, email: null, last_success: null, last_error: null, syncing: false };
  }

  async function cancelGoogleSignIn(): Promise<void> {
    if (mode === "tauri") await tauriGoogleCancel();
  }

  /** Signs in on a device without a vault and lists its Drive backups. */
  async function listDriveBackups(): Promise<DriveRestoreList> {
    return tauriGoogleRestoreList();
  }

  /** Replaces the vault on this device, if any, and leaves it locked. */
  async function restoreDriveBackup(id: string): Promise<void> {
    try {
      await tauriGoogleRestore(id);
    } finally {
      // The backend may have locked before failing.
      await refreshStatus();
      await refreshBiometric();
      if (!unlocked.value) {
        items.value = [];
        storedGroups.value = [];
      }
    }
  }

  /** Weak and reused passwords, as item ids. */
  async function passwordHealth(): Promise<HealthReport> {
    if (mode === "tauri") return tauriPasswordHealth();
    const logins = items.value.filter((i) => i.kind === "login" && !i.deletedAt && i.password);
    const byPassword = new Map<string, string[]>();
    for (const i of logins) byPassword.set(i.password!, [...(byPassword.get(i.password!) ?? []), i.id]);
    return {
      checked: logins.length,
      weak: logins.filter((i) => i.password!.length < 10 || estimateEntropyBits(i.password!) < 50).map((i) => i.id),
      reused: [...byPassword.values()].filter((g) => g.length > 1),
    };
  }

  async function autoBackupStatus(): Promise<AutoBackupStatus> {
    return mode === "tauri" ? tauriAutoBackupStatus() : demoBackup;
  }

  async function setAutoBackup(folder: string | null): Promise<AutoBackupStatus> {
    if (mode === "tauri") return tauriAutoBackupSet(folder);
    demoBackup = { folder, last_success: folder ? nowSeconds() : null, last_error: null };
    return demoBackup;
  }

  /** Returns null if the folder dialog was dismissed. */
  async function pickBackupFolder(): Promise<string | null> {
    if (mode !== "tauri") return "/Users/you/Dropbox/Clauth backups";
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({ title: t("dialogs.chooseBackupFolder"), directory: true });
    return typeof selected === "string" ? selected : null;
  }

  async function extensionStatus(): Promise<ExtensionStatus> {
    return mode === "tauri" ? tauriExtensionStatus() : { browsers: [...demoBrowsers], pending: null, fullAccess: demoFullAccess };
  }

  /** Returns the browsers that were set up. */
  async function connectExtension(): Promise<string[]> {
    if (mode === "tauri") return tauriExtensionConnect();
    // Demo: a sample browser asks to pair shortly after.
    setTimeout(() => {
      if (unlocked.value) pairRequest.value = { browser: "Chrome", code: "482913" };
    }, 1200);
    return ["Chrome", "Firefox"];
  }

  async function setExtensionFullAccess(enabled: boolean) {
    if (mode === "tauri") await tauriExtensionSetFullAccess(enabled);
    else demoFullAccess = enabled;
  }

  async function disconnectExtension() {
    if (mode === "tauri") await tauriExtensionDisconnect();
    else demoBrowsers = [];
  }

  /** Shows a pairing request that arrived while nobody was listening. */
  async function checkPendingPair() {
    if (mode !== "tauri") return;
    try {
      const { pending } = await tauriExtensionStatus();
      if (pending && unlocked.value) pairRequest.value = pending;
    } catch {
      /* no browser support on this platform */
    }
  }

  async function decidePair(allow: boolean) {
    const request = pairRequest.value;
    if (!request) return;
    pairRequest.value = null;
    if (mode === "tauri") await tauriExtensionPairDecide(request.code, allow);
    else if (allow) demoBrowsers = [...demoBrowsers, request.browser];
  }

  return {
    biometric,
    refreshBiometric,
    enableBiometric,
    disableBiometric,
    unlockWithBiometric,
    resetSession,
    passwordHealth,
    autoBackupStatus,
    setAutoBackup,
    google,
    exportPlain,
    pin,
    pinSupported,
    refreshPin,
    setPin,
    unlockWithPin,
    cancelGoogleSignIn,
    listDriveBackups,
    restoreDriveBackup,
    pickBackupFolder,
    pairRequest,
    extensionStatus,
    connectExtension,
    disconnectExtension,
    setExtensionFullAccess,
    checkPendingPair,
    decidePair,
    mode,
    isTauriMode: mode === "tauri",
    exists,
    unlocked,
    needsNewPassword,
    revision,
    items,
    groups,
    createGroup,
    updateGroup,
    deleteGroup,
    moveToGroup,
    loading,
    busy,
    recoveryCode,
    refreshStatus,
    loadItems,
    createVault,
    unlock,
    unlockWithRecovery,
    setNewPassword,
    newRecoveryCode,
    saveRecoveryCode,
    lock,
    saveItem,
    trashItem,
    restoreItem,
    purgeItem,
    emptyTrash,
    toggleFavorite,
    togglePinned,
    reveal,
    totpNow,
    parseOtpauth,
    generatePassword,
    generatePassphrase,
    entropy,
    importFromFile,
    importTotpText,
    exportBackup,
    importBackup,
    dismissRecoveryCode: () => {
      recoveryCode.value = null;
    },
    errMessage,
  };
});

export type { ItemKind };
