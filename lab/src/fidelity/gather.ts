// Gathers a fidelity list from its one-file-per-entry shards (pure: the
// caller does the import.meta.glob), and names everything wrong with it.

/** A path such as ./fidelity/gaps/hairline.ts, as `dir/name.ts`. */
const shortPath = (path: string) => path.split("/").slice(-2).join("/")
const fileId = (path: string) => (path.split("/").pop() ?? "").replace(/\.ts$/, "")

/**
 * The entries of `shards` (glob path to default export), in `order` when
 * given, else by id; and a sentence for each problem: a file not named
 * after its id, an id in two files, and with `order`, an id listed twice,
 * listed with no file, or a file not listed.
 */
export function gather<T extends { id: string }>(kind: string, shards: Record<string, T>, order?: readonly string[]): { entries: T[]; problems: string[] } {
  const problems: string[] = []
  const byId = new Map<string, T>()
  for (const [path, entry] of Object.entries(shards).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
    if (entry.id !== fileId(path)) problems.push(`${shortPath(path)} holds ${kind} "${entry.id}": name the file after its id`)
    if (byId.has(entry.id)) problems.push(`${kind} "${entry.id}" is in two files`)
    else byId.set(entry.id, entry)
  }
  if (order === undefined) return { entries: [...byId.values()].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)), problems }
  const dir = shortPath(Object.keys(shards)[0] ?? `./${kind}s/x.ts`).split("/")[0]
  const entries: T[] = []
  const seen = new Set<string>()
  for (const id of order) {
    if (seen.has(id)) {
      problems.push(`${kind} "${id}" is listed twice in the id list`)
      continue
    }
    seen.add(id)
    const entry = byId.get(id)
    if (entry) entries.push(entry)
    else problems.push(`${kind} "${id}" is listed but has no file ${dir}/${id}.ts`)
  }
  for (const [path, entry] of Object.entries(shards)) if (!seen.has(entry.id)) problems.push(`${kind} "${entry.id}" (${shortPath(path)}) is not in the id list`)
  return { entries, problems }
}
