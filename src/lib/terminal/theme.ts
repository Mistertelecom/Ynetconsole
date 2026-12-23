import type { HighlightKind } from "../domain/highlight";

export const TERMINAL_BACKGROUND = "#0b0e13";

export const THEME = {
  background: TERMINAL_BACKGROUND,
  foreground: "#d6deeb",
  cursor: "#5ee6a8",
  cursorAccent: TERMINAL_BACKGROUND,
  selectionBackground: "#2d4f7c",
  selectionInactiveBackground: "#26364f",
  black: "#2a3342",
  red: "#ff6b6b",
  green: "#4ade8f",
  yellow: "#f5c451",
  blue: "#5aa9ff",
  magenta: "#c792ea",
  cyan: "#4fd6e0",
  white: "#c5cedc",
  brightBlack: "#66738a",
  brightRed: "#ff8f8f",
  brightGreen: "#7cf2b0",
  brightYellow: "#ffd87a",
  brightBlue: "#8cc4ff",
  brightMagenta: "#ddb3ff",
  brightCyan: "#85ecf2",
  brightWhite: "#ffffff",
};

export const HIGHLIGHT_COLORS: Record<HighlightKind, `#${string}`> = {
  prompt: "#5ee6a8",
  ip: "#55d8f0",
  mac: "#cf9bff",
  interface: "#6db3ff",
  good: "#4ade8f",
  warn: "#f5c451",
  bad: "#ff6b6b",
  measure: "#ffae70",
};
