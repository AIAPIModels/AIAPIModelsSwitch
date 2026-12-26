import { afterEach, expect, it, vi } from "vitest";
import { checkForUpdate, releaseUrl, SWITCH_VERSION } from "@/lib/updater";

function mockRelease(tag_name: string, fields: object = {}) {
  const fetcher = vi.fn(
    async () => new Response(JSON.stringify({ tag_name, ...fields })),
  );
  vi.stubGlobal("fetch", fetcher);
  return fetcher;
}
afterEach(() => vi.unstubAllGlobals());

it("checks only our latest release and handles numeric aim suffixes", async () => {
  const fetcher = mockRelease("v4.0.62-aim.100", {
    html_url: "https://example.invalid/",
  });
  expect(await checkForUpdate()).toMatchObject({
    status: "available",
    info: {
      currentVersion: SWITCH_VERSION,
      availableVersion: "4.0.62-aim.100",
    },
  });
  expect(fetcher).toHaveBeenCalledWith(
    "https://api.github.com/repos/AIAPIModels/AIAPIModelsSwitch/releases/latest",
    expect.objectContaining({ credentials: "omit", redirect: "error" }),
  );
  expect(releaseUrl("4.0.62-aim.100")).toBe(
    "https://github.com/AIAPIModels/AIAPIModelsSwitch/releases/tag/v4.0.62-aim.100",
  );
});
it.each(["v4.0.62-aim.9", "v4.0.62-aim.10", "v" + SWITCH_VERSION, "v4.0.61"])(
  "ignores current or older release %s",
  async (tag) => {
    mockRelease(tag);
    expect(await checkForUpdate()).toEqual({ status: "up-to-date" });
  },
);
it("rejects untrusted release formats and drafts", async () => {
  for (const [tag, fields] of [
    ["v9.0.0/../../", {}],
    ["v9.0.0", { draft: true }],
    ["v9.0.0", { prerelease: true }],
  ] as const) {
    mockRelease(tag, fields);
    await expect(checkForUpdate()).rejects.toThrow("Invalid");
  }
});
it("reports API failure separately from up to date", async () => {
  vi.stubGlobal("fetch", async () => new Response(null, { status: 403 }));
  await expect(checkForUpdate()).rejects.toThrow("403");
});
