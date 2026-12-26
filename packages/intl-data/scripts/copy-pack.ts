// Copies the data pack into the package, where the podspec, the Android library and the web
// entry find it: assets/torso-intl-data/torso-format.postcard. The pack is built and committed
// once, in crates/torso-format/data (torso-format-datagen); this keeps a second copy out of git.
import { copyFileSync, mkdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "../../crates/torso-format/data/torso-format.postcard");
const to = join(root, "assets/torso-intl-data/torso-format.postcard");

const fresh = (() => {
  try {
    const [a, b] = [statSync(from), statSync(to)];
    return a.size === b.size && b.mtimeMs >= a.mtimeMs;
  } catch {
    return false;
  }
})();
if (!fresh) {
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(from, to);
}
