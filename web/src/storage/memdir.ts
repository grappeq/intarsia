// A folder in memory that answers as a browser's directory handle does, as
// far as fs.ts asks: for the tests.

import type { Dir, FileNode } from "./fs";

function refusal(name: string): Error {
  return Object.assign(new Error(name), { name });
}

let clock = 1000;

const encode = (text: string) => new TextEncoder().encode(text);

export class MemFile implements FileNode {
  kind = "file" as const;
  /** What is in the file: bytes, as on a disk. */
  bytes: Uint8Array = new Uint8Array();
  lastModified = 0;
  /** How often the text was read. */
  reads = 0;
  /** Being written: a browser lets one writer at a file at a time. */
  open = false;
  /** Set to have the next write fail. */
  failing: Error | null = null;
  constructor(public name: string) {}
  /** The file's bytes as text. */
  get text(): string {
    return new TextDecoder().decode(this.bytes);
  }
  set text(text: string) {
    this.bytes = encode(text);
  }
  async getFile() {
    const { bytes, lastModified } = this;
    return {
      text: async () => {
        this.reads++;
        return new TextDecoder().decode(bytes);
      },
      arrayBuffer: async () => bytes.slice().buffer as ArrayBuffer,
      lastModified,
      size: bytes.length,
    };
  }
  async createWritable() {
    if (this.open) throw refusal("NoModificationAllowedError");
    this.open = true;
    const next: Uint8Array[] = [];
    return {
      write: async (data: string | Uint8Array) => {
        // As a disk does: not at once.
        await Promise.resolve();
        if (this.failing) {
          const e = this.failing;
          this.failing = null;
          throw e;
        }
        // A copy: the caller's array may change after it is written.
        next.push(typeof data === "string" ? encode(data) : data.slice());
      },
      close: async () => {
        const all = new Uint8Array(next.reduce((n, part) => n + part.length, 0));
        let at = 0;
        for (const part of next) {
          all.set(part, at);
          at += part.length;
        }
        this.bytes = all;
        this.lastModified = clock += 10;
        this.open = false;
      },
      abort: async () => {
        this.open = false;
      },
    };
  }
}

export class MemDir implements Dir {
  kind = "directory" as const;
  children = new Map<string, MemFile | MemDir>();
  /** Set to have the next listing of what is in it fail, as a folder that cannot be read. */
  unreadable = false;
  /** Names are one whatever their case, as on a Windows disk. */
  constructor(
    public name = "root",
    private caseless = false,
  ) {}

  private key(name: string): string | undefined {
    if (this.children.has(name)) return name;
    return this.caseless ? [...this.children.keys()].find((other) => other.toLowerCase() === name.toLowerCase()) : undefined;
  }
  async *entries(): AsyncGenerator<[string, MemFile | MemDir]> {
    if (this.unreadable) throw refusal("NotReadableError");
    yield* [...this.children.entries()];
  }
  async getDirectoryHandle(name: string, options?: { create?: boolean }): Promise<MemDir> {
    const at = this.key(name);
    const node = at === undefined ? undefined : this.children.get(at);
    if (node instanceof MemDir) return node;
    if (node) throw refusal("TypeMismatchError");
    if (!options?.create) throw refusal("NotFoundError");
    const made = new MemDir(name, this.caseless);
    this.children.set(name, made);
    return made;
  }
  async getFileHandle(name: string, options?: { create?: boolean }): Promise<MemFile> {
    const at = this.key(name);
    const node = at === undefined ? undefined : this.children.get(at);
    if (node instanceof MemFile) return node;
    if (node) throw refusal("TypeMismatchError");
    if (!options?.create) throw refusal("NotFoundError");
    const made = new MemFile(name);
    this.children.set(name, made);
    return made;
  }
  async removeEntry(name: string): Promise<void> {
    const at = this.key(name);
    const node = at === undefined ? undefined : this.children.get(at);
    if (!node) throw refusal("NotFoundError");
    if (node instanceof MemDir && node.children.size > 0) throw refusal("InvalidModificationError");
    this.children.delete(at!);
  }

  /** Puts a file where a path says, as a hand would: `projects/Gifts/a.json`. */
  put(path: string, content: string | Uint8Array): MemFile {
    const names = path.split("/");
    let dir: MemDir = this;
    for (const name of names.slice(0, -1)) {
      let next = dir.children.get(name);
      if (!(next instanceof MemDir)) dir.children.set(name, (next = new MemDir(name, this.caseless)));
      dir = next;
    }
    const file = new MemFile(names[names.length - 1]);
    file.bytes = typeof content === "string" ? encode(content) : content.slice();
    file.lastModified = clock += 10;
    dir.children.set(file.name, file);
    return file;
  }
  /** The file a path names; undefined when there is none. */
  file(path: string): MemFile | undefined {
    let node: MemFile | MemDir | undefined = this;
    for (const name of path.split("/")) node = node instanceof MemDir ? node.children.get(name) : undefined;
    return node instanceof MemFile ? node : undefined;
  }
  /** The text of the file a path names; undefined when there is none. */
  read(path: string): string | undefined {
    return this.file(path)?.text;
  }
  /** Every file under here, by its path. */
  paths(prefix = ""): string[] {
    return [...this.children.entries()].flatMap(([name, node]) => (node instanceof MemDir ? node.paths(`${prefix}${name}/`) : [`${prefix}${name}`])).sort();
  }
}
