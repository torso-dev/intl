/** Shared by the CLI tests: a fresh copy of the fixture app in a temporary directory. */
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll } from "vitest";

import { loadProject, type Project } from "../../src/cli/project.ts";

const FIXTURE = fileURLToPath(new URL("../fixtures/cli/app", import.meta.url));
const made: string[] = [];

afterAll(() => {
  for (const dir of made) {
    rmSync(dir, { recursive: true, force: true });
  }
});

/** A copy of the fixture app, loaded as a project. */
export function fixture(): Project {
  const dir = mkdtempSync(join(tmpdir(), "torso-intl-cli-"));
  made.push(dir);
  cpSync(FIXTURE, dir, { recursive: true });
  return loadProject({ cwd: dir });
}

/** Reads a project file as text. */
export function read(project: Project, path: string): string {
  return readFileSync(join(project.root, path), "utf8");
}

/** Reads a project file as JSON (any shape: the tests look into it). */
// oxlint-disable-next-line typescript/no-explicit-any
export function readJson(project: Project, path: string): any {
  return JSON.parse(read(project, path));
}

/** Writes a project file. */
export function write(project: Project, path: string, content: string): void {
  writeFileSync(join(project.root, path), content);
}
