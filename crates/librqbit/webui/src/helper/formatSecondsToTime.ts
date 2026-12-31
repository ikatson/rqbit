import { t } from "../i18n";

const units = {
  days: t("time.days"),
  hours: t("time.hours"),
  minutes: t("time.minutes"),
  seconds: t("time.seconds"),
};

export function formatSecondsToTime(seconds: number): string {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const remainingSeconds = seconds % 60;

  const formatUnit = (value: number, unit: string) =>
    value > 0 ? `${value}${unit}` : "";

  if (days > 0) {
    return `${formatUnit(days, units.days)} ${formatUnit(hours, units.hours)} ${formatUnit(minutes, units.minutes)}`.trim();
  } else if (hours > 0) {
    return `${formatUnit(hours, units.hours)} ${formatUnit(minutes, units.minutes)}`.trim();
  } else if (minutes > 0) {
    return `${formatUnit(minutes, units.minutes)} ${formatUnit(remainingSeconds, units.seconds)}`.trim();
  } else {
    return `${formatUnit(remainingSeconds, units.seconds)}`.trim();
  }
}
