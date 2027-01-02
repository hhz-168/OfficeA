/* tslint:disable */
/* eslint-disable */

/**
 * wasm compatibility wrapper. Resident engine users call
 * [`build_display_list_value`] and keep the typed result.
 */
export function build_display_list_json(input: string): string;

/**
 * Drop every registered measurement font (ids restart at 0). Callers must
 * re-register before the next `measure_paragraph_json`.
 */
export function clear_measure_fonts(): void;

/**
 * wasm wrapper over [`session::close_display_list`]: drop a handle so its
 * parsed display list is freed. Idempotent.
 */
export function close_display_list(handle: number): void;

/**
 * Decodes TIFF bytes to PNG bytes for browsers without a TIFF decoder.
 */
export function decodeTiffPng(data: Uint8Array): Uint8Array;

/**
 * wasm wrapper over [`hit::hit_test_json`]: display-list JSON + page-local
 * point in, document position (or `null`) as JSON out.
 */
export function hit_test_json(display_list: string, page_index: number, x: number, y: number): string;

/**
 * wasm wrapper over [`session::hit_test_regions_by_handle`]: region-aware hit
 * test against a stored display list. `Err` on an unknown/closed handle so the
 * caller can fall back to [`hit_test_regions_json`].
 */
export function hit_test_regions_by_handle(handle: number, page_index: number, x: number, y: number): string;

/**
 * wasm wrapper over [`hit::hit_test_regions_json`]: region-aware hit test —
 * `{"region":"body"|"header"|"footer"|"footnote"|"endnote","rId"?,"noteId"?,`
 * `"pos":n|null,"target":"text"|"image"|"none"}` (or `"null"` for an
 * out-of-range page). The plain `hit_test_json` export stays body-only.
 */
export function hit_test_regions_json(display_list: string, page_index: number, x: number, y: number): string;

/**
 * wasm panics abort, so a trap reaches JS as a bare `RuntimeError:
 * unreachable executed`. Log the panic first so it stays diagnosable. Runs on
 * module init for every wasm core that links this crate (layout and edit).
 */
export function install_panic_hook(): void;

/**
 * wasm wrapper over [`layout_to_json`].
 */
export function layout_document_json(input: string): string;

/**
 * Measures a paragraph: measurement input JSON in, `ParagraphExtent` JSON
 * out. An `Err` whose message starts with `"UNSUPPORTED"` means the caller
 * must fall back to browser measurement for that block.
 */
export function measure_paragraph_json(input: string): string;

/**
 * wasm wrapper over [`session::open_display_list`]: parse a display list once
 * and return a handle the by-handle query exports reuse (no per-query
 * re-parse). The caller frees it with [`close_display_list`]. `Err` on
 * malformed JSON — the caller then stays on the JSON-arg path.
 */
export function open_display_list(display_list: string): number;

/**
 * wasm wrapper over [`ooxml_text::FontStore::outline_glyph_json`]: the outline
 * of a registered font's glyph, in font design units, as JSON:
 * `{"upem":2048,"cmds":[{"t":"M","x":..,"y":..},{"t":"L","x":..,"y":..},
 * {"t":"Q","cx":..,"cy":..,"x":..,"y":..},
 * {"t":"C","c1x":..,"c1y":..,"c2x":..,"c2y":..,"x":..,"y":..},{"t":"Z"}]}`.
 * The canvas caches normal and synthetic-bold outlines separately and scales
 * them by `size/upem`, flipping y at draw time. Blank glyphs have no commands.
 * `synthetic_bold` widens the contours of a regular face that has no bold cut
 * (it does not change metrics); the widened path is lines only.
 */
export function outline_glyph_json(font_id: number, glyph_id: number, synthetic_bold?: boolean | null): string;

export function paragraphPatchWriterVersion(): number;

/**
 * Wasm control-plane entry: safe ZIP -> bounded XML -> typed relationships.
 */
export function parse_docx_relationships(data: Uint8Array): string;

/**
 * Parses an S2 package projection.
 */
export function parse_docx_s2(data: Uint8Array): string;

