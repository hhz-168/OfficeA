/**
 * @packageDocumentation
 * @public
 *
 * Re-export shim: implementations live in Rust behind the resident WASM
 * facade (`../wasm/pureHeadingCollector`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 */
export { collectHeadings } from '../wasm/pureHeadingCollector';
export type { HeadingInfo } from '../wasm/pureHeadingCollector';
