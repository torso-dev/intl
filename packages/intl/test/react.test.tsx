import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { createIntl } from "../src/index.ts";
import { IntlProvider, T, useIntl } from "../src/react.tsx";

const intl = await createIntl({
  locales: "fr",
  catalogues: [
    {
      v: 1,
      locale: "en",
      messages: {
        hello: "Hello {$name}",
        terms: "Read the {#link}terms{/link} and {#b}notes{/b}.{#br/}",
        count: "{$n :integer} files",
        unclosed: "A {#b}bold end",
        stray: "x{/b}y",
      },
    },
    { v: 1, locale: "fr", messages: { hello: "Bonjour {$name}" } },
  ],
});

const html = (node: React.ReactNode) =>
  renderToStaticMarkup(<IntlProvider intl={intl}>{node}</IntlProvider>);

describe("<T>", () => {
  it("isolates string values with <bdi>", () => {
    expect(html(<T id="hello" values={{ name: "علي" }} />)).toBe(
      'Bonjour <bdi dir="auto">علي</bdi>',
    );
  });

  it("doesn't isolate numbers in their own direction", () => {
    // Falls back to English, so it's marked lang="en".
    expect(html(<T id="count" values={{ n: 3 }} />)).toBe(
      '<span lang="en" dir="ltr">3 files</span>',
    );
  });

  it("renders markup through components, and only through them", () => {
    const out = html(
      <T
        id="terms"
        components={{
          link: <a href="/terms" />,
          b: (children) => <strong>{children}</strong>,
          br: <br />,
        }}
      />,
    );
    expect(out).toBe(
      '<span lang="en" dir="ltr">Read the <a href="/terms">terms</a> and <strong>notes</strong>.<br/></span>',
    );
    // Without components, tags render just their content: never as HTML.
    expect(html(<T id="terms" />)).toBe(
      '<span lang="en" dir="ltr">Read the terms and notes.</span>',
    );
  });

  it("closes unclosed tags and ignores stray ones", () => {
    expect(html(<T id="unclosed" components={{ b: <b /> }} />)).toContain("A <b>bold end</b>");
    expect(html(<T id="stray" components={{ b: <b /> }} />)).toContain("xy");
  });

  it("escapes values: text is never markup", () => {
    expect(html(<T id="hello" values={{ name: "<img src=x onerror=alert(1)>" }} />)).toBe(
      'Bonjour <bdi dir="auto">&lt;img src=x onerror=alert(1)&gt;</bdi>',
    );
  });
});

function ShowLocale() {
  const { t, locale, dir } = useIntl();
  return <p>{`${locale} ${dir} ${t("hello", { name: "A" })}`}</p>;
}

function NeedsProvider() {
  useIntl();
  return null;
}

describe("useIntl", () => {
  it("gives t, locale and dir", () => {
    expect(html(<ShowLocale />)).toBe("<p>fr ltr Bonjour ⁨A⁩</p>");
  });

  it("throws outside a provider", () => {
    expect(() => renderToStaticMarkup(<NeedsProvider />)).toThrow(/IntlProvider/);
  });
});
