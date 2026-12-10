/// <reference types="vite/client" />

// CSS Custom Highlight API types
// https://developer.mozilla.org/en-US/docs/Web/API/CSS_Custom_Highlight_API
declare class Highlight {
  constructor(...ranges: Range[]);
  add(range: Range): void;
  delete(range: Range): boolean;
  has(range: Range): boolean;
  clear(): void;
  priority: number;
  size: number;
  forEach(callback: (range: Range, key: Range, set: Highlight) => void): void;
}

interface HighlightRegistry {
  set(name: string, highlight: Highlight): void;
  get(name: string): Highlight | undefined;
  has(name: string): boolean;
  delete(name: string): boolean;
  clear(): void;
  size: number;
  forEach(callback: (highlight: Highlight, name: string, registry: HighlightRegistry) => void): void;
}

interface CSS {
  highlights: HighlightRegistry;
}
