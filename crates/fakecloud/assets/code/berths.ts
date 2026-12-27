import { readFile } from "node:fs/promises";

export type Berth = { name: string; metres: number; free: boolean };

/** The longest free berth, or nothing when all are taken. */
export async function longest(path: string): Promise<Berth | undefined> {
  const all: Berth[] = JSON.parse(await readFile(path, "utf8"));
  return all.filter((b) => b.free).sort((a, b) => b.metres - a.metres)[0];
}
