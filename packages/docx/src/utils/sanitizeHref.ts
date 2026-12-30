/**
 * Re-export shim: the implementation lives in Rust behind the resident
 * WASM facade (`../wasm/pureUtils`). Browser sync calls need
 * `preloadPureUtilsWasm()` first; Node/Bun need no preload.
 */
export { sanitizeHref } from '../wasm/pureUtils';
