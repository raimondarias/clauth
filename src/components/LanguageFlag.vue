<script setup lang="ts">
import { computed } from "vue";
import gb from "flag-icons/flags/4x3/gb.svg?url";
import es from "flag-icons/flags/4x3/es.svg?url";
import cn from "flag-icons/flags/4x3/cn.svg?url";
import ind from "flag-icons/flags/4x3/in.svg?url";
import sa from "flag-icons/flags/4x3/sa.svg?url";
import br from "flag-icons/flags/4x3/br.svg?url";
import fr from "flag-icons/flags/4x3/fr.svg?url";
import ru from "flag-icons/flags/4x3/ru.svg?url";
import de from "flag-icons/flags/4x3/de.svg?url";
import jp from "flag-icons/flags/4x3/jp.svg?url";
import kr from "flag-icons/flags/4x3/kr.svg?url";
import it from "flag-icons/flags/4x3/it.svg?url";

const FLAGS: Record<string, string> = { gb, es, cn, in: ind, sa, br, fr, ru, de, jp, kr, it };

const props = defineProps<{ flag: string }>();
const src = computed(() => FLAGS[props.flag] ?? FLAGS.gb);
</script>

<template>
  <img
    :src="src"
    alt=""
    aria-hidden="true"
    class="h-4 w-[21px] shrink-0 rounded-[2px] object-cover shadow-[0_0_0_1px_rgb(255_255_255/0.14)]"
  />
</template>
