import { createRequire } from 'node:module';
import type * as Wasm from '../../../packages/docx/src/wasm/generated/edit/docx_edit.js';
import { warnFontPackDiagnostics } from '../../../shared/fontPackDiagnostics';
import { installDispose } from '../../../shared/nativeDispose';

export type { DecodedFontFace, InitInput, InitOutput, SyncInitInput } from '../../../packages/docx/src/wasm/generated/edit/docx_edit.js';

type Engine = Pick<
  typeof Wasm,
  | 'EditSession'
  | 'RetainedLayoutMeta'
  | 'RunInheritance'
  | 'build_display_list_json'
  | 'clear_measure_fonts'
  | 'close_display_list'
  | 'decodeFontFace'
  | 'decodeTiffPng'
  | 'export_docx_markdown_json'
  | 'export_docx_structured_json'
  | 'field_run_digest'
  | 'find_docx_content_controls_json'
  | 'hit_test_json'
  | 'hit_test_regions_by_handle'
  | 'hit_test_regions_json'
  | 'install_panic_hook'
  | 'layout_document_json'
  | 'list_docx_content_controls_json'
  | 'measure_paragraph_json'
  | 'open_display_list'
  | 'outline_glyph_json'
  | 'paragraphPatchWriterVersion'
  | 'pure_emu_to_pixels'
  | 'pure_pixels_to_emu'
  | 'pure_points_to_pixels'
  | 'pure_twips_to_pixels'
  | 'pure_pixels_to_twips'
  | 'pure_emu_to_twips'
  | 'pure_twips_to_emu'
  | 'pure_half_points_to_pixels'
  | 'pure_half_points_to_points'
  | 'pure_points_to_half_points'
  | 'pure_eighths_to_pixels'
  | 'pure_round_pixels'
  | 'pure_clamp'
  | 'pure_format_px'
  | 'pure_xml_text_utf16'
  | 'pure_sanitize_href_allowed'
  | 'pure_hex_to_rgb'
  | 'pure_rgb_to_hex'
  | 'pure_apply_tint'
  | 'pure_apply_shade'
  | 'pure_get_theme_color_value'
  | 'pure_resolve_theme_color_slot'
  | 'pure_resolve_color'
  | 'pure_resolve_color_to_hex'
  | 'pure_get_contrasting_color'
  | 'pure_darken_color'
  | 'pure_lighten_color'
  | 'pure_blend_colors'
  | 'pure_get_theme_tint_shade_hex'
  | 'pure_generate_theme_tint_shade_matrix'
  | 'pure_resolve_highlight_color'
  | 'pure_resolve_shading_color'
  | 'pure_is_black'
  | 'pure_is_white'
  | 'pure_parse_color_string'
  | 'pure_create_theme_color'
  | 'pure_create_rgb_color'
  | 'pure_ensure_hex_prefix'
  | 'pure_resolve_highlight_to_css'
  | 'pure_colors_equal'
  | 'pure_merge_font_family'
  | 'pure_merge_text_formatting'
  | 'pure_merge_style_run_formatting'
  | 'pure_merge_paragraph_formatting'
  | 'pure_sum_column_widths'
  | 'pure_redistribute_column_widths'
  | 'pure_compute_split_layout'
  | 'pure_build_anchor_maps'
  | 'pure_compute_split_dialog_defaults'
  | 'pure_create_default_list_state'
  | 'pure_create_bullet_list_state'
  | 'pure_create_numbered_list_state'
  | 'pure_is_bullet_list_state'
  | 'pure_is_numbered_list_state'
  | 'pure_is_any_list_state'
  | 'pure_get_next_indent_level'
  | 'pure_get_previous_indent_level'
  | 'pure_toggle_list_type'
  | 'pure_comment_allocator_next'
  | 'pure_comment_allocator_seed_above'
  | 'pure_create_comment_json'
  | 'pure_visit_tracked_control_content'
  | 'pure_has_tracked_control_content'
  | 'pure_is_valid_font_key'
  | 'pure_deobfuscate_font'
  | 'pure_collect_headings_json'
  | 'pure_get_comment_text_json'
  | 'pure_get_rich_comment_text_json'
  | 'pure_comment_body_text_json'
  | 'pure_get_initials_utf16'
  | 'pure_get_avatar_color'
  | 'pure_get_review_color'
  | 'pure_get_comment_semantic_id_str'
  | 'pure_get_comment_semantic_id_num'
  | 'pure_truncate_text_utf16'
  | 'pure_get_style_preview_props_json'
  | 'pure_resolve_paragraph_style_options_json'
  | 'pure_select_renderable_fonts_json'
  | 'pure_exclude_fonts_by_name_json'
  | 'pure_normalize_font_families_json'
  | 'pure_escape_regex_string_utf16'
  | 'pure_create_search_pattern_json'
  | 'pure_find_all_matches_utf16'
  | 'pure_replace_all_in_content_utf16'
  | 'pure_replace_first_in_content_utf16'
  | 'pure_get_match_count_text'
  | 'pure_is_empty_search'
  | 'pure_find_in_paragraph_json'
  | 'pure_find_in_document_json'
  | 'parse_docx_relationships'
  | 'parse_docx_s2'
  | 'parse_docx_s3'
  | 'parse_docx_s4'
  | 'parse_docx_s5'
  | 'parse_docx_s6'
  | 'parse_docx_s7'
  | 'parse_docx_s8'
  | 'parse_docx_s9'
  | 'parse_relationships_xml'
  | 'range_rects_by_handle'
  | 'range_rects_json'
  | 'range_rects_on_pages_by_handle'
  | 'range_rects_on_pages_json'
  | 'range_rects_region_by_handle'
  | 'range_rects_region_json'
  | 'register_measure_font'
  | 'register_substitute_measure_font'
  | 'render_docx_markdown_json'
  | 'render_docx_markdown_with_pages_json'
  | 'reset_wasm_peak_bytes'
  | 'rezip_docx'
  | 'sanitizeOoxml'
  | 'serialize_docx_s10'
  | 'serialize_docx_s11'
  | 'serialize_docx_s12'
  | 'set_wasm_heap_counting'
  | 'set_wasm_heap_limit'
  | 'skippedEffectKinds'
  | 'unzip_docx'
  | 'update_display_list'
  | 'vertical_move_by_handle'
  | 'vertical_move_json'
  | 'wasm_failed_allocation_bytes'
  | 'wasm_heap_counted'
  | 'wasm_live_bytes'
  | 'wasm_peak_bytes'
  | 'write_docx_s13_wasm'
  | 'write_docx_s13_wasm_with_warnings'
