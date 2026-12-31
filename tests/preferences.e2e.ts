import { test, expect } from "@playwright/test";
import { mockDesktop, preview } from "./desktop";

test("settings glide across multiple tabs and respect reduced motion", async ({page}) => {
  await mockDesktop(page, true);
  await page.emulateMedia({reducedMotion: "no-preference"});
  await page.goto("/");
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  const tabs = page.getByRole("tablist", {name: "Settings", exact: true});
  const motion = () => tabs.evaluate(list => getComputedStyle(list, "::before").transitionDuration);
  const editor = tabs.getByRole("tab", {name: "Preferred editor", exact: true});
  const files = tabs.getByRole("tab", {name: "Files", exact: true});

  await editor.click();
  await expect(editor).toHaveAttribute("aria-selected", "true");
  expect(await editor.evaluate(tab => getComputedStyle(tab).borderColor)).toBe(
    await files.evaluate(tab => getComputedStyle(tab).borderColor));
  expect(await motion()).toContain("0.18s");
  await editor.press("ArrowRight");
  await expect(files).toBeFocused();
  expect(await motion()).toContain("0.18s");
  await page.emulateMedia({reducedMotion: "reduce"});
  expect(await motion()).toBe("0s");
});

test("settings switches align right and both sliders follow the theme accent", async ({page}) => {
  await mockDesktop(page, true);
  await page.emulateMedia({reducedMotion: "reduce"});
  await page.goto("/");
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  const dialog = page.getByRole("dialog", {name: "Your workspace"});
  await dialog.getByRole("button", {name: "#b692f6", exact: true}).click();
  for (const [name, value, fill] of [["Interface size", "125", "50%"], ["Font size", "22", "100%"]]) {
    const slider = dialog.getByRole("slider", {name, exact: true});
    await slider.fill(value);
    await expect(slider).toHaveValue(value);
    expect(await slider.evaluate(input => getComputedStyle(input).getPropertyValue("--slider-fill").trim())).toBe(fill);
    await expect(slider).toHaveCSS("accent-color", "rgb(182, 146, 246)");
  }
  const filesTab = dialog.getByRole("tab", {name: "Files", exact: true});
  await filesTab.click();
  await expect(filesTab).toHaveAttribute("aria-selected", "true");
  expect(await filesTab.evaluate(tab => getComputedStyle(tab.parentElement!, "::before").transitionDuration)).toBe("0s");
  const toggle = dialog.getByRole("checkbox", {name: "Open SFTP after connecting via SSH"});
  const layout = await toggle.evaluate(input => {
    const row = input.closest("label")!;
    const text = row.querySelector("span")!.getBoundingClientRect();
    const control = input.getBoundingClientRect();
    return {textLeft: text.left, controlLeft: control.left, endGap: row.getBoundingClientRect().right - control.right};
  });
  expect(layout.controlLeft).toBeGreaterThan(layout.textLeft);
  expect(layout.endGap).toBeLessThan(2);
  const checked = await toggle.isChecked();
  await toggle.press("Space");
  expect(await toggle.isChecked()).toBe(!checked);
});

test("release notifications default to on and remember acknowledged releases", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).updateRelease = {version: "9.10.0", notes: "", installable: false};
  });
  const requests = () => page.evaluate(() => (window as any).updateChecks ?? 0);
  await page.goto("/");
  const notice = page.getByRole("button", {name: "Version 9.10.0 available"});
  const settings = page.getByRole("button", {name: "Settings", exact: true});
  const toggle = page.getByRole("checkbox", {name: "In-app notifications"});
  const save = page.getByRole("button", {name: "Save changes", exact: true});
  await expect(notice).toBeVisible();
  await page.reload();
  await expect(notice).toBeVisible();
  await page.getByRole("button", {name: "Dismiss release notice"}).click();
  await expect(notice).toBeHidden();

  await page.reload();
  await expect.poll(requests).toBe(1);
  await settings.click();
  await expect(toggle).toHaveCount(0);
  await page.getByRole("tab", {name: "Updates"}).click();
  await expect(toggle).toBeChecked();
  await expect(page.getByRole("checkbox", {name: "Windows notifications"})).toBeVisible();
  await expect(page.getByText("Show a notice in TermiX when a stable release is available.")).toHaveCount(0);
  await preview(page, "TermiX-Updates-settings");
  await expect(notice).toBeHidden();
  await toggle.uncheck();
  await save.click();
  await page.reload();
  await settings.click();
  await page.getByRole("tab", {name: "Updates"}).click();
  await expect(toggle).not.toBeChecked();
  expect(await requests()).toBe(0);
});

