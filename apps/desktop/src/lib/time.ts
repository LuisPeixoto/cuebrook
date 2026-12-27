/** Milliseconds of a time that someone wrote: "1:02", "00:14:32,480" or "14:32.5". Null when it is not one. */
export function parseTime(text: string): number | null {
  const found = text.trim().match(/^(?:(\d{1,3}):)?(?:(\d{1,3}):)?(\d{1,5})(?:[.,](\d{1,3}))?$/);
  if (!found) return null;
  const [, first, second, seconds, rest = ""] = found;
  const [hours, minutes] = second === undefined ? [0, Number(first ?? 0)] : [Number(first), Number(second)];
  // With minutes before them, seconds go up to 59, and so do minutes after hours.
  if ((first !== undefined && Number(seconds) > 59) || (second !== undefined && minutes > 59)) return null;
  return ((hours * 60 + minutes) * 60 + Number(seconds)) * 1000 + Number(rest.padEnd(3, "0"));
}
