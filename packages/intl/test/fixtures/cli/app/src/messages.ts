// @ts-nocheck: a fixture for the CLI tests, which only parse it.
import { defineMessages } from "@torso/intl";

export const messages = defineMessages({
  "cart.checkout": { message: "Check out", description: "The basket's main button" },
  greeting: { message: "Welcome back, {$name}!", description: "Shown after sign-in" },
});
