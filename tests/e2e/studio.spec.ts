import { expect, test } from "@playwright/test";
import { JOURNAL_BODY_LIMIT } from "../../features/workbench/contracts";

test("a full-length Reflection entry survives transfer and reopening in Practice", async ({ page }, info) => {
  const signup = await page.request.post("/api/auth/signup", {
    headers: { origin: "http://127.0.0.1:3000" },
    data: {
      email: `long-practice-${Date.now()}@example.test`,
      password: "a private long practice fixture password",
    },
  });
  expect(signup.status()).toBe(201);
  const start = "A long rehearsal scenario\n\n";
  const end = "\n\nThis line is at the end of the original entry.";
  const phrase = "Record how the disagreement started and what each person wanted. ";
  const middle = phrase.repeat(Math.ceil(JOURNAL_BODY_LIMIT / phrase.length));
  const body = start + middle.slice(0, JOURNAL_BODY_LIMIT - start.length - end.length) + end;

  await page.goto("/reflection");
  await page.getByRole("textbox", { name: "What do you want to record today?" }).fill(body);
  await page.getByRole("button", { name: "Save entry" }).click();
  await page.getByRole("button", { name: "Take to Practice" }).click();
  await expect(page.getByRole("textbox", { name: "What would you like to practise saying?" })).toHaveValue(body);
  await page.setViewportSize({ width: 390, height: 830 });
  await page.screenshot({ path: info.outputPath("long-practice-draft-390.png") });
  await page.getByRole("button", { name: "Save for later" }).click();
  await expect(page.getByText("Private scenario saved.")).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: /^A long rehearsal scenario/ }).click();
  await expect(page.getByRole("button", { name: "Begin rehearsal" })).toBeVisible();
  await page.screenshot({ path: info.outputPath("long-practice-reopened-390.png") });
  await page.getByText("Show full scenario", { exact: true }).click();
  const fullScenario = page.locator("details p");
  await expect(fullScenario).toBeVisible();
  expect(await fullScenario.textContent()).toBe(body);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await fullScenario.evaluate(element => {
    element.ownerDocument.defaultView?.scrollTo(0, element.getBoundingClientRect().bottom + scrollY - 560);
  });
  await page.screenshot({ path: info.outputPath("long-practice-end-390.png") });
});

