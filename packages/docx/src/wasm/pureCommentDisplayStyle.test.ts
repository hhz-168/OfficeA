import { beforeAll, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  commentBodyText,
  getAvatarColor,
  getCommentSemanticId,
  getCommentText,
  getInitials,
  getReviewColor,
  getRichCommentText,
  truncateText,
} from './pureCommentDisplay';
import { getStylePreviewProps, resolveParagraphStyleOptions } from './pureStylePreview';
import { preloadPureUtilsWasm } from './pureUtils';
import { engineKind } from './engineParse';

// Boundary parity: the frozen batch-5 golden sections for comment
// display + style preview (generated from the TS originals, now
// shims) replayed through the real wasm boundary. Run with
// `bun test --isolate` like the other wasm routing tests. The golden
// must not be regenerated from Rust/facade output; the font-picker
// sections replay in their own batch.
type Golden = {
  commentBody: { body: unknown; absent: boolean; commentBody: string; commentText: string }[];
  rich: { content: unknown; blockContent: unknown; blockAbsent: boolean; expected: string }[];
  initials: { name: string; expected: number[] }[];
  avatar: { name: string; expected: string }[];
  review: {
    name: string | null;
    color: string | null;
    paletteIndex: string | null;
    expected: string | null;
  }[];
  semantic: { id: { str?: string; num?: string }; expected: string }[];
  truncate: { text: string; maxLength: string | null; expected: number[] }[];
  stylePreview: {
    input: {
      styleId: string;
      fontSize: string | null;
      bold: boolean | null;
      italic: boolean | null;
      color: string | null;
    };
    expected: Record<string, string>;
  }[];
  resolveStyles: {
    styles: EncodedStyle[] | null;
    absent: boolean;
    expected: {
      styleId: string;
      name: string;
      priority: string;
      fontSize: string | null;
      bold: boolean | null;
      italic: boolean | null;
      color: string | null;
    }[];
  }[];
};
type EncodedStyle = {
  styleId: string;
  name: string | null;
  type: string | null;
  qFormat: boolean | null;
  hidden: boolean | null;
  semiHidden: boolean | null;
  uiPriority: string | null;
  rPr: {
    fontSize: string | null;
    bold: boolean | null;
    italic: boolean | null;
    colorRgb: string | null;
  } | null;
};

const golden = JSON.parse(
  readFileSync(
    resolve(
      import.meta.dir,
      '../../../../crates/docx-parse/tests/fixtures/comment-style-fontpicker-golden.json'
    ),
    'utf8'
  )
) as Golden;

const view = new DataView(new ArrayBuffer(8));
const bits = (value: number): string => {
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};
const fromBits = (hex: string): number => {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
};
const units = (s: string): number[] =>
  Array.from({ length: s.length }, (_, i) => s.charCodeAt(i));

beforeAll(async () => {
  if (engineKind !== 'native') {
    await preloadPureUtilsWasm(
      new Uint8Array(readFileSync(resolve(import.meta.dir, 'generated/parse/docx_parse_bg.wasm')))
    );
  }
});

test('comment display matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.commentBody) {
    const body = c.absent ? undefined : c.body;
    expect(commentBodyText(body)).toBe(c.commentBody);
    expect(getCommentText(body as never)).toBe(c.commentText);
    checked++;
  }
  for (const c of golden.rich) {
    expect(
      getRichCommentText({
        content: c.content,
        blockContent: c.blockAbsent ? undefined : c.blockContent,
      } as never)
    ).toBe(c.expected);
    checked++;
  }
  for (const c of golden.initials) {
    expect(units(getInitials(c.name))).toEqual(c.expected);
    checked++;
  }
  for (const c of golden.avatar) {
    expect(getAvatarColor(c.name)).toBe(c.expected);
    checked++;
  }
  for (const c of golden.review) {
    expect<string | null>(
      getReviewColor({
        name: c.name ?? undefined,
        color: c.color ?? undefined,
        paletteIndex: c.paletteIndex === null ? undefined : fromBits(c.paletteIndex),
      }) ?? null
    ).toBe(c.expected);
    checked++;
  }
  for (const c of golden.semantic) {
    expect(
      getCommentSemanticId(c.id.num !== undefined ? fromBits(c.id.num) : (c.id.str as string))
    ).toBe(c.expected);
    checked++;
  }
  for (const c of golden.truncate) {
    expect(
      units(truncateText(c.text, c.maxLength === null ? undefined : fromBits(c.maxLength)))
    ).toEqual(c.expected);
    checked++;
  }
  expect(checked).toBe(836);
});

test('style preview matches the frozen golden through the wasm boundary', () => {
  let checked = 0;
  for (const c of golden.stylePreview) {
    expect(
      getStylePreviewProps({
        styleId: c.input.styleId,
        fontSize: c.input.fontSize === null ? undefined : fromBits(c.input.fontSize),
        bold: c.input.bold ?? undefined,
        italic: c.input.italic ?? undefined,
        color: c.input.color ?? undefined,
      })
    ).toEqual(c.expected as never);
    checked++;
  }
  for (const c of golden.resolveStyles) {
    const styles =
      c.absent || c.styles === null
        ? undefined
        : c.styles.map((s) => ({
            styleId: s.styleId,
            name: s.name ?? undefined,
            type: s.type ?? undefined,
            qFormat: s.qFormat ?? undefined,
            hidden: s.hidden ?? undefined,
            semiHidden: s.semiHidden ?? undefined,
            uiPriority: s.uiPriority === null ? undefined : fromBits(s.uiPriority),
            rPr:
              s.rPr === null
                ? undefined
                : {
                    fontSize: s.rPr.fontSize === null ? undefined : fromBits(s.rPr.fontSize),
                    bold: s.rPr.bold ?? undefined,
                    italic: s.rPr.italic ?? undefined,
                    color: s.rPr.colorRgb === null ? undefined : { rgb: s.rPr.colorRgb },
                  },
          }));
    const actual = resolveParagraphStyleOptions(styles as never).map((o) => ({
      styleId: o.styleId,
      name: o.name,
      priority: bits(o.priority),
      fontSize: o.fontSize === undefined ? null : bits(o.fontSize),
      bold: o.bold ?? null,
      italic: o.italic ?? null,
      color: o.color ?? null,
    }));
    // NaN priorities compare by bit pattern, as encoded in the golden.
    expect(
      actual.map((o) => ({
        ...o,
        priority: Number.isNaN(fromBits(o.priority)) ? 'nan' : o.priority,
        fontSize:
          o.fontSize !== null && Number.isNaN(fromBits(o.fontSize)) ? 'nan' : o.fontSize,
      }))
    ).toEqual(
      c.expected.map((o) => ({
        ...o,
        priority: Number.isNaN(fromBits(o.priority)) ? 'nan' : o.priority,
        fontSize:
          o.fontSize !== null && Number.isNaN(fromBits(o.fontSize)) ? 'nan' : o.fontSize,
      }))
    );
    checked++;
  }
  expect(checked).toBe(1316);
});
