import { createInstance } from "i18next";
import { initReactI18next } from "react-i18next";
import type english from "./en.json";

declare module "i18next" {
  interface CustomTypeOptions {
    resources: { translation: typeof english };
  }
}

// Try each preference and its parents (e.g. zh-Hant-TW -> zh-Hant -> zh)
// before moving on to the user's next language.
function selectLanguage(available: string[], preferred: readonly string[]) {
  for (const tag of preferred) {
    const parts = tag.toLowerCase().split("-");
    while (parts.length) {
      const candidate = parts.join("-");
      const match = available.find((lang) => lang.toLowerCase() === candidate);
      if (match) return match;
      parts.pop();
    }
  }
  return "en";
}

export function createI18n(
  files: Record<string, Record<string, unknown>>,
  preferred: readonly string[],
) {
  const resources = Object.fromEntries(
    Object.entries(files).map(([path, translation]) => {
      const tag = path.slice("./locales/".length, -".json".length);
      return [Intl.getCanonicalLocales(tag)[0], { translation }];
    }),
  );
  const i18n = createInstance();
  // Static labels (sort columns, units) need translations at module evaluation.
  void i18n.use(initReactI18next).init({
    resources,
    lng: selectLanguage(Object.keys(resources), preferred),
    fallbackLng: "en",
    initAsync: false,
    returnEmptyString: false,
    interpolation: { escapeValue: false }, // React escapes text.
  });
  return i18n;
}