test("one-click update verifies before installing and allows retry after a bad signature or busy workspace", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).updateRelease = {version: "9.10.0", notes: "Release notes", installable: true};
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  await page.getByRole("tab", {name: "Updates"}).click();
  await page.getByRole("button", {name: "Check for updates"}).click();
  await expect(page.getByText("Release notes", {exact: true})).toBeVisible();
  const download = page.getByRole("button", {name: "Update and restart"});
  const install = page.getByRole("button", {name: "Install and restart", exact: true});
  const installCalls = () => page.evaluate(() => (window as any).testCalls.filter((call: any) => call.command === "update_install").length);
  await download.click();
  await expect(page.getByRole("progressbar", {name: "Update download progress"})).toHaveAttribute("value", "640");
  await expect(install).toHaveCount(0);
  await page.evaluate(() => {
    const mock = window as any;
    mock.updateFailure = "update_signature";
    mock.completeUpdate();
  });
  await expect(page.getByRole("alert")).toContainText("signature could not be verified");
  await expect(install).toHaveCount(0);
  expect(await installCalls()).toBe(0);
  await download.click();
  await page.evaluate(() => {
    const mock = window as any;
    mock.updateFailure = null;
    mock.installFailure = "update_workspace_busy";
    mock.completeUpdate();
  });
  await expect(page.getByText("Installer verified", {exact: false})).toBeVisible();
  await expect(page.getByRole("alert")).toContainText("Finish SFTP transfers");
  expect(await installCalls()).toBe(1);
  await page.getByRole("button", {name: "Discard download"}).click();
  await expect(install).toHaveCount(0);
  await download.click();
  await page.evaluate(() => {
    const mock = window as any;
    mock.installFailure = null;
    mock.completeUpdate();
  });
  await expect.poll(() => page.evaluate(() => (window as any).updateInstalled)).toBe("9.10.0");
  expect(await installCalls()).toBe(2);
});

test("installable release notice opens Updates and a cancelled download never launches setup", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).updateRelease = {version: "9.10.0", notes: "", installable: true};
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Version 9.10.0 available"}).click();
  await expect(page.getByRole("tab", {name: "Updates"})).toHaveAttribute("aria-selected", "true");
  await page.getByRole("button", {name: "Update and restart"}).click();
  await page.getByRole("button", {name: "Cancel download"}).click();
  await expect(page.getByRole("alert")).toContainText("Download cancelled.");
  expect(await page.evaluate(() => (window as any).testCalls.some((call: any) => call.command === "update_install"))).toBe(false);
});

test("leaving Updates during download preserves the verified installer without restarting", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).updateRelease = {version: "9.10.0", notes: "", installable: true};
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Version 9.10.0 available"}).click();
  await page.getByRole("button", {name: "Update and restart"}).click();
  await expect(page.getByRole("progressbar", {name: "Update download progress"})).toHaveAttribute("value", "640");
  await page.getByRole("tab", {name: "Appearance"}).click();
  await page.evaluate(() => (window as any).completeUpdate());
  await page.getByRole("tab", {name: "Updates"}).click();
  await expect(page.getByText("Installer verified", {exact: false})).toBeVisible();
  expect(await page.evaluate(() => (window as any).testCalls.some((call: any) => call.command === "update_install"))).toBe(false);
  await page.getByRole("button", {name: "Install and restart", exact: true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).updateInstalled)).toBe("9.10.0");
});

test("Windows update notifications are opt-in and deduplicated separately from the banner", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).updateRelease = {version: "9.10.0", notes: "", installable: false};
  });
  await page.goto("/");
  const settings = page.getByRole("button", {name: "Settings", exact: true});
  const toastCount = () => page.evaluate(() => Number(localStorage.getItem("test-update-toasts") ?? "0"));
  const notice = page.getByRole("button", {name: "Version 9.10.0 available"});
  await expect(notice).toBeVisible();
  expect(await toastCount()).toBe(0);
  await settings.click();
  const save = page.getByRole("button", {name: "Save changes", exact: true});
  await page.getByRole("tab", {name: "Updates"}).click();
  await page.getByRole("checkbox", {name: "In-app notifications"}).uncheck();
  const desktop = page.getByRole("checkbox", {name: "Windows notifications"});
  await expect(desktop).not.toBeChecked();
  await desktop.check();
  await save.click();
  await expect.poll(toastCount).toBe(1);
  await expect(notice).toBeHidden();
  await page.reload();
  await expect.poll(() => page.evaluate(() => (window as any).updateChecks ?? 0)).toBe(1);
  expect(await toastCount()).toBe(1);
});

