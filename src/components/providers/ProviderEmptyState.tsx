import { Server } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { AppId } from "@/lib/api/types";
import { appHas } from "@/config/appSpecs";

interface ProviderEmptyStateProps {
  appId: AppId;
  onCreate?: () => void;
  onImport?: () => void;
}

export function ProviderEmptyState({ appId }: ProviderEmptyStateProps) {
  const { t, i18n } = useTranslation();
  // Pi / MiniMax Code / Oh My Pi 的"当前供应商"可以是原生应用自管的内置账号（不在可管理的
  // live 节点里），没有可导入的内容，列表也不提供导入按钮，因此不能沿用
  // "请点击导入当前配置"的通用文案。
  const emptyCopyNs =
    appId === "pi" ||
    appId === "mcode" ||
    appId === "dsh" ||
    appId === "kimi" ||
    appId === "qoder" ||
    appId === "omp" ||
    appId === "workbuddy" ||
    appId === "codebuddy"
      ? appId
      : null;
  // 「切换只替换关键字段」只对切换式应用成立（能力表的 editorView）
  const showKeyFieldsHint = appHas(appId, "editorView");

  return (
    <div className="flex flex-col items-center justify-center px-6 py-16 text-center">
      <div
        data-tour="provider-empty"
        className="flex max-w-lg flex-col items-center rounded-panel px-6 py-4"
      >
        <div className="mb-5 flex h-14 w-14 items-center justify-center rounded-2xl border border-border bg-subtle text-fg-2">
          <Server className="h-6 w-6" strokeWidth={1.5} aria-hidden="true" />
        </div>
        <h2 className="text-section text-fg-1">
          {emptyCopyNs
            ? t(`${emptyCopyNs}.empty.title`)
            : t("provider.noProviders")}
        </h2>
        {(appId === "pi" || appId === "omp") && (
          <p className="mt-2 max-w-lg text-body text-fg-2">
            {t(`${emptyCopyNs}.empty.description`)}
          </p>
        )}
        {showKeyFieldsHint && (
          <p className="mt-2 max-w-lg text-body text-fg-2">
            {t("provider.noProvidersDescriptionKeyFields")}
          </p>
        )}
        {(appId === "claude" || appId === "codex") && (
          <p className="mt-2 max-w-lg text-body text-fg-2">
            {i18n.language.startsWith("zh")
              ? "点击右上角登录 AIAPIModels，自动配置 Claude Code 和 Codex。"
              : "Sign in to AIAPIModels at the top right to set up Claude Code and Codex."}
          </p>
        )}
      </div>
    </div>
  );
}
