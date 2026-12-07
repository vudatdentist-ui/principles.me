#!/usr/bin/env node

import { readFileSync } from "node:fs";
import { checkUiContracts } from "./check-ui-contracts.mjs";

function read(path) {
  return readFileSync(path, "utf8");
}

function requireCondition(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

const agents = read("AGENTS.md");
const context = read("PROJECT_CONTEXT.md");
const shell = read("features/shell/app-shell.tsx");
const analytics = read("features/analytics/product-insights.ts");
const exportRoute = read("app/api/account/export/route.ts");
const deleteRoute = read("app/api/account/delete/route.ts");
const logger = read("lib/observability/logger.ts");

requireCondition(agents.split(/\r?\n/).length <= 180, "AGENTS.md must remain a map, not an encyclopedia.");
requireCondition(agents.includes("CURRENT SOURCE OF TRUTH"), "AGENTS.md must identify current source of truth.");
const [, currentProduct] = context.match(/^## Current product direction\s*\n([\s\S]*?)(?=^## )/m) ?? [];
requireCondition(currentProduct, "PROJECT_CONTEXT.md must describe current product direction.");
const [, tabs] = shell.match(/^const tabs[^\n]*= \[\s*\n([\s\S]*?)^\];/m) ?? [];
const routes = Array.from((tabs ?? "").matchAll(/href: "(\/[^"]+)"/g), ([, route]) => route);
requireCondition(routes.length > 0, "Could not read primary routes from features/shell/app-shell.tsx.");
for (const route of routes) {
  requireCondition(
    currentProduct.includes(`\`${route}\``),
    `PROJECT_CONTEXT.md must describe primary route ${route} in Current product direction.`,
  );
}

for (const forbidden of ["content", "statement", "learning", "surprise", "rule", "email", "metadata"]) {
  const selectPattern = new RegExp(`SELECT[^;]*\\b${forbidden}\\b`, "is");
  requireCondition(!selectPattern.test(analytics), `Product analytics must not select raw ${forbidden}.`);
}
requireCondition(analytics.includes("workspace_id, event_type, happened_at"), "Product analytics must stay event-metadata only.");

for (const route of [exportRoute, deleteRoute]) {
  requireCondition(route.includes("assertTrustedOrigin"), "Sensitive account routes must enforce trusted origin.");
  requireCondition(route.includes("verifyPassword"), "Sensitive account routes must require password re-authentication.");
  requireCondition(route.includes("consumeRateLimit"), "Sensitive account routes must be rate limited.");
}
requireCondition(deleteRoute.includes('z.literal("DELETE MY ACCOUNT")'), "Account deletion needs explicit destructive confirmation.");

for (const key of ["password", "token", "secret", "prompt", "content", "question", "email"]) {
  requireCondition(logger.toLowerCase().includes(key), `Observability redaction must cover ${key}.`);
}

checkUiContracts();
process.stdout.write("QUALITY_GATE_OK=1\n");