test("dropdown pickers use the workspace theme and keep native keyboard selection", async ({page}) => {
  await mockDesktop(page, true);
  for (const scheme of ["dark", "light"] as const) {
    await page.emulateMedia({colorScheme: scheme});
    await page.goto("/");
    await page.getByRole("button", {name: "Settings", exact: true}).click();
    const dialog = page.getByRole("dialog", {name: "Your workspace"});
    await dialog.getByRole("tab", {name: "Files", exact: true}).click();
    const select = dialog.getByRole("combobox", {name: "SFTP layout"});
    await expect(select).toHaveCSS("appearance", "base-select");
    await select.click();
    await expect(dialog.locator("select:open")).toHaveCount(1);
    const picker = await select.evaluate(element => {
      const style = getComputedStyle(element, "::picker(select)");
      return {radius: style.borderRadius, background: style.backgroundColor};
    });
    expect(picker.radius).toBe("12px");
    expect(picker.background).toBe(scheme === "light" ? "rgb(255, 255, 255)" : "rgb(20, 29, 43)");

    const option = select.getByRole("option", {name: "Separate panel"});
    const idle = await option.evaluate(element => getComputedStyle(element).backgroundColor);
    await option.hover();
    await expect.poll(() => option.evaluate(element => getComputedStyle(element).backgroundColor)).not.toBe(idle);
    await option.click();
    await expect(select).toHaveValue("panel");
    await expect(dialog.locator("select:open")).toHaveCount(0);
    await select.focus();
    await page.keyboard.press("Space");
    await expect(dialog.locator("select:open")).toHaveCount(1);
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("Enter");
    await expect(select).toHaveValue("shared");
  }
});

test("settings content scrolls without displaying a scrollbar", async ({page}) => {
  await page.setViewportSize({width: 1000, height: 600});
  await mockDesktop(page, true);
  await page.goto("/");
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  const dialog = page.getByRole("dialog", {name: "Your workspace"});
  await dialog.getByRole("tab", {name: "Files", exact: true}).click();
  const content = dialog.locator(".preferences-content");
  await expect(content).toHaveCSS("scrollbar-width", "none");
  await content.hover();
  await page.mouse.wheel(0, 600);
  await expect.poll(() => content.evaluate(element => element.scrollTop)).toBeGreaterThan(0);
  await expect(dialog.getByRole("button", {name: "Save changes"})).toBeInViewport();
});

test("custom shortcuts reject conflicts, persist and leave input fields alone", async ({page}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  await page.getByRole("tab", {name: "Shortcuts", exact: true}).click();
  const help = page.getByLabel("Help", {exact: true});
  await help.press("Control+Shift+P");
  await page.getByRole("button", {name: "Save changes", exact: true}).click();
  await expect(page.getByRole("alert")).toContainText("only be assigned once");
  await help.press("Control+Shift+Y");
  await page.getByRole("button", {name: "Save changes", exact: true}).click();
  await page.reload();
  const search = page.locator(".sidebar .search input");
  await search.focus();
  await search.press("Control+Shift+Y");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByRole("button", {name: "Settings", exact: true}).focus();
  await page.keyboard.press("Control+Shift+Y");
  const helpDialog = page.getByRole("dialog", {name: "Help and about TermiX"});
  await expect(helpDialog).toBeVisible();
  await expect(helpDialog.getByRole("heading", {name: "Help and about TermiX"})).toHaveCSS("clip-path", "inset(50%)");
});

