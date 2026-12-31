import {
  Banknote,
  Briefcase,
  Code,
  CreditCard,
  Folder,
  Gamepad2,
  Globe,
  GraduationCap,
  Heart,
  House,
  Mail,
  Plane,
  Server,
  Shield,
  ShoppingBag,
  User,
} from "lucide-vue-next";
import type { Component } from "vue";

/** Stored by key, so the palette can be retuned without touching vaults. */
export const GROUP_COLORS: Record<string, string> = {
  violet: "#a29cff",
  blue: "#60a5fa",
  cyan: "#22d3ee",
  green: "#3ddc97",
  amber: "#fbbf24",
  orange: "#fb923c",
  rose: "#fb7185",
  pink: "#e879f9",
};

export const GROUP_ICONS: Record<string, Component> = {
  folder: Folder,
  briefcase: Briefcase,
  home: House,
  user: User,
  banknote: Banknote,
  "credit-card": CreditCard,
  gamepad: Gamepad2,
  "shopping-bag": ShoppingBag,
  globe: Globe,
  mail: Mail,
  code: Code,
  heart: Heart,
  plane: Plane,
  "graduation-cap": GraduationCap,
  server: Server,
  shield: Shield,
};

export const DEFAULT_ICON = "folder";

export function defaultColor(name: string): string {
  const keys = Object.keys(GROUP_COLORS);
  let hash = 0;
  for (const ch of name.trim().toLowerCase()) hash = (hash * 31 + ch.codePointAt(0)!) >>> 0;
  return keys[hash % keys.length];
}

/** CSS color of a stored key; unknown keys fall back to the violet accent. */
export function groupColor(key: string): string {
  return GROUP_COLORS[key] ?? GROUP_COLORS.violet;
}

export function groupIcon(key: string): Component {
  return GROUP_ICONS[key] ?? Folder;
}
