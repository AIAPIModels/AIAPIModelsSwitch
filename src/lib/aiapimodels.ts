import type { AppId } from "@/lib/api/types";
import type { Provider } from "@/types";

export function isAIAPIModelsProvider(app: AppId, provider: Provider) {
  const legacy = app === "claude" || app === "codex";
  return (
    app !== "gemini" &&
    provider.id ===
      (app === "codebuddy" ? "gpt-6.2-sol" : "aiapimodels-desktop") &&
    (provider.websiteUrl === "https://www.aiapimodels.com" ||
      (legacy && provider.name === "AIAPIModels"))
  );
}