test("English is default; setup saves language, shell, appearance and editor; relaunch skips it", async ({ page }) => {
  await mockDesktop(page); await page.goto("/");
  await expect(page.getByRole("heading", { name: "Make yourself at home." })).toBeVisible();
  await expect(page.getByRole("button", { name: "English", exact: true })).toHaveAttribute("aria-pressed", "true");
  await preview(page, "TermiX-0.4.0-Language");
  expect(await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(0);
  await page.getByRole("button", { name: "Deutsch", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Richte dich ein." })).toBeVisible();
  await page.getByRole("button", { name: "Weiter", exact: true }).click();
  await page.getByRole("radio", { name: /CMD/ }).check();
  await page.getByRole("button", { name: "Weiter", exact: true }).click();
  await page.getByRole("group", { name: "Design", exact: true }).getByRole("button", { name: "Dunkel", exact: true }).click();
  await page.getByRole("slider", { name: "Schriftgröße", exact: true }).fill("17");
  await page.getByLabel("Eigene Farbe", { exact: true }).fill("#b692f6");
  await page.setViewportSize({ width: 900, height: 600 });
  await expect(page.getByRole("button", { name: "Weiter", exact: true })).toBeInViewport({ ratio: 1 });
  await page.setViewportSize({ width: 1280, height: 800 });
  await preview(page, "TermiX-0.4.0-Design-Dark");
  await page.getByRole("button", { name: "Weiter", exact: true }).click();
  await page.getByLabel("Bevorzugter Editor", { exact: true }).selectOption("notepad++");
  await page.getByRole("button", { name: "Arbeitsbereich öffnen" }).click();
  await expect(page.locator(".terminal-layer")).toHaveCount(0);
  await page.reload();
  await expect(page.locator(".terminal-layer")).toHaveCount(0); await expect(page.getByRole("dialog")).toHaveCount(0);
  const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("test-preferences")!));
  expect(saved).toMatchObject({ language: "de", defaultShell: "cmd", fontSize: 17, editor: "notepad++", accent: "#b692f6", theme: "dark", setupVersion: 2 });
  await expect(page.getByRole("combobox")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Sitzungen", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Hilfe", exact: true }).click();
  const help = page.getByRole("dialog", { name: "Hilfe zu TermiX", exact: true });
  for (const label of ["Projektseite", "Versionshinweise", "Aktualisierungen", "Dokumentation"]) {
    await expect(help.getByRole("button", { name: label, exact: true })).toBeVisible();
  }
  await preview(page, "TermiX-0.11.1-Hilfe");
});

