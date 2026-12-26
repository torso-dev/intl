import { base } from "@torso/oxlint-config";
import { defineConfig } from "oxlint";

export default defineConfig({
  extends: [base],
  ignorePatterns: [...(base.ignorePatterns ?? []), "android/**", "assets/**"],
});