/**
 * Parses an S3 package projection.
 */
export function parse_docx_s3(data: Uint8Array): string;

/**
 * Parses an S4 package projection.
 */
export function parse_docx_s4(data: Uint8Array): string;

/**
 * Parses an S5 package projection.
 */
export function parse_docx_s5(data: Uint8Array): string;

/**
 * Parses an S6 package projection.
 */
export function parse_docx_s6(data: Uint8Array): string;

/**
 * Parses an S7 package projection.
 */
export function parse_docx_s7(data: Uint8Array): string;

/**
 * Parses an S8 package projection.
 */
export function parse_docx_s8(data: Uint8Array): string;

/**
 * Parses the full document wire in one package pass.
 */
export function parse_docx_s9(data: Uint8Array, options_json: string): string;

/**
 * Focused wasm leaf used by hostile-input and facade tests.
 */
export function parse_relationships_xml(xml: Uint8Array, part_path: string): string;

export function pure_apply_shade(hex: string, shade: number): string;

export function pure_apply_tint(hex: string, tint: number): string;

export function pure_blend_colors(color1_json: string, color2_json: string, ratio: number, theme_json: string): string;

export function pure_build_anchor_maps(input: Float64Array): string;

export function pure_clamp(value: number, min: number, max: number): number;

export function pure_collect_headings_json(tree_json: string): string;

export function pure_colors_equal(color1_json: string, color2_json: string, theme_json: string): boolean;

export function pure_comment_allocator_next(next_id: number): Float64Array;

export function pure_comment_allocator_seed_above(next_id: number, max_id: number): number;

export function pure_comment_body_text_json(body_json: string, absent: boolean): string;

export function pure_compute_split_dialog_defaults(rowspan: number, colspan: number): Float64Array;

export function pure_compute_split_layout(input: Float64Array): Float64Array;

export function pure_create_bullet_list_state(level: number, num_id?: number | null): Float64Array;

export function pure_create_comment_json(id: number, text: string, author_name: string, has_parent: boolean, parent_id: number, epoch_ms: number): string | undefined;

export function pure_create_default_list_state(): Float64Array;

export function pure_create_numbered_list_state(level: number, num_id?: number | null): Float64Array;

export function pure_create_rgb_color(hex: string): string;

export function pure_create_search_pattern_json(search_text: string, match_case: boolean, match_whole_word: boolean, use_regex: boolean): string;

export function pure_create_theme_color(theme_color: string, tint?: number | null, shade?: number | null): string;

export function pure_darken_color(color_json: string, theme_json: string, percent: number): string;

export function pure_deobfuscate_font(data: Uint8Array, font_key: string): Uint8Array;

export function pure_eighths_to_pixels(eighths: number): number;

export function pure_emu_to_pixels(emu?: number | null): number;

export function pure_emu_to_twips(emu: number): number;

export function pure_ensure_hex_prefix(hex: string): string;

export function pure_escape_regex_string_utf16(value: Uint16Array): Uint16Array;

export function pure_exclude_fonts_by_name_json(names_json: string, existing_json: string): string;

export function pure_find_all_matches_utf16(content: Uint16Array, search_text: Uint16Array, match_case: boolean, match_whole_word: boolean): Uint32Array;

export function pure_find_in_document_json(document_json: string, search_text: string, match_case: boolean, match_whole_word: boolean): string;

export function pure_find_in_paragraph_json(paragraph_json: string, search_text: string, match_case: boolean, match_whole_word: boolean, paragraph_index: number): string;

export function pure_format_px(px: number): string;

export function pure_generate_theme_tint_shade_matrix(scheme_json: string): string;

export function pure_get_avatar_color(name: string): string;

export function pure_get_comment_semantic_id_num(comment_id: number): string;

export function pure_get_comment_semantic_id_str(comment_id: string): string;

export function pure_get_comment_text_json(paragraphs_json: string, absent: boolean): string;

export function pure_get_contrasting_color(color_json: string, theme_json: string): string;

export function pure_get_initials_utf16(name: string): Uint16Array;

