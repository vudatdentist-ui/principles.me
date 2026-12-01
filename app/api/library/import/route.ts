export function POST() {
  return Response.json({ error: "precomputed-import-only" }, {
    status: 410,
    headers: { "cache-control": "no-store" },
  });
}
