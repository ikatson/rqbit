import assert from "node:assert/strict";
import test from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { Trans } from "react-i18next";
import english from "../src/locales/en.json" with { type: "json" };
import { createI18n } from "../src/locales/setup.ts";

// Test markers, not bundled translations.
const files = {
  "./locales/en.json": english,
  "./locales/zh-Hant.json": { action: { add: "SCRIPT" } },
  "./locales/ru.json": {
    action: { add: "BASE", cancel: "" },
    files: {
      selected_one: "ONE {{count}}",
      selected_few: "FEW {{count}}",
      selected_many: "MANY {{count}}",
    },
  },
  "./locales/ru-RU.json": { action: { add: "REGION" } },
  "./locales/pt-br.json": { action: { add: "CANONICAL" } },
};

test("normalizes the case of regional filenames", () => {
  const { t, language } = createI18n(files, ["pt-BR"]);
  assert.equal(language, "pt-BR");
  assert.equal(t("action.add"), "CANONICAL");
});

test("uses preferences in order and matches region, script and language", () => {
  assert.equal(createI18n(files, ["ru-ru"]).t("action.add"), "REGION");
  assert.equal(createI18n(files, ["zh-Hant-TW"]).t("action.add"), "SCRIPT");
  assert.equal(
    createI18n(files, ["de", "ru-KZ", "en"]).t("action.add"),
    "BASE",
  );
});

test("unknown locales and missing or empty messages fall back to English", () => {
  assert.equal(createI18n(files, ["es"]).language, "en");
  assert.equal(createI18n(files, []).language, "en");
  const { t } = createI18n(files, ["ru"]);
  assert.equal(t("action.cancel"), "Cancel");
  assert.equal(t("desktop.downloadFolder"), "Default download folder");
  assert.equal(
    t("dialog.deleteError", { count: 2 }),
    "Failed to delete 2 torrents",
  );
});

test("uses the selected locale's plural rules and interpolates values", () => {
  const { t } = createI18n(files, ["ru-RU"]);
  assert.equal(t("files.selected", { count: 21 }), "ONE 21");
  assert.equal(t("files.selected", { count: 22 }), "FEW 22");
  assert.equal(t("files.selected", { count: 25 }), "MANY 25");
});

test("React receives the same catalog and preserves inline code", () => {
  createI18n(files, ["en"]);
  const help = createElement(Trans, {
    i18nKey: "config.help",
    components: { code: createElement("code") },
    values: { command: "rqbit --help" },
  });
  assert.equal(
    renderToStaticMarkup(help),
    "Run <code>rqbit --help</code> to see all available options.",
  );
});
