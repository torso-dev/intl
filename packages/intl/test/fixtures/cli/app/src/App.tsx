// @ts-nocheck: a fixture for the CLI tests, which only parse it.
import { T, useIntl } from "@torso/intl/react";

import { messages } from "./messages";

export function App({ name, count, id }: { name: string; count: number; id: string }) {
  const { t, intl } = useIntl();
  return (
    <main>
      <h1>{t("hello", { name })}</h1>
      <T id="cart.items" values={{ count }} />
      <p>{intl.t("cart.total", { amount: 12.5 })}</p>
      <p>{intl.format(`files`, { count }).text}</p>
      <button type="button">{t(messages["cart.checkout"])}</button>
      <p>{t(id)}</p>
      <p>{t("cart.saved", { n: count })}</p>
    </main>
  );
}
