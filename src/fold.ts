/** Text as the search compares it: no capitals, no accents. `fold` in
 *  src-tauri/src/db.rs does the same. */
export const fold = (s: string) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
