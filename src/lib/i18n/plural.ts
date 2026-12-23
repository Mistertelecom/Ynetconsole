import type { Key } from "./index";

/** Escolhe entre a forma do singular (n = 1) e a do plural. */
export const pick = (n: number, one: Key, many: Key): Key => (n === 1 ? one : many);
