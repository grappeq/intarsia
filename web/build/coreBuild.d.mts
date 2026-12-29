import type { Plugin } from "vite";

export declare const CORE_BUILD_ID: string;
export declare function hashOfCore(file: string): string;
export declare function coreBuild(file?: string): Plugin;
