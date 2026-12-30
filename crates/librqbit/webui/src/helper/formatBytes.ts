import { t } from "../i18n";

const sizes = [
  t("units.bytes"),
  t("units.kb"),
  t("units.mb"),
  t("units.gb"),
  t("units.tb"),
  t("units.pb"),
];

export function formatBytes(bytes: number): string {
  if (bytes === 0) return `0 ${sizes[0]}`;

  const k = 1024;

  const i = Math.floor(Math.log(bytes) / Math.log(k));

  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + " " + sizes[i];
}
