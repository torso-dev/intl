#!/usr/bin/env node
/**
 * `torso-intl <command>`: extract, check, compile, sync, convert and pseudo-localise Torso Intl
 * catalogues. Run `torso-intl --help` for the commands.
 *
 * Commands load the engine (Torso Format's native Node build) only when they run, so `--help`
 * and `--version` work without it.
 */
import { readFileSync, realpathSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

/** The help text. */
export const USAGE = `Usage: torso-intl <command> [options]

Commands:
  extract                     Read t("id"), <T id>, defineMessages() from the code into the
                              source locale's catalogues
  check                       Report syntax errors, missing/unused IDs, argument and plural
                              problems, and translations to review
  compile                     Write compiled catalogues, manifest.js and keys.d.ts to "out"
  sync export --locale <l>    Export a locale for translators (--format xliff|po|json, --out <dir>)
  sync import <file>          Import translations (.xlf, .po or .json) [--locale <l>]
  convert [files...]          Rewrite "syntax": "mf1" entries as MessageFormat 2
  convert --from formatjs <file> --locale <l> [--ns <ns>]
                              Import a formatjs / react-intl messages file
  pseudo [--style accented|rtl]
                              Write en-XA / ar-XB catalogues next to the source ones

Options:
  --config <path>    The config file (default: torso-intl.config.json, from the working
                     directory up)
  --cwd <dir>        The working directory
  --check            Write nothing; exit 1 if anything would change (extract, compile,
                     convert, pseudo)
  --strict           check: fail on warnings too
  --format <f>       check: text or json; sync export: xliff, po or json
  --pseudo           compile: also write en-XA and ar-XB
  --keep-unused      compile: keep messages the code doesn't use
  -h, --help         Show this help
  --version          Show the version
`;

const OPTIONS = {
  config: { type: "string" },
  cwd: { type: "string" },
  check: { type: "boolean" },
  strict: { type: "boolean" },
  format: { type: "string" },
  pseudo: { type: "boolean" },
  "keep-unused": { type: "boolean" },
  locale: { type: "string" },
  out: { type: "string" },
  style: { type: "string" },
  from: { type: "string" },
  ns: { type: "string" },
  help: { type: "boolean", short: "h" },
  version: { type: "boolean" },
} as const;

/** Where `run` prints. */
export interface Output {
  /** Standard output. */
  out: (text: string) => void;
  /** Standard error. */
  err: (text: string) => void;
}

/** Runs the CLI with arguments (without `node` and the script) and returns the exit code. */
export async function run(argv: readonly string[], io: Output): Promise<number> {
  let parsed;
  try {
    parsed = parseArgs({ args: [...argv], options: OPTIONS, allowPositionals: true, strict: true });
  } catch (e) {
    io.err(`${(e as Error).message}\n\n${USAGE}`);
    return 2;
  }
  const { values: v, positionals } = parsed;
  if (v.help) {
    io.out(USAGE);
    return 0;
  }
  if (v.version) {
    const pkg = JSON.parse(
      readFileSync(new URL("../../package.json", import.meta.url), "utf8"),
    ) as {
      version: string;
    };
    io.out(`${pkg.version}\n`);
    return 0;
  }
  const [command, ...rest] = positionals;
  const known = ["extract", "check", "compile", "sync", "convert", "pseudo"];
  if (command === undefined || !known.includes(command)) {
    io.err(
      `${command === undefined ? "No command given" : `Unknown command ${JSON.stringify(command)}`}\n\n${USAGE}`,
    );
    return 2;
  }
  const print = (lines: readonly string[], to: (s: string) => void = io.out) => {
    if (lines.length > 0) {
      to(`${lines.join("\n")}\n`);
    }
  };
  const { CliError, loadProject } = await import("./project.ts");
  try {
    const project = loadProject({
      ...(v.cwd === undefined ? {} : { cwd: v.cwd }),
      ...(v.config === undefined ? {} : { config: v.config }),
    });
    const check = v.check === true;
    switch (command) {
      case "extract": {
        const { extract } = await import("./extract.ts");
        const r = extract(project, { check });
        print(r.lines);
        return r.exitCode;
      }
      case "check": {
        const { check: runCheck } = await import("./check.ts");
        if (v.format !== undefined && v.format !== "text" && v.format !== "json") {
          throw new CliError(`--format must be text or json, not ${v.format}`, 2);
        }
        const r = runCheck(project, { strict: v.strict === true, format: v.format ?? "text" });
        print(r.lines);
        return r.exitCode;
      }
      case "compile": {
        const { compile } = await import("./compile.ts");
        const r = compile(project, {
          check,
          pseudo: v.pseudo === true,
          keepUnused: v["keep-unused"] === true,
        });
        print(r.lines);
        return r.exitCode;
      }
      case "sync": {
        const [sub, file] = rest;
        const sync = await import("./sync.ts");
        if (sub === "export") {
          const r = sync.syncExport(project, {
            ...(v.format === undefined ? {} : { format: v.format }),
            ...(v.locale === undefined ? {} : { locale: v.locale }),
            ...(v.out === undefined ? {} : { out: v.out }),
          });
          if (r.path === undefined) {
            io.out(r.content);
            print(r.lines, io.err);
          } else {
            print(r.lines);
          }
          return r.exitCode;
        }
        if (sub === "import") {
          const r = sync.syncImport(project, {
            ...(file === undefined ? {} : { file }),
            ...(v.locale === undefined ? {} : { locale: v.locale }),
          });
          print(r.lines);
          return r.exitCode;
        }
        throw new CliError("Use sync export or sync import", 2);
      }
      case "convert": {
        const c = await import("./convert.ts");
        if (v.from !== undefined) {
          if (v.from !== "formatjs") {
            throw new CliError(`--from must be formatjs, not ${v.from}`, 2);
          }
          const [file] = rest;
          const r = c.convertFormatjs(project, {
            ...(file === undefined ? {} : { file }),
            ...(v.locale === undefined ? {} : { locale: v.locale }),
            ...(v.ns === undefined ? {} : { ns: v.ns }),
            check,
          });
          print(r.lines);
          return r.exitCode;
        }
        const r = c.convert(project, { files: rest, check });
        print(r.lines);
        return r.exitCode;
      }
      default: {
        const { pseudo } = await import("./pseudo.ts");
        const r = pseudo(project, { ...(v.style === undefined ? {} : { style: v.style }), check });
        print(r.lines);
        return r.exitCode;
      }
    }
  } catch (e) {
    if (e instanceof CliError) {
      io.err(`torso-intl: ${e.message}\n${e.exitCode === 2 ? `\n${USAGE}` : ""}`);
      return e.exitCode;
    }
    // Engine errors (a message that doesn't parse, no native engine) carry a readable message.
    if (e instanceof Error && e.name === "IntlError") {
      io.err(`torso-intl: ${e.message}\n`);
      return 1;
    }
    throw e;
  }
}

// Run when executed (not when imported by tests).
function isEntry(): boolean {
  const entry = process.argv[1];
  if (entry === undefined) {
    return false;
  }
  try {
    return pathToFileURL(realpathSync(entry)).href === import.meta.url;
  } catch {
    return false;
  }
}
if (isEntry()) {
  process.exitCode = await run(process.argv.slice(2), {
    out: (s) => process.stdout.write(s),
    err: (s) => process.stderr.write(s),
  });
}
