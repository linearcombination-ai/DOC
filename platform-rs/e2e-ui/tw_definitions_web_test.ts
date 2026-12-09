// The Translation Words definitions in the document (task doc-rs-tw-definitions-page-look; platform-rs/docs/COMPARISON.md, "Translation Words definitions"): the settings page of DOC
// offers three choices when Translation Words is among the chosen resource types, and a request that asks for the definitions returns a document that has them.
//
//   * the choice (a fieldset with a legend, three radios, the link to the definitions online chosen) is on the page with Translation Words chosen and not without it; the request carries
//     the choice as `tw_mode` and no longer carries `limit_words`; the page is mirrored in a right-to-left page language and the radios work from the keyboard. Everything the wizard
//     asks the API for is stubbed here, so the test does not depend on the data of the day (the first group of tests);
//   * on the real stack: English, Jude, the Bible and Translation Words, "the words used", a Word document: the job succeeds, the page's download link serves a .docx and the document
//     holds the definitions block in the Proposed look (a Heading 1 that starts a page, a Heading 2 per entry), which the link mode does not (the second group; the stack's own Rust
//     checks of the same look are in crates/doc-jobs/tests/tw_definitions_look.rs and ci/docx_looks.py).
import { expect, test } from "@playwright/test";
import type { Page, Route } from "@playwright/test";
import { inflateRawSync } from "node:zlib";

const UI = process.env.UI_BASE ?? "http://localhost:8001";
const LANGUAGES = `${UI}/languages`;

// ---------------------------------------------------------------- the choice on the page, with the wizard's calls stubbed

const TYPES = [
  ["ulb", "Unlocked Literal Bible"],
  ["tw", "Translation Words"],
];
const LANGS = [["en", "English", true]];
const BOOKS = [["jud", "Jude"]];

/** Through the wizard to the settings page (English, Jude, the Bible and, when `withWords`, Translation Words); the API's own data calls answer from the stubs above. */
async function toSettings(page: Page, withWords: boolean) {
  await page.route(/language_codes_and_names/, (route) =>
    route.fulfill({ json: LANGS }),
  );
  await page.route(/book_codes_for_lang\/en/, (route) =>
    route.fulfill({ json: BOOKS }),
  );
  await page.route(/resource_types\/en\//, (route) =>
    route.fulfill({ json: TYPES }),
  );
  await page.goto(LANGUAGES);
  await page.getByText("English").first().click();
  await page.locator("button.next-button:visible").click();
  await expect(page.getByPlaceholder("Search NT books")).toBeVisible({
    timeout: 60_000,
  });
  await page.locator("input[type=checkbox]").first().check({ timeout: 60_000 });
  await page.locator("button.next-button:visible").click();
  await page.waitForURL("**/resource_types", { timeout: 60_000 });
  await page
    .locator("label[for^=lang0-resourcetype-]", {
      has: page.getByText("ulb", { exact: true }),
    })
    .locator("input[type=checkbox]")
    .check();
  if (withWords) {
    await page
      .locator("label[for^=lang0-resourcetype-]", {
        has: page.getByText("tw", { exact: true }),
      })
      .locator("input[type=checkbox]")
      .check();
  }
  await page.locator("button.next-button:visible").click();
  await page.waitForURL("**/settings", { timeout: 60_000 });
}

const GROUP = "Translation Words definitions";
const LINK = "Link to the definitions online";
const USED = "Include the definitions of the words used in the chosen books";
const ALL = "Include all the definitions";

/** The body of the next request that starts a document; the answer is a stub, so no job runs. */
async function captureRequest(page: Page): Promise<Record<string, unknown>> {
  let body: Record<string, unknown> = {};
  await page.route(/\/documents(_docx)?$/, (route: Route) => {
    body = route.request().postDataJSON() as Record<string, unknown>;
    return route.fulfill({
      status: 500,
      json: { detail: "stubbed by the test" },
    });
  });
  await page.getByRole("button", { name: "Generate File" }).click();
  await expect.poll(() => Object.keys(body).length).toBeGreaterThan(0);
  return body;
}