>;

const binding = createRequire(import.meta.url)('../index.js') as Engine;
binding.install_panic_hook();
installDispose(binding.EditSession, binding.RetainedLayoutMeta, binding.RunInheritance);

export const EditSession = binding.EditSession;
export type EditSession = Wasm.EditSession;
export const RetainedLayoutMeta = binding.RetainedLayoutMeta;
export type RetainedLayoutMeta = Wasm.RetainedLayoutMeta;
export const RunInheritance = binding.RunInheritance;
export type RunInheritance = Wasm.RunInheritance;
export const build_display_list_json = binding.build_display_list_json;
export const clear_measure_fonts = binding.clear_measure_fonts;
export const close_display_list = binding.close_display_list;
export const decodeFontFace = binding.decodeFontFace;
export const decodeTiffPng = binding.decodeTiffPng;
export const export_docx_markdown_json = binding.export_docx_markdown_json;
export const export_docx_structured_json = binding.export_docx_structured_json;
export const field_run_digest = binding.field_run_digest;
export const find_docx_content_controls_json = binding.find_docx_content_controls_json;
export const hit_test_json = binding.hit_test_json;
export const hit_test_regions_by_handle = binding.hit_test_regions_by_handle;
export const hit_test_regions_json = binding.hit_test_regions_json;
export const install_panic_hook = binding.install_panic_hook;
export const layout_document_json = binding.layout_document_json;
export const list_docx_content_controls_json = binding.list_docx_content_controls_json;
export const measure_paragraph_json = binding.measure_paragraph_json;
export const open_display_list = binding.open_display_list;
export const outline_glyph_json = binding.outline_glyph_json;
export const paragraphPatchWriterVersion = binding.paragraphPatchWriterVersion;
export const pure_emu_to_pixels = binding.pure_emu_to_pixels;
export const pure_pixels_to_emu = binding.pure_pixels_to_emu;
export const pure_points_to_pixels = binding.pure_points_to_pixels;
export const pure_twips_to_pixels = binding.pure_twips_to_pixels;
export const pure_pixels_to_twips = binding.pure_pixels_to_twips;
export const pure_emu_to_twips = binding.pure_emu_to_twips;
export const pure_twips_to_emu = binding.pure_twips_to_emu;
export const pure_half_points_to_pixels = binding.pure_half_points_to_pixels;
export const pure_half_points_to_points = binding.pure_half_points_to_points;
export const pure_points_to_half_points = binding.pure_points_to_half_points;
export const pure_eighths_to_pixels = binding.pure_eighths_to_pixels;
export const pure_round_pixels = binding.pure_round_pixels;
export const pure_clamp = binding.pure_clamp;
export const pure_format_px = binding.pure_format_px;
export const pure_xml_text_utf16 = binding.pure_xml_text_utf16;
export const pure_sanitize_href_allowed = binding.pure_sanitize_href_allowed;
export const pure_hex_to_rgb = binding.pure_hex_to_rgb;
export const pure_rgb_to_hex = binding.pure_rgb_to_hex;
export const pure_apply_tint = binding.pure_apply_tint;
export const pure_apply_shade = binding.pure_apply_shade;
export const pure_get_theme_color_value = binding.pure_get_theme_color_value;
export const pure_resolve_theme_color_slot = binding.pure_resolve_theme_color_slot;
export const pure_resolve_color = binding.pure_resolve_color;
export const pure_resolve_color_to_hex = binding.pure_resolve_color_to_hex;
export const pure_get_contrasting_color = binding.pure_get_contrasting_color;
export const pure_darken_color = binding.pure_darken_color;
export const pure_lighten_color = binding.pure_lighten_color;
export const pure_blend_colors = binding.pure_blend_colors;
export const pure_get_theme_tint_shade_hex = binding.pure_get_theme_tint_shade_hex;
export const pure_generate_theme_tint_shade_matrix = binding.pure_generate_theme_tint_shade_matrix;
export const pure_resolve_highlight_color = binding.pure_resolve_highlight_color;
export const pure_resolve_shading_color = binding.pure_resolve_shading_color;
export const pure_is_black = binding.pure_is_black;
export const pure_is_white = binding.pure_is_white;
export const pure_parse_color_string = binding.pure_parse_color_string;
export const pure_create_theme_color = binding.pure_create_theme_color;
export const pure_create_rgb_color = binding.pure_create_rgb_color;
export const pure_ensure_hex_prefix = binding.pure_ensure_hex_prefix;
export const pure_resolve_highlight_to_css = binding.pure_resolve_highlight_to_css;
export const pure_colors_equal = binding.pure_colors_equal;
export const pure_merge_font_family = binding.pure_merge_font_family;
export const pure_merge_text_formatting = binding.pure_merge_text_formatting;
export const pure_merge_style_run_formatting = binding.pure_merge_style_run_formatting;
export const pure_merge_paragraph_formatting = binding.pure_merge_paragraph_formatting;
export const pure_sum_column_widths = binding.pure_sum_column_widths;
export const pure_redistribute_column_widths = binding.pure_redistribute_column_widths;
export const pure_compute_split_layout = binding.pure_compute_split_layout;
export const pure_build_anchor_maps = binding.pure_build_anchor_maps;
export const pure_compute_split_dialog_defaults = binding.pure_compute_split_dialog_defaults;
export const pure_create_default_list_state = binding.pure_create_default_list_state;
export const pure_create_bullet_list_state = binding.pure_create_bullet_list_state;
export const pure_create_numbered_list_state = binding.pure_create_numbered_list_state;
export const pure_is_bullet_list_state = binding.pure_is_bullet_list_state;
export const pure_is_numbered_list_state = binding.pure_is_numbered_list_state;
export const pure_is_any_list_state = binding.pure_is_any_list_state;
export const pure_get_next_indent_level = binding.pure_get_next_indent_level;
export const pure_get_previous_indent_level = binding.pure_get_previous_indent_level;
export const pure_toggle_list_type = binding.pure_toggle_list_type;
export const pure_comment_allocator_next = binding.pure_comment_allocator_next;
export const pure_comment_allocator_seed_above = binding.pure_comment_allocator_seed_above;
export const pure_create_comment_json = binding.pure_create_comment_json;
export const pure_visit_tracked_control_content = binding.pure_visit_tracked_control_content;
export const pure_has_tracked_control_content = binding.pure_has_tracked_control_content;
export const pure_is_valid_font_key = binding.pure_is_valid_font_key;
export const pure_deobfuscate_font = binding.pure_deobfuscate_font;
export const pure_collect_headings_json = binding.pure_collect_headings_json;
export const pure_get_comment_text_json = binding.pure_get_comment_text_json;
export const pure_get_rich_comment_text_json = binding.pure_get_rich_comment_text_json;
export const pure_comment_body_text_json = binding.pure_comment_body_text_json;
export const pure_get_initials_utf16 = binding.pure_get_initials_utf16;
export const pure_get_avatar_color = binding.pure_get_avatar_color;
export const pure_get_review_color = binding.pure_get_review_color;
export const pure_get_comment_semantic_id_str = binding.pure_get_comment_semantic_id_str;
export const pure_get_comment_semantic_id_num = binding.pure_get_comment_semantic_id_num;
export const pure_truncate_text_utf16 = binding.pure_truncate_text_utf16;
export const pure_get_style_preview_props_json = binding.pure_get_style_preview_props_json;
export const pure_resolve_paragraph_style_options_json = binding.pure_resolve_paragraph_style_options_json;
export const pure_select_renderable_fonts_json = binding.pure_select_renderable_fonts_json;
export const pure_exclude_fonts_by_name_json = binding.pure_exclude_fonts_by_name_json;
export const pure_normalize_font_families_json = binding.pure_normalize_font_families_json;
export const pure_escape_regex_string_utf16 = binding.pure_escape_regex_string_utf16;
export const pure_create_search_pattern_json = binding.pure_create_search_pattern_json;
export const pure_find_all_matches_utf16 = binding.pure_find_all_matches_utf16;
export const pure_replace_all_in_content_utf16 = binding.pure_replace_all_in_content_utf16;
export const pure_replace_first_in_content_utf16 = binding.pure_replace_first_in_content_utf16;
export const pure_get_match_count_text = binding.pure_get_match_count_text;
export const pure_is_empty_search = binding.pure_is_empty_search;
export const pure_find_in_paragraph_json = binding.pure_find_in_paragraph_json;
export const pure_find_in_document_json = binding.pure_find_in_document_json;
export const parse_docx_relationships = binding.parse_docx_relationships;
export const parse_docx_s2 = binding.parse_docx_s2;
export const parse_docx_s3 = binding.parse_docx_s3;
export const parse_docx_s4 = binding.parse_docx_s4;
export const parse_docx_s5 = binding.parse_docx_s5;
export const parse_docx_s6 = binding.parse_docx_s6;
export const parse_docx_s7 = binding.parse_docx_s7;
export const parse_docx_s8 = binding.parse_docx_s8;
export const parse_docx_s9 = binding.parse_docx_s9;
export const parse_relationships_xml = binding.parse_relationships_xml;
export const range_rects_by_handle = binding.range_rects_by_handle;
export const range_rects_json = binding.range_rects_json;
export const range_rects_on_pages_by_handle = binding.range_rects_on_pages_by_handle;
export const range_rects_on_pages_json = binding.range_rects_on_pages_json;
export const range_rects_region_by_handle = binding.range_rects_region_by_handle;
export const range_rects_region_json = binding.range_rects_region_json;
export const register_measure_font = binding.register_measure_font;
export const register_substitute_measure_font = binding.register_substitute_measure_font;
export const render_docx_markdown_json = binding.render_docx_markdown_json;
export const render_docx_markdown_with_pages_json = binding.render_docx_markdown_with_pages_json;
export const reset_wasm_peak_bytes = binding.reset_wasm_peak_bytes;
export const rezip_docx = binding.rezip_docx;
export const sanitizeOoxml = binding.sanitizeOoxml;
export const serialize_docx_s10 = binding.serialize_docx_s10;
export const serialize_docx_s11 = binding.serialize_docx_s11;
export const serialize_docx_s12 = binding.serialize_docx_s12;
export const set_wasm_heap_counting = binding.set_wasm_heap_counting;
export const set_wasm_heap_limit = binding.set_wasm_heap_limit;
export const skippedEffectKinds = binding.skippedEffectKinds;
export const unzip_docx = binding.unzip_docx;
export const update_display_list = binding.update_display_list;
export const vertical_move_by_handle = binding.vertical_move_by_handle;
export const vertical_move_json = binding.vertical_move_json;
export const wasm_failed_allocation_bytes = binding.wasm_failed_allocation_bytes;
export const wasm_heap_counted = binding.wasm_heap_counted;
export const wasm_live_bytes = binding.wasm_live_bytes;
export const wasm_peak_bytes = binding.wasm_peak_bytes;
export const write_docx_s13_wasm = binding.write_docx_s13_wasm;
export const write_docx_s13_wasm_with_warnings = binding.write_docx_s13_wasm_with_warnings;

export const engineKind: 'wasm' | 'native' = 'native';

export const initSync = (() => ({ memory: undefined })) as unknown as typeof Wasm.initSync;

async function initNativeEngine(): Promise<{ memory: undefined }> {
  return { memory: undefined };
}

export default initNativeEngine as unknown as typeof Wasm.default;

void import('@betteroffice/fonts').then((fonts) => fonts.checkFontPacks()).then(warnFontPackDiagnostics, () => {});
