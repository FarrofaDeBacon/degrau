const KNOWN_ERROR_TAGS = new Set<string>([
  "carry",
  "borrow",
  "times_table_2",
  "times_table_3",
  "times_table_4",
  "times_table_5",
  "times_table_6",
  "times_table_7",
  "times_table_8",
  "times_table_9",
  "remainder",
  "place_value",
  "multiples",
  "lcm",
  "gcd",
  "equiv",
  "simplify",
  "frac_same_den",
  "mixed",
  "frac_lcm",
  "frac_mul",
  "frac_div",
  "not_simplified",
  "decimal_fraction",
  "decimal_add",
  "decimal_shift",
  "decimal_mul",
  "decimal_div",
  "percent_convert",
  "percent_of",
  "percent_rate",
  "percent_change",
  "percent_inverse",
  "power",
  "root",
  "order_ops",
  "pythagoras",
  "other",
]);

export function resolveErrorTagKey(tag: string): string {
  return KNOWN_ERROR_TAGS.has(tag) ? tag : "other";
}

export function formatLocalDayShort(localDay: number): string {
  const day = String(localDay % 100).padStart(2, "0");
  const month = String(Math.floor((localDay % 10000) / 100)).padStart(2, "0");
  return `${day}/${month}`;
}

export function formatLocalDayFull(localDay: number): string {
  const year = Math.floor(localDay / 10000);
  const month = String(Math.floor((localDay % 10000) / 100)).padStart(2, "0");
  const day = String(localDay % 100).padStart(2, "0");
  return `${day}/${month}/${year}`;
}

export function formatCountdownMmSs(totalSeconds: number): string {
  const safe = Math.max(0, Math.ceil(totalSeconds));
  const minutes = Math.floor(safe / 60);
  const seconds = safe % 60;
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}

export function formatAvgSecondsFromMillis(avgMillis: number): string {
  const tenths = Math.floor((avgMillis + 50) / 100);
  const whole = Math.floor(tenths / 10);
  const frac = tenths % 10;
  return `${whole},${frac}`;
}

export function formatMinutesFromSeconds(totalSeconds: number): number {
  if (totalSeconds <= 0) return 0;
  return Math.max(1, Math.floor((totalSeconds + 30) / 60));
}

export function formatElapsedMs(elapsedMs: number | null): string | null {
  if (elapsedMs === null) return null;
  const tenths = Math.floor((elapsedMs + 50) / 100);
  const whole = Math.floor(tenths / 10);
  const frac = tenths % 10;
  return `${whole},${frac} s`;
}