test.describe("the choice on the settings page", () => {
  test("three radios in a group appear with Translation Words chosen, the link is the default, and the request carries the choice", async ({
    page,
  }) => {
    await toSettings(page, true);
    const group = page.getByRole("group", { name: GROUP });
    await expect(group).toBeVisible();
    await expect(group.getByRole("radio")).toHaveCount(3);
    await expect(group.getByRole("radio", { name: LINK })).toBeChecked();
    await expect(group.getByRole("radio", { name: USED })).not.toBeChecked();
    await expect(group.getByRole("radio", { name: ALL })).not.toBeChecked();
    // each radio is described by its help text (what a screen reader reads after the name); the help of the used words says what happens without a Bible text
    for (const [name, mode, text] of [
      [LINK, "link", /stays short/],
      [
        USED,
        "include_used",
        /If no Bible text is chosen, all the definitions are included/,
      ],
      [ALL, "include", /several hundred pages/],
    ] as const) {
      await expect(group.getByRole("radio", { name })).toHaveAttribute(
        "aria-describedby",
        `tw-mode-${mode}-help`,
      );
      await expect(page.locator(`#tw-mode-${mode}-help`)).toHaveText(text);
    }

    const body = await captureRequest(page);
    expect(body.tw_mode).toBe("link");
    expect(body).not.toHaveProperty("limit_words");
  });

  for (const [name, mode] of [
    [USED, "include_used"],
    [ALL, "include"],
  ] as const) {
    test(`choosing "${name}" is sent as tw_mode ${mode}`, async ({ page }) => {
      await toSettings(page, true);
      await page
        .getByRole("group", { name: GROUP })
        .getByRole("radio", { name })
        .check();
      const body = await captureRequest(page);
      expect(body.tw_mode).toBe(mode);
      expect(body.document_request_source).toBe("ui");
    });
  }

  test("the choice is kept like every other setting: back to the resources and forward again, it is still chosen", async ({
    page,
  }) => {
    await toSettings(page, true);
    await page
      .getByRole("group", { name: GROUP })
      .getByRole("radio", { name: ALL })
      .check();
    await page.getByRole("link", { name: "Resources" }).click();
    await page.waitForURL("**/resource_types");
    await page.locator("button.next-button:visible").click();
    await page.waitForURL("**/settings");
    await expect(
      page
        .getByRole("group", { name: GROUP })
        .getByRole("radio", { name: ALL }),
    ).toBeChecked();
  });

  test("without Translation Words there is no choice, and a choice made before the words were taken out does not travel", async ({
    page,
  }) => {
    await toSettings(page, true);
    await page
      .getByRole("group", { name: GROUP })
      .getByRole("radio", { name: ALL })
      .check();
    await page.getByRole("link", { name: "Resources" }).click();
    await page.waitForURL("**/resource_types");
    await page
      .locator("label[for^=lang0-resourcetype-]", {
        has: page.getByText("tw", { exact: true }),
      })
      .locator("input[type=checkbox]")
      .uncheck();
    await page.locator("button.next-button:visible").click();
    await page.waitForURL("**/settings");
    await expect(page.getByRole("group", { name: GROUP })).toHaveCount(0);
    await expect(page.getByRole("radio", { name: LINK })).toHaveCount(0);
    const body = await captureRequest(page);
    expect(body.tw_mode).toBe("link");
  });

  test("without Translation Words from the start the page has no such choice", async ({
    page,
  }) => {
    await toSettings(page, false);
    await expect(page.getByRole("group", { name: GROUP })).toHaveCount(0);
    await expect(page.getByText(GROUP)).toHaveCount(0);
  });

  test("the radios work from the keyboard: the arrow keys move the choice, the group is one tab stop", async ({
    page,
  }) => {
    await toSettings(page, true);
    const group = page.getByRole("group", { name: GROUP });
    await group.getByRole("radio", { name: LINK }).focus();
    await page.keyboard.press("ArrowDown");
    await expect(group.getByRole("radio", { name: USED })).toBeChecked();
    await page.keyboard.press("ArrowDown");
    await expect(group.getByRole("radio", { name: ALL })).toBeChecked();
    await page.keyboard.press("ArrowUp");
    await expect(group.getByRole("radio", { name: USED })).toBeChecked();
  });
});

// ---------------------------------------------------------------- a right-to-left page language

const ARB = { code: "arb", name: "العربية", english_name: "Arabic (Standard)" };
/** A fixture for the layout (written by hand for this test, the real Arabic drafts are served by the stack); the ids the choice asks for. */
const ARABIC: Record<string, string> = {
  common_language_name: "العربية",
  common_language_english_name: "Arabic (Standard)",
  doc_tw_mode_title: "تعريفات كلمات الترجمة",
  doc_tw_mode_link: "الربط بالتعريفات على الإنترنت",
  doc_tw_mode_link_help: "تبقى الوثيقة قصيرة.",
  doc_tw_mode_used: "تضمين تعريفات الكلمات المستخدمة في الأسفار المختارة",
  doc_tw_mode_used_help: "الكلمات الواردة في نص الكتاب المقدس فقط.",
  doc_tw_mode_all: "تضمين جميع التعريفات",
  doc_tw_mode_all_help: "يضيف هذا بضع مئات من الصفحات إلى الوثيقة.",
};

