// Regenerates pure-utils-golden.json from the TS originals:
//   bun crates/docx-parse/tests/fixtures/generate-pure-utils-golden.ts
// Numbers are f64 bit patterns (hex) so NaN/Infinity/-0 survive JSON;
// xmlText strings are UTF-16 code-unit arrays so lone surrogates survive.
import * as units from '../../../../packages/docx/src/utils/units';
import { xmlText } from '../../../../packages/docx/src/utils/xmlText';
import { sanitizeHref } from '../../../../packages/docx/src/utils/sanitizeHref';

const view = new DataView(new ArrayBuffer(8));
const bits = (n: number) => {
  view.setFloat64(0, n);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};
const utf16 = (s: string) => Array.from({ length: s.length }, (_, i) => s.charCodeAt(i));

// Deterministic PRNG (mulberry32) so the golden file is reproducible.
let state = 0x2_3;
const rand = () => {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const randomMagnitude = () => {
  const scale = [1e-4, 1, 1e2, 1e4, 1e6, 1e9][Math.floor(rand() * 6)];
  return (rand() * 2 - 1) * scale * (rand() < 0.3 ? Math.floor(rand() * 1000) / 8 : 1);
};

const edge = [
  0, -0, 1, -1, 0.5, -0.5, 1.5, -1.5, 2.5, -2.5, 12, 72, 96, 1440, 914400,
  457200, -457200, 1e-7, -1e-7, 0.005, -0.005, 2.675, 123456.789,
  1e15, 1e21, Number.MAX_SAFE_INTEGER, NaN, Infinity, -Infinity,
];
const inputs = [...edge, ...Array.from({ length: 150 }, randomMagnitude)];

const unary: Record<string, (n: number) => number> = {
  emuToPixels: units.emuToPixels,
  pixelsToEmu: units.pixelsToEmu,
  pointsToPixels: units.pointsToPixels,
  twipsToPixels: units.twipsToPixels,
  pixelsToTwips: units.pixelsToTwips,
  emuToTwips: units.emuToTwips,
  twipsToEmu: units.twipsToEmu,
  halfPointsToPixels: units.halfPointsToPixels,
  halfPointsToPoints: units.halfPointsToPoints,
  pointsToHalfPoints: units.pointsToHalfPoints,
  eighthsToPixels: units.eighthsToPixels,
};

const numeric: Record<string, [string, string][]> = {};
for (const [name, fn] of Object.entries(unary)) {
  numeric[name] = inputs.map((n) => [bits(n), bits(fn(n))]);
}
numeric.emuToPixelsNull = [[bits(0), bits(units.emuToPixels(null))]];
numeric.roundPixels = inputs.flatMap((n) =>
  [0, 1, 2, 3, -1, 0.5].map((dp) => [`${bits(n)},${bits(dp)}`, bits(units.roundPixels(n, dp))] as [string, string]),
);
numeric.clamp = inputs.map((n) => {
  const lo = randomMagnitude();
  const hi = lo + Math.abs(randomMagnitude());
  return [`${bits(n)},${bits(lo)},${bits(hi)}`, bits(units.clamp(n, lo, hi))] as [string, string];
});
numeric.clampNaN = [
  [`${bits(NaN)},${bits(0)},${bits(1)}`, bits(units.clamp(NaN, 0, 1))],
  [`${bits(0.5)},${bits(NaN)},${bits(1)}`, bits(units.clamp(0.5, NaN, 1))],
  [`${bits(-0)},${bits(0)},${bits(1)}`, bits(units.clamp(-0, 0, 1))],
  [`${bits(0)},${bits(-0)},${bits(1)}`, bits(units.clamp(0, -0, 1))],
];
const formatPx = inputs.map((n) => [bits(n), units.formatPx(n)] as [string, string]);

const xmlCases = [
  '', 'plain text', '中文測試', 'a\u0000b\u0008c\u0009d\u000Ae\u000Bf\u000Cg\u000Dh\u000Ei\u001Fj',
  '\uD800', '\uDC00', '\uD83D\uDE00', 'x\uD800y', '\uFFFE\uFFFF', '\u007F\u0080\u009F',
  'tab\tnewline\ncr\r', '\u{20000}', 'e\u0301', '\uD800\uD800\uDC00', '\uDC00\uD800',
];
const alphabet = 'ab \t\n\u0000\u0007\u000B\u001F\uFFFE\uFFFF中文\uD83D\uDE00\uD800\uDC00';
for (let i = 0; i < 100; i++) {
  let s = '';
  const len = Math.floor(rand() * 24);
  for (let j = 0; j < len; j++) s += alphabet[Math.floor(rand() * alphabet.length)];
  xmlCases.push(s);
}
const xml = xmlCases.map((s) => [utf16(s), utf16(xmlText(s))]);

const hrefCases: (string | null)[] = [
  null, '', 'foo.html', '../chapter.xml', '#section', '//example.test/path',
  'https://example.test', 'http://example.test', 'mailto:a@example.test',
  'tel:+123', 'ftp://example.test', 'javascript:alert(1)', 'JaVaScRiPt:alert(1)',
  'java\tscript:alert(1)', '\x01javascript:alert(1)', 'data:text/html,bad',
  'vbscript:bad', 'file:///tmp/file', '  https://example.test', '\t\nhttps://x',
  'java\nscript:x', 'java\rscript:x', 'HTTPS://EXAMPLE.TEST', 'http:foo',
  'httpsx://example.test', 'a+b-c.d:foo', '1http://x', ':foo', 'foo:bar',
  'mailto:', 'tel:', 'ftp:', ' \t ', '\x00\x1f', 'path:with:colons',
  './rel?x=1#y', 'C:\\windows\\path', 'blob:https://x', 'about:blank',
];
const hrefAlphabet = 'abzAZ09+.-:/\t\n\r\x01 #?';
for (let i = 0; i < 100; i++) {
  let s = '';
  const len = Math.floor(rand() * 20);
  for (let j = 0; j < len; j++) s += hrefAlphabet[Math.floor(rand() * hrefAlphabet.length)];
  hrefCases.push(s);
}
const href = hrefCases.map((s) => [s, sanitizeHref(s) ?? null]);

const golden = { numeric, formatPx, xml, href };
await Bun.write(
  new URL('./pure-utils-golden.json', import.meta.url),
  JSON.stringify(golden),
);
console.log(
  `numeric fns=${Object.keys(numeric).length} formatPx=${formatPx.length} xml=${xml.length} href=${href.length}`,
);
