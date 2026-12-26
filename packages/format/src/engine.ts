/**
 * The engine handoff for Torso Intl, whose MessageFormat 2 engine is compiled into Format's
 * binary. Not a public API: import `@torso/intl` instead.
 *
 * @internal
 * @packageDocumentation
 */
export {
  intlEngine,
  callEngine,
  setIntlErrorFactory,
  engineArguments,
  type IntlEngine,
} from "./core";
