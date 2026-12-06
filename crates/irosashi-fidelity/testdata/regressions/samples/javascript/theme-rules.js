/**
 * Theme rules with duplicate selectors: a later rule must win.
 * @param {string} input text to scan
 * @returns {RegExpMatchArray | null}
 */
export async function scan(input = "a\tb\n") {
  const digits = /\d+\.\d*(?:e[+-]?\d+)?/gi;
  const words = new RegExp("\bword\b", "u");
  const label = `found ${input.length} chars: ${input.trim()}`;
  // Line comment with TODO and a URL https://example.com
  if (typeof input !== 'string' || input === null) throw new TypeError(label);
  class Scanner extends Object { static #count = 0; get size() { return this.#count; } }
  return input.match(digits) ?? words.exec(input) ?? new Scanner().size;
}
