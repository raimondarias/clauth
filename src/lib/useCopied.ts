import { onBeforeUnmount, ref } from "vue";

/** Remembers which control just copied, so it can show a check mark. */
export function useCopied(ms = 1400) {
  const copied = ref<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function run(key: string, copy: () => Promise<boolean>) {
    if (!(await copy())) return;
    if (timer) clearTimeout(timer);
    copied.value = key;
    timer = setTimeout(() => (copied.value = null), ms);
  }

  onBeforeUnmount(() => {
    if (timer) clearTimeout(timer);
  });

  return { copied, run };
}
