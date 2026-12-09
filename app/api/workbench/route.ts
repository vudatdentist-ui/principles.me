import { peopleApiError, requirePeopleMutation } from "@/features/people/api";
import { workbenchAction } from "@/features/workbench/contracts";
import { writeWorkbench } from "@/features/workbench/repository";

export async function POST(request: Request) {
  try {
    const { user, workspace } = await requirePeopleMutation(request);
    const text = await request.text();
    // JSON escapes can use six code units per code unit of journal content.
    if (text.length > 220_000) return Response.json({ error: "Invalid entry" }, { status: 413 });
    const parsed = workbenchAction.safeParse(JSON.parse(text));
    if (!parsed.success) return Response.json({ error: "Invalid entry" }, { status: 400 });
    const id = await writeWorkbench(parsed.data, workspace.id, user.id);
    return id
      ? Response.json({ id }, { headers: { "cache-control": "no-store" } })
      : Response.json({ error: "Entry changed or unavailable" }, { status: 409 });
  } catch (error) {
    if (error instanceof SyntaxError) return Response.json({ error: "Invalid entry" }, { status: 400 });
    return peopleApiError(error);
  }
}
