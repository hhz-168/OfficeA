/**
 * Resident WASM facade for the Rust style-preview helpers
 * (`style_preview.rs`, D7 follow-up). Browser sync calls need
 * `preloadPureUtilsWasm()` first (hard fail, no TS fallback); Node/Bun
 * disk-init via `ensure()`. Constants stay TS; numbers that may be
 * NaN/Infinity/-0 cross as f64 or bit-pattern hex. Lone surrogates in
 * style ids/names/colors cross as U+FFFD; non-string `name`/`styleId`
 * values are treated as absent/empty.
 */

import { pureUtilsGlue } from './pureUtils';
import type { Style } from '../types/document';

type StylePreviewExports = {
  pure_get_style_preview_props_json(
    styleId: string,
    hasFontSize: boolean,
    fontSize: number,
    boldState: number,
    italicState: number,
    hasColor: boolean,
    color: string
  ): string;
  pure_resolve_paragraph_style_options_json(stylesJson: string, absent: boolean): string;
};

let capabilityChecked = false;

function styleGlue(): StylePreviewExports {
  const glue = pureUtilsGlue() as unknown as StylePreviewExports;
  if (!capabilityChecked) {
    if (typeof glue.pure_get_style_preview_props_json !== 'function') {
      throw new Error(
        'Style preview wasm exports are missing (pure_get_style_preview_props_json); the wasm ' +
          'asset and JS glue appear to come from different versions — align the package ' +
          'version or refresh the asset cache'
      );
    }
    capabilityChecked = true;
  }
  return glue;
}

/**
 * Inline preview style for a paragraph-style dropdown item.
 * @public
 */
export interface StylePreviewProps {
  fontSize: string;
  lineHeight: string;
  fontWeight?: 'bold';
  fontStyle?: 'italic';
  color?: string;
}

/**
 * A resolved paragraph-style option (document order, with extracted visual
 * fields). Adapters add their own localized label on top of `name`.
 * @public
 */
export interface ResolvedStyleOption {
  styleId: string;
  name: string;
  priority: number;
  fontSize?: number;
  bold?: boolean;
  italic?: boolean;
  color?: string;
}

/** Dropdown preview sizes (px) for well-known styles, matching Google Docs. @public */
export const STYLE_PREVIEW_SIZES: Record<string, number> = {
  Title: 26,
  Subtitle: 18,
  Heading1: 24,
  Heading2: 18,
  Heading3: 16,
  Heading4: 14,
  Heading5: 13,
  Heading6: 13,
  Normal: 14,
};

/** Styles rendered bold in the dropdown preview by default. @public */
export const STYLE_DEFAULT_BOLD: ReadonlySet<string> = new Set([
  'Title',
  'Heading1',
  'Heading2',
  'Heading3',
]);

/** Default preview text color (hex, no `#`) for styles that don't set one. @public */
export const STYLE_DEFAULT_COLOR: Record<string, string> = { Subtitle: '666666' };

/** Google-Docs heading preview color. @public */
export const HEADING_COLOR = '#4a6c8c';

const view = new DataView(new ArrayBuffer(8));
function bits(value: number): string {
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
}
function fromBits(hex: string): number {
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
}

function triState(value: boolean | undefined): number {
  return value == null ? -1 : value ? 1 : 0;
}

/**
 * Build the inline preview style for a style option. `fontSize` is in
 * half-points (OOXML); known styles use {@link STYLE_PREVIEW_SIZES} instead.
 * @public
 */
export function getStylePreviewProps(input: {
  styleId: string;
  fontSize?: number;
  bold?: boolean;
  italic?: boolean;
  color?: string;
}): StylePreviewProps {
  const json = styleGlue().pure_get_style_preview_props_json(
    input.styleId,
    input.fontSize != null,
    input.fontSize ?? 0,
    triState(input.bold),
    triState(input.italic),
    input.color != null,
    input.color ?? ''
  );
  return JSON.parse(json) as StylePreviewProps;
}

/**
 * Filter the document's styles to the visible paragraph styles, extract their
 * visual fields, and sort by UI priority — the list a toolbar style picker
 * shows. Returns `[]` when there are no styles (adapters fall back to presets).
 * @public
 */
export function resolveParagraphStyleOptions(styles: Style[] | undefined): ResolvedStyleOption[] {
  const encoded =
    styles === undefined
      ? ''
      : JSON.stringify(
          styles.map((s) => ({
            styleId: typeof s.styleId === 'string' ? s.styleId : null,
            name: typeof s.name === 'string' ? s.name : null,
            type: typeof s.type === 'string' ? s.type : null,
            qFormat: !!s.qFormat,
            hidden: !!s.hidden,
            semiHidden: !!s.semiHidden,
            uiPriority: s.uiPriority == null ? null : bits(s.uiPriority),
            rPr:
              s.rPr == null
                ? null
                : {
                    fontSize: s.rPr.fontSize == null ? null : bits(s.rPr.fontSize),
                    bold: s.rPr.bold ?? null,
                    italic: s.rPr.italic ?? null,
                    colorRgb:
                      typeof s.rPr.color?.rgb === 'string' ? s.rPr.color.rgb : null,
                  },
          }))
        );
  const json = styleGlue().pure_resolve_paragraph_style_options_json(
    encoded,
    styles === undefined
  );
  const options = JSON.parse(json) as {
    styleId: string;
    name: string;
    priority: string;
    fontSize: string | null;
    bold: boolean | null;
    italic: boolean | null;
    color: string | null;
  }[];
  return options.map((option) => ({
    styleId: option.styleId,
    name: option.name,
    priority: fromBits(option.priority),
    fontSize: option.fontSize === null ? undefined : fromBits(option.fontSize),
    bold: option.bold ?? undefined,
    italic: option.italic ?? undefined,
    color: option.color ?? undefined,
  }));
}
