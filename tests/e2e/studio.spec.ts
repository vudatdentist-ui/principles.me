import { expect, test } from "@playwright/test";

test("a reader can inspect a source and bring the synthesis into a private reflection", async ({
  page,
}) => {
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
  await page.route("**/api/library", (route) =>
    route.fulfill({
      json:
        route.request().method() === "GET"
          ? { books: [title], canImport: false }
          : {
              answer: {
                summary: "Compare the result with what you expected.",
                points: [{ title: "Write the prediction first", text: snippet, sources: ["R1"] }],
                limits: "",
              },
              references: [
                {
                  key: "R1",
                  title,
                  snippet,
                  page: "24",
                },
              ],
            },
    }),
  );
  await page.goto("/knowledge");
  await expect(page.getByText(title, { exact: true })).toBeVisible();
  await page.getByRole("textbox").fill("How can I review a decision?");
  await page.getByRole("button", { name: "Ask the library" }).click();
  await expect(page.getByRole("blockquote")).toHaveText(snippet);
  await page.getByRole("button", { name: "Take to Reflection" }).click();
  await expect(
    page.getByLabel("What do you want to record today?"),
  ).toHaveValue(new RegExp(title));
  await expect(page.getByText("No entries yet.")).toBeVisible();
  await page.getByRole("button", { name: "Save entry" }).click();
  await expect(page.getByRole("article")).toContainText("Compare the result");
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
      page.getByRole("heading", { name: "Situation studio" }),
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
  await page.getByRole("button", { name: "Save for later" }).click();
  await expect(page.getByText("Private scenario saved.")).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: scenario }).click();
  await page.getByRole("button", { name: "Begin rehearsal" }).click();
  for (const answer of [
    "Can we extend by a week?",
    "Could we deliver the first half tomorrow?",
  ]) {
    await page.getByLabel("What would you say?").fill(answer);
    await page.getByRole("button", { name: "Reply", exact: true }).click();
    await expect(
      page.getByText(answer, { exact: false }).first(),
    ).toBeVisible();
    await page.getByRole("button", { name: "Retry this turn" }).click();
  }
  await expect(page.getByRole("button", { name: "Continue here" })).toHaveCount(
    2,
  );
});

test("an error becomes a principle, an applied decision and a revised rule", async ({ page }) => {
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
  await page.getByLabel("When does it apply?").fill("I promise a deadline");
  await expect(page.getByLabel("What will I do?")).toHaveValue("Ask who owns delivery before committing.");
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
  await page.getByLabel("What will I do?").fill("Ask who owns delivery and who approves it.");
  await page.getByLabel("Reason for the change").fill("The owner could not confirm approval.");
  await page.getByRole("button", { name: "Save version" }).click();
  await page.getByText("Version history", { exact: true }).click();
  await expect(page.getByText("The owner could not confirm approval.", { exact: false })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