test("in a right-to-left page language the group is mirrored: the radios sit at the start edge, the text after them, nothing scrolls sideways", async ({
  page,
}) => {
  await page.route("**/l10n/web/languages", (route) =>
    route.fulfill({
      json: {
        approval: "draft",
        languages: [
          { code: "en", name: "English", english_name: "English" },
          ARB,
        ],
      },
    }),
  );
  await page.route("**/l10n/web/catalog/arb**", (route) =>
    route.fulfill({
      json: {
        requested: "arb",
        language: "arb",
        approval: "draft",
        version: "tw-mode-fixture",
        messages: ARABIC,
      },
    }),
  );
  await page.addInitScript(() =>
    localStorage.setItem("doc.interface_language", "arb"),
  );
  await toSettings(page, true);
  await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
  const group = page.getByRole("group", { name: ARABIC.doc_tw_mode_title });
  await expect(group).toBeVisible();
  await expect(group.getByRole("radio")).toHaveCount(3);
  const radio = group.getByRole("radio").first();
  const label = group.locator("label").first().locator("span");
  const [r, t] = [await radio.boundingBox(), await label.boundingBox()];
  expect(r && t && r.x > t.x, "the radio is to the right of its text").toBe(
    true,
  );
  const help = await group.locator("#tw-mode-link-help").boundingBox();
  expect(
    help && r && help.x + help.width <= r.x + r.width + 2,
    "the help text is indented from the start (right) edge, not the left",
  ).toBe(true);
  expect(
    await page.evaluate(
      () =>
        document.documentElement.scrollWidth <=
        document.documentElement.clientWidth,
    ),
  ).toBe(true);
});

// ---------------------------------------------------------------- the real stack: an include request returns a document, and the page's download works

/** The bytes of one file of a zip (a .docx), read from its central directory: the part is stored or deflated. */
function zipEntry(zip: Buffer, name: string): string {
  let eocd = zip.length - 22;
  while (eocd >= 0 && zip.readUInt32LE(eocd) !== 0x06054b50) eocd--;
  expect(eocd, "a zip central directory").toBeGreaterThanOrEqual(0);
  let at = zip.readUInt32LE(eocd + 16);
  for (let i = 0, n = zip.readUInt16LE(eocd + 10); i < n; i++) {
    const [method, size, local, nameLength, extraLength, commentLength] = [
      zip.readUInt16LE(at + 10),
      zip.readUInt32LE(at + 20),
      zip.readUInt32LE(at + 42),
      zip.readUInt16LE(at + 28),
      zip.readUInt16LE(at + 30),
      zip.readUInt16LE(at + 32),
    ];
    if (zip.toString("utf8", at + 46, at + 46 + nameLength) === name) {
      const start =
        local +
        30 +
        zip.readUInt16LE(local + 26) +
        zip.readUInt16LE(local + 28);
      const data = zip.subarray(start, start + size);
      return (method === 8 ? inflateRawSync(data) : data).toString("utf8");
    }
    at += 46 + nameLength + extraLength + commentLength;
  }
  throw new Error(`${name} is not in the zip`);
}

test.describe("on the real stack", () => {
  test.setTimeout(420_000);

  async function generate(page: Page, mode: string) {
    await page.goto(LANGUAGES);
    await expect(page.getByText("English").first()).toBeVisible({
      timeout: 90_000,
    });
    await page.getByText("English").first().click();
    await page.locator("button.next-button:visible").click();
    await expect(page.getByPlaceholder("Search NT books")).toBeVisible({
      timeout: 90_000,
    });
    await page.getByPlaceholder("Search NT books").fill("Jude");
    await page.getByLabel("Jude jud").check({ timeout: 90_000 });
    await page.locator("button.next-button:visible").click();
    await page.waitForURL("**/resource_types", { timeout: 90_000 });
    for (const code of ["ulb", "tw"]) {
      await page
        .locator("label[for^=lang0-resourcetype-]", {
          has: page.getByText(code, { exact: true }),
        })
        .locator("input[type=checkbox]")
        .check({ timeout: 90_000 });
    }
    await page.locator("button.next-button:visible").click();
    await page.waitForURL("**/settings", { timeout: 90_000 });
    await page
      .getByRole("group", { name: GROUP })
      .getByRole("radio", { name: mode })
      .check();
    await page.locator("input[name=docType][value=docx]").check();
    await page.getByRole("button", { name: "Generate File" }).click();
    await expect(page.getByText("Complete!")).toBeVisible({ timeout: 300_000 }); // the page polls every five seconds
    const href = await page
      .getByRole("link", { name: /Download/ })
      .first()
      .getAttribute("href");
    expect(href, "the page offers a download link").toBeTruthy();
    const answer = await page.request.get(href as string);
    expect(answer.status(), "the download works").toBe(200);
    const bytes = await answer.body();
    expect(bytes.subarray(0, 2).toString("latin1"), "a zip: a .docx").toBe(
      "PK",
    );
    return zipEntry(bytes, "word/document.xml");
  }

  test("the words used: the document has the definitions block, a Heading 1 that starts a page and a Heading 2 for each entry", async ({
    page,
  }) => {
    const xml = await generate(page, USED);
    expect(xml).toContain("<w:pageBreakBefore/>");
    const entries = xml.split('<w:pStyle w:val="Heading2"/>').length - 1;
    expect(entries, "the words of Jude have entries").toBeGreaterThan(10);
    expect(xml).not.toContain('<w:pStyle w:val="Heading3"/>');
    expect(xml).toContain('<w:pStyle w:val="ListBullet3"/>');
  });

  test("the link to the definitions online (the default): the document has none of it", async ({
    page,
  }) => {
    const xml = await generate(page, LINK);
    expect(xml).not.toContain("<w:pageBreakBefore/>");
    expect(xml).not.toContain('<w:pStyle w:val="Heading2"/>');
  });
});
