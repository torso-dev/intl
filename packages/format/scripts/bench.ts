// Formats 10,000 numbers and 10,000 dates with the native Node engine, the wasm engine and Node's
// own Intl, and prints the median of several rounds. Reads the built package (`pnpm build`
// first; `pnpm bench` does both). Formatters are made once: this times `format`, one call per
// value, and `formatMany`, one call for the whole column.
import { execFileSync } from "node:child_process";
import { performance } from "node:perf_hooks";

const N = 10_000;
const ROUNDS = 9;

const node = await import("../dist/index.node.js");
const web = await import("../dist/index.web.js");
if (node.backend() !== "native") {
  throw new Error("bench: the native engine didn't load");
}

// Deterministic inputs: amounts with cents, and instants across ±30 years.
let seed = 42;
const random = () => (seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648) / 2_147_483_648;
const numbers = Array.from({ length: N }, () => Math.round((random() - 0.5) * 2e8) / 100);
const dates = Array.from({ length: N }, () => new Date(Date.UTC(1996, 0, 1) + random() * 1.9e12));

const numberOptions = { style: "currency", currency: "EUR" } as const;
const dateOptions = { dateStyle: "medium", timeStyle: "short", timeZone: "Europe/Berlin" } as const;

function median(run: () => unknown): number {
  run(); // warm up
  const times: number[] = [];
  for (let i = 0; i < ROUNDS; i++) {
    const start = performance.now();
    run();
    times.push(performance.now() - start);
  }
  times.sort((a, b) => a - b);
  return times[ROUNDS >> 1]!;
}

type Api = typeof node;
function measure(api: Pick<Api, "NumberFormat" | "DateTimeFormat">) {
  const nf = new api.NumberFormat("de-DE", numberOptions);
  const df = new api.DateTimeFormat("en-GB", dateOptions);
  return {
    numbers: median(() => numbers.map((n) => nf.format(n))),
    numbersMany: median(() => nf.formatMany(numbers)),
    dates: median(() => dates.map((d) => df.format(d))),
    datesMany: median(() => df.formatMany(dates)),
    sample: [nf.format(numbers[0]!), df.format(dates[0]!)],
  };
}

const results: Record<string, Partial<ReturnType<typeof measure>>> = {};
results["native (N-API)"] = measure(node);
// Loading the wasm engine binds it in place of the native one.
await web.init({ hostDefaults: false });
if (node.backend() !== "wasm") {
  throw new Error("bench: the wasm engine didn't bind");
}
results["wasm"] = measure(web);
const intlNf = new Intl.NumberFormat("de-DE", numberOptions);
const intlDf = new Intl.DateTimeFormat("en-GB", dateOptions);
results[`Node Intl (ICU ${process.versions.icu})`] = {
  numbers: median(() => numbers.map((n) => intlNf.format(n))),
  dates: median(() => dates.map((d) => intlDf.format(d))),
  sample: [intlNf.format(numbers[0]!), intlDf.format(dates[0]!)],
};

const ms = (v: number | undefined) => (v === undefined ? "—" : `${v.toFixed(1)} ms`);
process.stdout.write(
  `${N.toLocaleString("en")} values, median of ${ROUNDS} rounds, Node ${process.version} ` +
    `on ${process.platform}-${process.arch}\n\n`,
);
const rows = [["", "numbers: format", "numbers: formatMany", "dates: format", "dates: formatMany"]];
for (const [name, r] of Object.entries(results)) {
  rows.push([name, ms(r.numbers), ms(r.numbersMany), ms(r.dates), ms(r.datesMany)]);
}
const widths = rows[0]!.map((_, i) => Math.max(...rows.map((row) => row[i]!.length)));
for (const row of rows) {
  process.stdout.write(
    `${row
      .map((c, i) => c.padEnd(widths[i]!))
      .join("  ")
      .trimEnd()}\n`,
  );
}
process.stdout.write("\nFirst value from each:\n");
for (const [name, r] of Object.entries(results)) {
  process.stdout.write(`  ${name}: ${JSON.stringify(r.sample)}\n`);
}

// Start-up, each in a fresh process: import, `await init()`, first format. The native engine has
// its data compiled in; the wasm one compiles the engine and reads the full pack.
const firstFormat = `
  const start = performance.now();
  const f = await import(${JSON.stringify(new URL("../dist/index.node.js", import.meta.url).href)});
  await f.init();
  new f.NumberFormat("de-DE").format(1);
  process.stdout.write(String(performance.now() - start));
`;
function startup(wasm: boolean): number {
  const env = { ...process.env, TORSO_FORMAT_WASM: wasm ? "1" : "0" };
  const times = Array.from({ length: ROUNDS }, () =>
    Number(execFileSync(process.execPath, ["--input-type=module", "-e", firstFormat], { env })),
  );
  return times.toSorted((a, b) => a - b)[ROUNDS >> 1]!;
}
process.stdout.write(
  `\nStart-up to first format (fresh process, median of ${ROUNDS}): ` +
    `native ${ms(startup(false))}, wasm ${ms(startup(true))}\n`,
);