export function pure_get_match_count_text(has_result: boolean, total_count: number, current_index: number): string;

export function pure_get_next_indent_level(current_level: number): number;

export function pure_get_previous_indent_level(current_level: number): number;

export function pure_get_review_color(has_name: boolean, name: string, has_color: boolean, color: string, has_palette_index: boolean, palette_index: number): string | undefined;

export function pure_get_rich_comment_text_json(content_json: string, content_absent: boolean, block_content_json: string, block_content_absent: boolean): string;

export function pure_get_style_preview_props_json(style_id: string, has_font_size: boolean, font_size: number, bold_state: number, italic_state: number, has_color: boolean, color: string): string;

export function pure_get_theme_color_value(theme_json: string, slot: string): string;

export function pure_get_theme_tint_shade_hex(base_hex: string, kind: string, fraction: number): string;

export function pure_half_points_to_pixels(half_points: number): number;

export function pure_half_points_to_points(half_points: number): number;

export function pure_has_tracked_control_content(tree_json: string): boolean;

export function pure_hex_to_rgb(hex: string): Float64Array;

export function pure_is_any_list_state(is_in_list_strict: boolean): boolean;

export function pure_is_black(color_json: string, theme_json: string): boolean;

export function pure_is_bullet_list_state(state_type?: string | null): boolean;

export function pure_is_empty_search(search_text: string): boolean;

export function pure_is_numbered_list_state(state_type?: string | null): boolean;

export function pure_is_valid_font_key(font_key?: string | null): boolean;

export function pure_is_white(color_json: string, theme_json: string): boolean;

export function pure_lighten_color(color_json: string, theme_json: string, percent: number): string;

export function pure_merge_font_family(target_json: string, source_json: string): string;

export function pure_merge_paragraph_formatting(target_json: string, source_json: string): string | undefined;

export function pure_merge_style_run_formatting(target_json: string, source_json: string): string | undefined;

export function pure_merge_text_formatting(target_json: string, source_json: string): string | undefined;

export function pure_normalize_font_families_json(input_json: string, is_dev: boolean): string;

export function pure_parse_color_string(color_string?: string | null): string | undefined;

export function pure_pixels_to_emu(px: number): number;

export function pure_pixels_to_twips(px: number): number;

export function pure_points_to_half_points(points: number): number;

export function pure_points_to_pixels(points: number): number;

export function pure_redistribute_column_widths(existing: Float64Array, start_col: number, current_span: number, target_span: number): Float64Array;

export function pure_replace_all_in_content_utf16(content: Uint16Array, search_text: Uint16Array, replace_text: Uint16Array, match_case: boolean, match_whole_word: boolean): Uint16Array;

export function pure_replace_first_in_content_utf16(content: Uint16Array, search_text: Uint16Array, replace_text: Uint16Array, match_case: boolean, match_whole_word: boolean, start_index: number): Float64Array;

export function pure_resolve_color(color_json: string, theme_json: string, default_color: string): string;

export function pure_resolve_color_to_hex(color_json: string, theme_json: string): string | undefined;

export function pure_resolve_highlight_color(highlight?: string | null): string;

export function pure_resolve_highlight_to_css(value: string): string;

export function pure_resolve_paragraph_style_options_json(styles_json: string, absent: boolean): string;

export function pure_resolve_shading_color(color_json: string, theme_json: string): string;

export function pure_resolve_theme_color_slot(color_name: string): string | undefined;

export function pure_rgb_to_hex(r: number, g: number, b: number): string;

export function pure_round_pixels(px: number, decimal_places: number): number;

/**
 * Allow/deny verdict for `sanitizeHref`; the facade returns the original
 * href string unchanged when allowed.
 */
export function pure_sanitize_href_allowed(href: string): boolean;

export function pure_select_renderable_fonts_json(names_json: string, embedded_json: string, exclude_json: string, probe_results_json: string): string;

export function pure_sum_column_widths(widths: Float64Array, start: number, span: number): number;