test("a reader can inspect a source and bring the synthesis into a private reflection", async ({
  page,
}, info) => {
  const signup = await page.request.post("/api/auth/signup", {
    headers: { origin: "http://127.0.0.1:3000" },
    data: {
      email: "reader-" + Date.now() + "@example.test",
      password: "a private library fixture password",
    },
  });
  expect(signup.status()).toBe(201);
  const title = "Decision Journal",
    snippet = "Write the expected outcome first.";
  const question = "How can I review a decision? " + "Compare the evidence and check what changed. ".repeat(20).trim();
  const summary = "Compare the result with what you expected. ".repeat(45).trim();
  const points = [
    { title: "Write the prediction first", text: "Record your assumptions before making the decision. ".repeat(34).trim(), sources: ["R1"] },
    { title: "Compare the evidence", text: "Look for alternative explanations as you review the result. ".repeat(28).trim(), sources: ["R1"] },
    { title: "Review the outcome", text: "Ask what evidence would make you change your mind. ".repeat(34).trim(), sources: ["R1"] },
  ];
  const limits = "A single decision offers limited evidence about the process. ".repeat(15).trim();
  const url = "https://example.test/decision-journal";
  const draft = [
    question, summary,
    ...points.map((point) => [point.title, point.text, "R1"].join("\n")),
    `Limits of the evidence\n${limits}`,
    `Sources used\nR1 · ${title} · 24 · ${url}`,
  ].join("\n\n");
  expect(draft.length).toBeGreaterThan(8000);
  await page.route("**/api/library", (route) =>
    route.fulfill({
      json:
        route.request().method() === "GET"
          ? { books: [title], canImport: false }
          : {
              answer: {
                summary,
                points,
                limits,
              },
              references: [
                {
                  key: "R1",
                  title,
                  snippet,
                  page: "24",
                  url,
                },
              ],
            },
    }),
  );
  await page.goto("/knowledge");
  await expect(page.getByText(title, { exact: true })).toBeVisible();
  await page.getByRole("textbox").fill(question);
  await page.getByRole("button", { name: "Ask the library" }).click();
  await expect(page.getByRole("blockquote")).toHaveText(snippet);
  await page.getByRole("textbox").fill("A different question I have not submitted.");
  await page.getByRole("button", { name: "Take to Reflection" }).click();
  const editor = page.getByLabel("What do you want to record today?");
  await expect(editor).toHaveValue(draft);
  await expect(page.getByText("No entries yet.")).toBeVisible();
  for (const width of [390, 1280]) {
    await page.setViewportSize({ width, height: 830 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.screenshot({ path: info.outputPath(`reflection-draft-${width}.png`) });
  }
  await page.getByRole("button", { name: "Save entry" }).click();
  await expect(page.getByRole("article")).toContainText(url);
  await page.reload();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(editor).toHaveValue(draft);
  await page.screenshot({ path: info.outputPath("reflection-reopened.png") });
});

test("save, reopen, rehearse and compare replies", async ({ page }, info) => {
  const signup = await page.request.post("/api/auth/signup", {
    headers: { origin: "http://127.0.0.1:3000" },
    data: {
      email: "studio-" + Date.now() + "@example.test",
      password: "a private practice fixture password",
    },
  });
  expect(signup.status()).toBe(201);
  await page.goto("/practice");
  for (const width of [390, 1280]) {
    await page.setViewportSize({ width, height: 830 });
    await expect(
      page.getByRole("heading", { name: "Practice", exact: true }),
    ).toBeVisible();
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
    await page.screenshot({
      path: info.outputPath("studio-" + width + ".png"),
    });
  }
  const scenario = "I need to renegotiate a deadline";
  await page
    .getByLabel("What would you like to practise saying?")
    .fill(scenario);
  await page.getByLabel("What do you want to achieve? (optional)").fill("Agree on a new deadline I can meet.");
  await page.getByRole("button", { name: "Save for later" }).click();
  await expect(page.getByText("Private scenario saved.")).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: scenario }).click();
  await expect(page.getByText(/Agree on a new deadline I can meet/)).toBeVisible();
  await page.getByRole("button", { name: "Begin rehearsal" }).click();
  const suggested = "Could we agree on a new deadline after checking what remains?";
  await page.route("**/api/practice", (route) => {
    if (route.request().method() !== "POST" || route.request().postDataJSON()?.kind !== "feedback") return route.fallback();
    return route.fulfill({ json: { feedback: { strength: "You stated the request.", adjustment: "Name the next step.", example: suggested } } });
  });
  for (const answer of [
    "Can we extend by a week?",
    "Could we deliver the first half tomorrow?",
  ]) {
    await page.getByLabel("What would you say?").fill(answer);
    await page.getByRole("button", { name: "Reply", exact: true }).click();
    await expect(
      page.getByText(answer, { exact: false }).first(),
    ).toBeVisible();
    if (answer.startsWith("Can")) {
      await page.getByRole("button", { name: "Get feedback on your reply" }).click();
      await expect(page.getByText("Name the next step.", { exact: false })).toBeVisible();
      await page.getByRole("button", { name: "Retry with suggested wording" }).click();
      await expect(page.getByLabel("What would you say?")).toHaveValue(suggested);
    } else {
      await page.getByRole("button", { name: "Retry this turn" }).click();
    }
  }
  await expect(page.getByRole("button", { name: "Continue here" })).toHaveCount(
    2,
  );
});

test("an error becomes a title-only principle, an applied decision and a revised principle", async ({ page }) => {
  const signup = await page.request.post("/api/auth/signup", {
    headers: { origin: "http://127.0.0.1:3000" },
    data: {
      email: "journal-" + Date.now() + "@example.test",
      password: "a private journal fixture password",
    },
  });
  expect(signup.status()).toBe(201);
  await page.setViewportSize({ width: 390, height: 830 });
  await page.goto("/reflection");
  await page.getByLabel("Entry type").selectOption("error");
  await page.getByLabel("What happened?").fill("I promised a deadline without checking delivery.");
  await page.getByLabel(/What would you try differently/).fill("Ask who owns delivery before committing.");
  await page.getByRole("button", { name: "Save entry" }).click();
  await page.getByRole("link", { name: "Create principle" }).click();
  await expect(page.getByLabel("Principle title")).toHaveValue("Ask who owns delivery before committing.");
  await expect(page.getByLabel("Explanation (optional)")).toHaveValue("");
  await page.getByRole("button", { name: "Save principle" }).click();
  await page.getByRole("button", { name: "Apply to a decision" }).click();
  await page.getByLabel("What are you deciding?").fill("Agree the next delivery date.");
  await page.getByLabel("What outcome do you expect?").fill("Confirm a reliable timeline.");
  await page.getByRole("button", { name: "Save decision" }).click();
  await page.getByRole("button", { name: "Record outcome" }).click();
  await page.getByLabel("What actually happened?").fill("Delivery needed another team's approval.");
  await page.getByLabel("How did you follow the principle?").selectOption("followed");
  await page.getByRole("button", { name: "Save outcome" }).click();
  await expect(page.getByText("Followed", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Review", exact: true }).click();
  await page.getByLabel("Principle title").fill("Ask who owns delivery and who approves it.");
  await page.getByLabel("Explanation (optional)").fill("The owner could not confirm approval.");
  await page.getByRole("button", { name: "Save version" }).click();
  await page.getByText("Version history", { exact: true }).click();
  await expect(page.getByText("The owner could not confirm approval.", { exact: true }).first()).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
