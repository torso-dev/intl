/**
 * Torso Intl: translated UI strings with Unicode MessageFormat 2, formatted by Torso Format's
 * engine over its pinned CLDR data, so a message reads the same on every device.
 *
 * @packageDocumentation
 */
export {
  Intl,
  createIntl,
  formatMessage,
  defineMessages,
  negotiate,
  direction,
  fallbackChain,
  type IntlOptions,
} from "./intl";
export { IntlError, type IntlErrorCode, type MessageError } from "./errors";
export type {
  CatalogueData,
  FormattedMessage,
  Manifest,
  MessageId,
  MessagePart,
  MessageValue,
  MessageValues,
  Messages,
  ValuesOf,
} from "./types";
