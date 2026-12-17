export function bytes(value: number): string {
  if (value > 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value > 1_000) return `${Math.round(value / 1_000)} ko`;
  return `${value} o`;
}