test("appearance and language apply without respawning terminals, cancellation restores preview", async ({ page }) => {
  await mockDesktop(page, true); await page.goto("/"); await page.getByRole("button", { name: "New tab", exact: true }).click(); await expect(page.getByRole("tab", { name: /^Windows PowerShell/ })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(1);
  const count = await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length);
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await page.getByRole("button", { name: "Deutsch", exact: true }).click();
  await page.getByRole("tab", { name: "Standard-Terminal", exact: true }).click(); await page.getByRole("radio", { name: /CMD/ }).check(); await page.getByRole("tab", { name: "Darstellung", exact: true }).click(); await page.getByRole("slider", { name: "Schriftgröße", exact: true }).fill("18");
  await page.getByRole("group", { name: "Design", exact: true }).getByRole("button", { name: "Hell", exact: true }).click();
  await page.setViewportSize({ width: 900, height: 600 });
  await expect(page.getByRole("button", { name: "Änderungen speichern" })).toBeInViewport({ ratio: 1 });
  await page.setViewportSize({ width: 1280, height: 800 });
  await preview(page, "TermiX-0.4.0-Settings-Light");
  await page.getByRole("button", { name: "Änderungen speichern" }).click();
  expect(await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(count);
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect.poll(() => page.evaluate(() => (window as any).testCalls
    .filter((call: any) => call.command === "set_title_bar_appearance").at(-1)?.args)).toEqual({ dark: false, custom: true });
  await page.getByRole("button", { name: "Neuer Tab", exact: true }).click(); await expect(page.getByRole("tab", { name: /^CMD/ })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").at(-1)?.args.profile)).toBe("cmd");
  await page.getByRole("button", { name: "Einstellungen", exact: true }).click(); await page.getByRole("tab", { name: "Darstellung", exact: true }).click(); await page.getByRole("group", { name: "Design", exact: true }).getByRole("button", { name: "Dunkel", exact: true }).click(); await page.getByRole("button", { name: "English", exact: true }).click();
  await page.getByRole("button", { name: "Cancel", exact: true }).click(); await expect(page.locator("html")).toHaveAttribute("data-theme", "light"); await expect(page.getByRole("button", { name: "Einstellungen", exact: true })).toBeVisible();
});

test("automatic theme follows system changes while the shell keeps running", async ({ page }) => {
  await mockDesktop(page, true); await page.emulateMedia({ colorScheme: "light" }); await page.goto("/"); await page.getByRole("button", { name: "New tab", exact: true }).click(); await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect(page.getByRole("tab", { name: /^Windows PowerShell/ })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(1);
  const count = await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length);
  await page.emulateMedia({ colorScheme: "dark" }); await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  expect(await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(count);
});

test("legacy preferences retain shell and font and request the new setup once", async ({ page }) => {
  await mockDesktop(page, false, true); await page.goto("/"); await page.getByRole("button", { name: "Continue", exact: true }).click();
  await expect(page.getByRole("radio", { name: /CMD/ })).toBeChecked(); await page.getByRole("button", { name: "Continue", exact: true }).click(); await expect(page.getByRole("slider", { name: "Font size", exact: true })).toHaveValue("18");
});

test("save failure keeps setup open and supports retry without starting a shell", async ({ page }) => {
  await mockDesktop(page); await page.goto("/"); for (let i = 0; i < 3; i++) await page.getByRole("button", { name: "Continue", exact: true }).click();
  await page.evaluate(() => { (window as any).failSave = true; }); await page.getByRole("button", { name: "Open workspace", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("Preferences could not be saved");
  expect(await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(0);
  await page.evaluate(() => { (window as any).failSave = false; }); await page.getByRole("button", { name: "Open workspace", exact: true }).click(); await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("settings keyboard focus is trapped and returns to its opener", async ({ page }) => {
  await mockDesktop(page, true); await page.goto("/"); const opener = page.getByRole("button", { name: "Settings", exact: true }); await opener.click();
  await expect(page.getByRole("heading", { name: "Your workspace", exact: true })).toBeFocused(); await page.getByRole("tab", {name:"Appearance", exact:true}).focus(); await page.keyboard.press("ArrowRight"); await expect(page.getByRole("tab", {name:"Default terminal", exact:true})).toBeFocused(); await expect(page.getByRole("tab", {name:"Default terminal", exact:true})).toHaveAttribute("aria-selected", "true"); await page.getByRole("heading", {name:"Your workspace", exact:true}).focus(); await page.keyboard.press("Shift+Tab"); await expect(page.getByRole("button", { name: "Save changes", exact: true })).toBeFocused(); await page.keyboard.press("Tab"); await expect(page.getByRole("button", { name: "Close settings", exact: true })).toBeFocused(); await page.keyboard.press("Escape"); await expect(opener).toBeFocused();
});

test("settings changed in another instance require explicit reload before saving", async ({page}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  await page.evaluate(() => { (window as any).preferencesConflict = true; });
  const save = page.getByRole("button", {name: "Save changes", exact: true});
  await save.click();
  await expect(page.getByRole("alert")).toContainText("Another TermiX instance");
  await expect(save).toBeDisabled();
  await page.getByRole("button", {name: "Reload latest settings", exact: true}).click();
  await expect(save).toBeEnabled();
  await save.click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("SSH maintenance preserves referenced entries and confirms unused entry removal", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).maintenanceEntries = [
      {id: "saved", kind: "hostKey", endpoint: "[saved.test]:22", detail: "SHA256:saved", inUse: true},
      {id: "unused", kind: "credential", endpoint: "[unused.test]:22", detail: "fixture-user", inUse: false},
    ];
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  await page.getByRole("tab", {name: "SSH maintenance"}).click();
  await expect(page.getByText("Used by a saved profile")).toBeVisible();
  await expect(page.getByRole("button", {name: "Remove", exact: true})).toHaveCount(1);
  await page.getByRole("button", {name: "Remove", exact: true}).click();
  await expect(page.getByText("Delete this saved password?")).toBeVisible();
  await page.evaluate(() => { (window as any).maintenanceError = "ssh_maintenance_busy"; });
  await page.getByRole("button", {name: "Confirm removal"}).click();
  await expect(page.getByRole("alert")).toContainText("Close active SSH connections");
  await page.evaluate(() => { (window as any).maintenanceError = undefined; });
  await page.getByRole("button", {name: "Confirm removal"}).click();
  await expect(page.getByText("[unused.test]:22", {exact: true})).toBeHidden();
  await expect(page.getByText("[saved.test]:22", {exact: true})).toBeVisible();
});
