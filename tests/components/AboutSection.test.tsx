import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AboutSection } from "@/components/settings/AboutSection";

const update = vi.hoisted(() => ({
  hasUpdate: false,
  updateInfo: null as {
    currentVersion: string;
    availableVersion: string;
  } | null,
  isChecking: false,
  autoUpdateSupported: true,
  autoUpdateDownloading: false,
  readyUpdate: null as { version: string } | null,
  checkUpdate: vi.fn(async () => false),
  resetDismiss: vi.fn(),
  refreshAutoUpdate: vi.fn(async () => {}),
  startAutoDownload: vi.fn(async () => {}),
}));

const api = vi.hoisted(() => ({
  installUpdateAndRestart: vi.fn(async () => true),
  openPortableUpdateDownload: vi.fn(async () => {}),
  checkUpdates: vi.fn(async () => {}),
  openExternal: vi.fn(async () => {}),
}));

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: { version?: string }) =>
      options?.version !== undefined ? `${key}:${options.version}` : key,
  }),
}));

vi.mock("@/contexts/UpdateContext", () => ({
  useUpdate: () => update,
}));

vi.mock("@/lib/api", () => ({
  settingsApi: api,
  providersApi: { updateTrayMenu: vi.fn(async () => {}) },
}));

vi.mock("@/lib/toast", () => ({
  toast: { success: vi.fn(), error: vi.fn() },
}));

vi.mock("@/components/WhatsNewDialog", () => ({
  WhatsNewDialog: () => null,
}));

vi.mock("@tauri-apps/api/app", () => ({
  getVersion: vi.fn(async () => "4.0.59"),
}));

const AVAILABLE = {
  currentVersion: "4.0.59",
  availableVersion: "9.9.9",
};

async function renderAbout(autoUpdateEnabled = false) {
  render(
    <AboutSection isPortable={false} autoUpdateEnabled={autoUpdateEnabled} />,
  );
  await screen.findByText("common.version v4.0.62-aim.14");
}

describe("AboutSection update button", () => {
  beforeEach(() => {
    update.hasUpdate = false;
    update.updateInfo = null;
    update.isChecking = false;
    update.autoUpdateSupported = true;
    update.autoUpdateDownloading = false;
    update.readyUpdate = null;
    update.checkUpdate.mockResolvedValue(false);
  });

  it("opens our current release from release notes", async () => {
    await renderAbout();
    await userEvent.click(
      screen.getByRole("button", { name: "settings.releaseNotes" }),
    );
    expect(api.openExternal).toHaveBeenCalledWith(
      "https://github.com/AIAPIModels/AIAPIModelsSwitch/releases/tag/v4.0.62-aim.14",
    );
  });

  it("opens our exact published tag without installing unsigned updates", async () => {
    update.hasUpdate = true;
    update.updateInfo = AVAILABLE;
    await renderAbout();

    const button = screen.getByRole("button", {
      name: "settings.updateTo:9.9.9",
    });
    expect(button).toBeEnabled();

    await userEvent.click(button);
    expect(api.openExternal).toHaveBeenCalledWith(
      "https://github.com/AIAPIModels/AIAPIModelsSwitch/releases/tag/v9.9.9",
    );
    expect(api.installUpdateAndRestart).not.toHaveBeenCalled();
  });

  it("disables the button while checking for updates", async () => {
    update.isChecking = true;
    await renderAbout();

    expect(
      screen.getByRole("button", { name: "settings.checking" }),
    ).toBeDisabled();
  });

  it("runs an update check when no update is pending", async () => {
    await renderAbout();

    await userEvent.click(
      screen.getByRole("button", { name: "settings.checkForUpdates" }),
    );
    expect(update.checkUpdate).toHaveBeenCalledTimes(1);
  });
});
