import { createI18n } from "./locales/setup";

// Both clients embed their assets. Keep locales in the main bundle so the
// HTTP server doesn't need new routes and Desktop can start offline.
const files = import.meta.glob<Record<string, unknown>>("./locales/*.json", {
  eager: true,
  import: "default",
});
const i18n = createI18n(files, navigator.languages);
document.documentElement.lang = i18n.language;
export const t = i18n.t;
