import { compareVersions } from "./version";

const REPOSITORY = "AIAPIModels/AIAPIModelsSwitch";
export const REPO_URL = `https://github.com/${REPOSITORY}`;
export const RELEASES_URL = `${REPO_URL}/releases`;
// Release builds take their identity from the same tag that publishes the assets.
export const SWITCH_VERSION = (
  import.meta.env.VITE_SWITCH_TAG || "v4.0.62-aim.14"
).replace(/^v/, "");
const tagPattern = /^v(\d+\.\d+\.\d+(?:-aim\.\d+)?)$/;
export function releaseUrl(version: string) {
  return tagPattern.test(`v${version}`)
    ? `${RELEASES_URL}/tag/v${version}`
    : RELEASES_URL;
}

export type UpdateChannel = "stable" | "beta";

export interface UpdateInfo {
  currentVersion: string;
  availableVersion: string;
  notes?: string;
  pubDate?: string;
}

/** 自动更新在后台下好、等用户确认安装的版本（后端 `app_update::ReadyUpdate`）。 */
export interface ReadyUpdate {
  version: string;
  notes?: string | null;
}

/** 后端 `app_update::AutoUpdateStatus`。 */
export interface AutoUpdateStatus {
  /** 这台机器能不能自动安装（便携版、Linux 非 AppImage 不行） */
  supported: boolean;
  /** 自动下载开关是否打开 */
  enabled: boolean;
  downloading: boolean;
  ready: ReadyUpdate | null;
  /** 有应用在用路由服务：重启会切断进行中的请求 */
  routingInUse: boolean;
}

/** 待安装版本变了的事件，载荷是 {@link ReadyUpdate}；null 表示下好的版本被撤回 */
export const UPDATE_READY_EVENT = "app-update-ready";

export interface CheckOptions {
  timeout?: number;
  channel?: UpdateChannel;
}

export async function checkForUpdate(
  opts: CheckOptions = {},
): Promise<
  { status: "up-to-date" } | { status: "available"; info: UpdateInfo }
> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), opts.timeout ?? 30000);
  try {
    const response = await fetch(
      `https://api.github.com/repos/${REPOSITORY}/releases/latest`,
      {
        signal: controller.signal,
        credentials: "omit",
        cache: "no-store",
        redirect: "error",
      },
    );
    if (!response.ok)
      throw new Error(`GitHub Releases (HTTP ${response.status})`);
    const release = await response.json();
    const availableVersion = tagPattern.exec(release?.tag_name)?.[1];
    if (!availableVersion || release.draft || release.prerelease) {
      throw new Error("Invalid AIAPIModelsSwitch release");
    }
    if (compareVersions(availableVersion, SWITCH_VERSION) <= 0)
      return { status: "up-to-date" };
    return {
      status: "available",
      info: {
        currentVersion: SWITCH_VERSION,
        availableVersion,
        notes: typeof release.body === "string" ? release.body : undefined,
        pubDate: release.published_at,
      },
    };
  } finally {
    clearTimeout(timer);
  }
}
