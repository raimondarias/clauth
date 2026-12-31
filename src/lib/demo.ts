import type { Group, VaultItem } from "./types";

// Sample data for browser preview (`npm run dev` without Tauri).
// These are well-known test values only — never real credentials.
// The demo vault lives in memory only and is never persisted.
function item(partial: Partial<VaultItem> & Pick<VaultItem, "id" | "kind" | "title">): VaultItem {
  const now = Math.floor(Date.now() / 1000);
  return {
    username: undefined,
    password: undefined,
    url: undefined,
    notes: undefined,
    tags: [],
    folder: undefined,
    favorite: false,
    deletedAt: undefined,
    totp: undefined,
    hasPassword: !!partial.password || !!partial.cardNumber,
    hasTotp: !!partial.totp?.secret,
    createdAt: now - 86400,
    updatedAt: now - 3600,
    ...partial,
  };
}

export function seedDemoGroups(): Group[] {
  return [
    { name: "Work", color: "blue", icon: "briefcase" },
    { name: "Personal", color: "green", icon: "home" },
    { name: "Finance", color: "amber", icon: "banknote" },
  ];
}

export function seedDemoItems(): VaultItem[] {
  return [
    item({
      id: "demo-1",
      kind: "login",
      title: "GitHub",
      username: "octocat@example.com",
      password: "demo-only-not-a-real-password!",
      url: "https://github.com",
      tags: ["dev", "work"],
      folder: "Work",
      favorite: true,
      totp: {
        secret: "JBSWY3DPEHPK3PXP",
        issuer: "GitHub",
        account: "octocat@example.com",
        digits: 6,
        period: 30,
        algorithm: "SHA1",
      },
    }),
    item({
      id: "demo-2",
      kind: "login",
      title: "Proton Mail",
      username: "user@proton.me",
      password: "correct-horse-battery-staple-demo",
      url: "https://mail.proton.me",
      tags: ["email"],
      favorite: true,
    }),
    item({
      id: "demo-3",
      kind: "totp",
      title: "Google",
      tags: ["email", "personal"],
      folder: "Personal",
      totp: {
        secret: "JBSWY3DPEHPK3PXP",
        issuer: "Google",
        account: "user@gmail.com",
        digits: 6,
        period: 30,
        algorithm: "SHA1",
      },
    }),
    item({
      id: "demo-4",
      kind: "login",
      title: "Amazon",
      username: "shopper@example.com",
      password: "Tr0ub4dor&3-demo",
      url: "https://www.amazon.com",
      tags: ["shopping"],
    }),
    item({
      id: "demo-8",
      kind: "login",
      title: "Old forum",
      username: "octocat",
      password: "demo123",
    }),
    item({
      id: "demo-9",
      kind: "login",
      title: "Netflix",
      username: "shopper@example.com",
      password: "Tr0ub4dor&3-demo",
    }),
    item({
      id: "demo-5",
      kind: "card",
      title: "Visa •• 4242",
      cardNumber: "4242 4242 4242 4242",
      cardExpiry: "12/28",
      cardCvc: "123",
      notes: "Demo test card (Stripe test number). Not a real card.",
      tags: ["finance"],
      folder: "Finance",
    }),
    item({
      id: "demo-6",
      kind: "note",
      title: "Wi-Fi & router notes",
      notes: "Router admin is on the LAN gateway. Demo note — replace with your own.\nGuest network password is rotated monthly.",
      tags: ["home"],
    }),
    item({
      id: "demo-7",
      kind: "totp",
      title: "AWS Root",
      tags: ["dev", "work"],
      folder: "Work",
      totp: {
        secret: "JBSWY3DPEHPK3PXQ",
        issuer: "Amazon AWS",
        account: "root@company.example",
        digits: 6,
        period: 30,
        algorithm: "SHA1",
      },
    }),
  ];
}