export function pure_toggle_list_type(state_type: string | null | undefined, state_level: number, state_is_in_list_truthy: boolean, target_type?: string | null): Float64Array;

export function pure_truncate_text_utf16(text: string, has_max_length: boolean, max_length: number): Uint16Array;

export function pure_twips_to_emu(twips: number): number;

export function pure_twips_to_pixels(twips: number): number;

export function pure_visit_tracked_control_content(tree_json: string, control: boolean, revision: boolean): Float64Array;

export function pure_xml_text_utf16(value: Uint16Array): Uint16Array;

/**
 * wasm wrapper over [`session::range_rects_by_handle`]: range rects against a
 * stored display list. `Err` on an unknown/closed handle so the caller can
 * fall back to [`range_rects_json`].
 */
export function range_rects_by_handle(handle: number, from: number, to: number): string;

/**
 * wasm wrapper over [`hit::range_rects_json`]: display-list JSON + document range
 * in, JSON array of page-local rects out.
 */
export function range_rects_json(display_list: string, from: number, to: number): string;

/**
 * @internal
 */
export function range_rects_on_pages_by_handle(handle: number, from: number, to: number, first_page: number, last_page: number): string;

/**
 * @internal
 */
export function range_rects_on_pages_json(display_list: string, from: number, to: number, first_page: number, last_page: number): string;

/**
 * wasm wrapper over [`session::range_rects_region_by_handle`]: region-aware
 * range rects against a stored display list. `region` is
 * `"body" | "header" | "footer" | "footnote" | "endnote"`; `part_id` scopes
 * header/footer to one HF part and names the note id for a note region.
 * `Err` on an unknown/closed handle so the caller can fall back to
 * [`range_rects_region_json`].
 */
export function range_rects_region_by_handle(handle: number, region: string, part_id: string, from: number, to: number): string;

/**
 * wasm wrapper over [`hit::range_rects_region_json`]: region-aware range rects.
 * `region` is `"body" | "header" | "footer" | "footnote" | "endnote"`;
 * `part_id` scopes a header/footer to one HF part (empty for body / match-any)
 * and names the note id for a note region. The `from`/`to` refer to that
 * region's doc. The plain `range_rects_json` export stays body-only.
 */
export function range_rects_region_json(display_list: string, region: string, part_id: string, from: number, to: number): string;

/**
 * Register a font for measurement from raw sfnt bytes; returns the font id
 * that `measure_paragraph_json` inputs reference in their `fontChains`.
 * Malformed bytes (attacker-controlled embedded fonts) are rejected as an
 * error at this boundary, mirroring `FontStore::register`.
 */
export function register_measure_font(bytes: Uint8Array): number;

/**
 * Register a measurement view of `base` carrying the vertical metrics and
 * advance pitch Word measures `requested_family` with, and return its id;
 * returns `base` unchanged for a family with no known metrics. Hosts call
 * this for a face they substituted, and put the result at the head of that
 * family's chain. Pagination, the display list and glyph outlines all read
 * this one store, so a widened view measures and paints at one pitch.
 */
export function register_substitute_measure_font(base: number, requested_family: string): number;

/**
 * Serializes an S10 request.
 */
export function serialize_docx_s10(request_json: string): string;

/**
 * Serializes an S11 request.
 */
export function serialize_docx_s11(request_json: string): string;

/**
 * Serializes an S12 request.
 */
export function serialize_docx_s12(request_json: string): string;

/**
 * wasm wrapper over [`session::update_display_list`]: apply a page-delta
 * update to a stored display list so an incremental rebuild re-parses only
 * its changed pages. `Err` closes the handle first, so the caller's fallback
 * (a fresh [`open_display_list`]) can never race a half-updated list.
 */
export function update_display_list(handle: number, update: string): void;

export function vertical_move_by_handle(handle: number, position: number, direction: string, goal_x: number): string;

export function vertical_move_json(display_list: string, position: number, direction: string, goal_x: number): string;

/**
 * Writes a DOCX from a typed model and original package.
 */
export function write_docx_s13_wasm(request_json: string, original_docx: Uint8Array): Uint8Array;

