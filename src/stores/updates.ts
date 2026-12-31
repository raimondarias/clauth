import { defineStore } from "pinia";
import { ref } from "vue";
import { isMobile, isTauri, tauriUpdateCheck, tauriUpdateInstall, type AvailableUpdate } from "@/lib/api";
import { toast } from "@/lib/toast";
import { translate } from "@/lib/i18n";
import { translateError } from "@/lib/errors";

/** Desktop app updates; phones are updated by their store. */
export const useUpdatesStore = defineStore("updates", () => {
  const supported = isTauri && !isMobile;
  const available = ref<AvailableUpdate | null>(null);
  const busy = ref<"checking" | "installing" | null>(null);
  const message = ref("");

  /** `quiet` is the check at startup: it only speaks up if there is news. */
  async function check({ quiet = false } = {}) {
    if (!supported || busy.value) return;
    busy.value = "checking";
    message.value = "";
    try {
      available.value = await tauriUpdateCheck();
      if (!available.value) message.value = quiet ? "" : translate("updates.upToDate");
      else if (quiet) toast(translate("updates.availableToast", { version: available.value.version }), "info");
    } catch (e) {
      if (!quiet) message.value = translateError(String(e));
    } finally {
      busy.value = null;
    }
  }

  async function install() {
    if (!supported || busy.value) return;
    busy.value = "installing";
    message.value = "";
    try {
      await tauriUpdateInstall();
    } catch (e) {
      message.value = translateError(String(e));
    } finally {
      busy.value = null;
    }
  }

  return { supported, available, busy, message, check, install };
});
