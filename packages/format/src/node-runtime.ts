/**
 * `@ubjs/node`, the N-API runtime the generated Node bindings call through, loaded so that a
 * missing prebuilt addon doesn't throw on import. Where it can't load (a platform it has no
 * binary for, or an install that left optional dependencies out), every entry point that would
 * open a library throws the original error instead, which index.node.ts catches when it opens the
 * engine, before anything else touches the bindings.
 */
type Runtime = {
  UniffiNativeModule: { open(path: string): unknown };
  FfiType: Record<string, unknown>;
  resolveLibPath(options: object): string;
};

type NodeProcess = {
  getBuiltinModule(id: "node:module"): {
    createRequire(from: string): (id: string) => unknown;
  };
};

function load(): Runtime {
  try {
    const { process } = globalThis as unknown as { process: NodeProcess };
    return process.getBuiltinModule("node:module").createRequire(import.meta.url)(
      "@ubjs/node",
    ) as Runtime;
  } catch (cause) {
    const fail = (): never => {
      const why = cause instanceof Error ? cause.message : String(cause);
      throw new Error(`The @ubjs/node runtime couldn't be loaded: ${why}`, { cause });
    };
    return {
      UniffiNativeModule: { open: fail },
      // The bindings describe their FFI signatures with these at import time; never called.
      FfiType: new Proxy({}, { get: () => () => ({}) }),
      resolveLibPath: fail,
    };
  }
}

export default load();