/**
 * [`write_docx_s13_wasm`], framing save diagnostics ahead of the package
 * bytes: `u64 LE warnings_len || warnings_json || docx_bytes`.
 */
export function write_docx_s13_wasm_with_warnings(request_json: string, original_docx: Uint8Array): Uint8Array;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly __externref_table_alloc: () => number;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_start: () => void;
    readonly build_display_list_json: (a: number, b: number) => [number, number, number, number];
    readonly clear_measure_fonts: () => [number, number];
    readonly close_display_list: (a: number) => void;
    readonly decodeTiffPng: (a: number, b: number) => [number, number, number, number];
    readonly hit_test_json: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly hit_test_regions_by_handle: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly hit_test_regions_json: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly install_panic_hook: () => void;
    readonly layout_document_json: (a: number, b: number) => [number, number, number, number];
    readonly measure_paragraph_json: (a: number, b: number) => [number, number, number, number];
    readonly memory: WebAssembly.Memory;
    readonly open_display_list: (a: number, b: number) => [number, number, number];
    readonly outline_glyph_json: (a: number, b: number, c: number) => [number, number, number, number];
    readonly paragraphPatchWriterVersion: () => number;
    readonly parse_docx_relationships: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s2: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s3: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s4: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s5: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s6: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s7: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s8: (a: number, b: number) => [number, number, number, number];
    readonly parse_docx_s9: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly parse_relationships_xml: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly pure_apply_shade: (a: number, b: number, c: number) => [number, number];
    readonly pure_apply_tint: (a: number, b: number, c: number) => [number, number];
    readonly pure_blend_colors: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly pure_build_anchor_maps: (a: number, b: number) => [number, number];
    readonly pure_clamp: (a: number, b: number, c: number) => number;
    readonly pure_collect_headings_json: (a: number, b: number) => [number, number];
    readonly pure_colors_equal: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly pure_comment_allocator_next: (a: number) => [number, number];
    readonly pure_comment_allocator_seed_above: (a: number, b: number) => number;
    readonly pure_comment_body_text_json: (a: number, b: number, c: number) => [number, number];
    readonly pure_compute_split_dialog_defaults: (a: number, b: number) => [number, number];
    readonly pure_compute_split_layout: (a: number, b: number) => [number, number];
    readonly pure_create_bullet_list_state: (a: number, b: number, c: number) => [number, number];
    readonly pure_create_comment_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly pure_create_default_list_state: () => [number, number];
    readonly pure_create_numbered_list_state: (a: number, b: number, c: number) => [number, number];
    readonly pure_create_rgb_color: (a: number, b: number) => [number, number];
    readonly pure_create_search_pattern_json: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly pure_create_theme_color: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly pure_darken_color: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly pure_deobfuscate_font: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly pure_eighths_to_pixels: (a: number) => number;
    readonly pure_emu_to_pixels: (a: number, b: number) => number;
    readonly pure_emu_to_twips: (a: number) => number;
    readonly pure_ensure_hex_prefix: (a: number, b: number) => [number, number];
    readonly pure_escape_regex_string_utf16: (a: number, b: number) => [number, number];
    readonly pure_exclude_fonts_by_name_json: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_find_all_matches_utf16: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly pure_find_in_document_json: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly pure_find_in_paragraph_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly pure_format_px: (a: number) => [number, number];
    readonly pure_generate_theme_tint_shade_matrix: (a: number, b: number) => [number, number];
    readonly pure_get_avatar_color: (a: number, b: number) => [number, number];
    readonly pure_get_comment_semantic_id_num: (a: number) => [number, number];
    readonly pure_get_comment_semantic_id_str: (a: number, b: number) => [number, number];
    readonly pure_get_comment_text_json: (a: number, b: number, c: number) => [number, number];
    readonly pure_get_contrasting_color: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_get_initials_utf16: (a: number, b: number) => [number, number];
    readonly pure_get_match_count_text: (a: number, b: number, c: number) => [number, number];
    readonly pure_get_next_indent_level: (a: number) => number;
    readonly pure_get_previous_indent_level: (a: number) => number;
    readonly pure_get_review_color: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly pure_get_rich_comment_text_json: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly pure_get_style_preview_props_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number];
    readonly pure_get_theme_color_value: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_get_theme_tint_shade_hex: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly pure_half_points_to_pixels: (a: number) => number;
    readonly pure_half_points_to_points: (a: number) => number;
    readonly pure_has_tracked_control_content: (a: number, b: number) => number;
    readonly pure_hex_to_rgb: (a: number, b: number) => [number, number];
    readonly pure_is_any_list_state: (a: number) => number;
    readonly pure_is_black: (a: number, b: number, c: number, d: number) => number;
    readonly pure_is_bullet_list_state: (a: number, b: number) => number;
    readonly pure_is_empty_search: (a: number, b: number) => number;
    readonly pure_is_numbered_list_state: (a: number, b: number) => number;
    readonly pure_is_valid_font_key: (a: number, b: number) => number;
    readonly pure_is_white: (a: number, b: number, c: number, d: number) => number;
    readonly pure_lighten_color: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly pure_merge_font_family: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_merge_paragraph_formatting: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_merge_style_run_formatting: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_merge_text_formatting: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_normalize_font_families_json: (a: number, b: number, c: number) => [number, number];
    readonly pure_parse_color_string: (a: number, b: number) => [number, number];
    readonly pure_pixels_to_emu: (a: number) => number;
    readonly pure_pixels_to_twips: (a: number) => number;
    readonly pure_points_to_half_points: (a: number) => number;
    readonly pure_points_to_pixels: (a: number) => number;
    readonly pure_redistribute_column_widths: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly pure_replace_all_in_content_utf16: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly pure_replace_first_in_content_utf16: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number];
    readonly pure_resolve_color: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly pure_resolve_color_to_hex: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_resolve_highlight_color: (a: number, b: number) => [number, number];
    readonly pure_resolve_highlight_to_css: (a: number, b: number) => [number, number];
    readonly pure_resolve_paragraph_style_options_json: (a: number, b: number, c: number) => [number, number];
    readonly pure_resolve_shading_color: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_resolve_theme_color_slot: (a: number, b: number) => [number, number];
    readonly pure_rgb_to_hex: (a: number, b: number, c: number) => [number, number];
    readonly pure_round_pixels: (a: number, b: number) => number;
    readonly pure_sanitize_href_allowed: (a: number, b: number) => number;
    readonly pure_select_renderable_fonts_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly pure_sum_column_widths: (a: number, b: number, c: number, d: number) => number;
    readonly pure_toggle_list_type: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly pure_truncate_text_utf16: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_twips_to_emu: (a: number) => number;
    readonly pure_twips_to_pixels: (a: number) => number;
    readonly pure_visit_tracked_control_content: (a: number, b: number, c: number, d: number) => [number, number];
    readonly pure_xml_text_utf16: (a: number, b: number) => [number, number];
    readonly range_rects_by_handle: (a: number, b: number, c: number) => [number, number, number, number];
    readonly range_rects_json: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly range_rects_on_pages_by_handle: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly range_rects_on_pages_json: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly range_rects_region_by_handle: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number, number];
    readonly range_rects_region_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number, number, number];
    readonly register_measure_font: (a: number, b: number) => [number, number, number];
    readonly register_substitute_measure_font: (a: number, b: number, c: number) => [number, number, number];
    readonly serialize_docx_s10: (a: number, b: number) => [number, number, number, number];
    readonly serialize_docx_s11: (a: number, b: number) => [number, number, number, number];
    readonly serialize_docx_s12: (a: number, b: number) => [number, number, number, number];
    readonly update_display_list: (a: number, b: number, c: number) => [number, number];
    readonly vertical_move_by_handle: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly vertical_move_json: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly write_docx_s13_wasm: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly write_docx_s13_wasm_with_warnings: (a: number, b: number, c: number, d: number) => [number, number, number, number];
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
