import { test, expect, type Page } from "@playwright/test";
import { mockDesktop, preview } from "./desktop";
async function start(page: Page) { await mockDesktop(page, true); await page.goto("/"); await page.getByRole("button", { name: "New tab", exact: true }).click(); await expect(page.getByRole("tab", { name: "Windows PowerShell" })).toBeVisible(); }
async function createLocal(page: Page, name: string) {
  await page.getByRole("button", { name: "Add session", exact: true }).click();
  await page.getByLabel("Connection type", { exact: true }).selectOption("local");
  await page.getByLabel("Display name", { exact: true }).fill(name);
  await page.getByRole("button", { name: "Save session", exact: true }).click();
}

test("incomplete host and port input keeps the connection dialog stable", async ({page}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.getByRole("button", {name: "New connection", exact: true}).click();
  const dialog = page.getByRole("dialog", {name: "New connection"});
  const address = dialog.getByLabel("Hostname / IP", {exact: true});
  const feedback = dialog.locator(".address-preview");
  await expect(feedback).toContainText("You can paste");
  const layout = () => dialog.evaluate(element => ({
    dialogHeight: element.offsetHeight,
    feedbackHeight: element.querySelector<HTMLElement>(".address-preview")!.offsetHeight,
    formHeight: element.querySelector<HTMLElement>(".manager-content")!.scrollHeight,
  }));
  const originalLayout = await layout();
  await address.fill("server.example:");
  await expect(feedback).toContainText("Enter a valid");
  expect(await layout()).toEqual(originalLayout);
  await address.fill("[2001:db8::1]:2200");
  await expect(feedback).toContainText("[2001:db8::1]:2200");
  expect(await layout()).toEqual(originalLayout);
});

test("desktop shortcut uses a saved ID and startup opens SSH verification", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    const session = {id: "desktop-host", name: "Desktop host", kind: "ssh", host: "example.test", port: 22, username: "ops", group: ""};
    (window as any).savedSessions = [session];
    if (sessionStorage.getItem("simulate-shortcut")) (window as any).launchSession = session;
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Open session: Desktop host", exact: true}).click({button: "right"});
  await page.getByRole("menuitem", {name: "Create desktop shortcut", exact: true}).click();
  await expect(page.getByText("Desktop shortcut created.", {exact: true})).toBeVisible();
  expect(await page.evaluate(() => (window as any).testCalls.find((call: any) => call.command === "create_session_shortcut").args)).toEqual({id: "desktop-host"});
  await page.evaluate(() => sessionStorage.setItem("simulate-shortcut", "yes"));
  await page.reload();
  await expect(page.getByRole("dialog")).toContainText("example.test");
  expect(await page.evaluate(() => (window as any).testCalls.some((call: any) => call.command === "ssh_open"))).toBe(false);
});

test("pings only the selected saved host and displays the reply", async ({ page }) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).pingRoundTrip = 0;
    (window as any).savedSessions = [{id: "ping-host", name: "Ping host", kind: "ssh", host: "example.test", port: 22, username: "ops", group: ""}];
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Open session: Ping host", exact: true}).click({button: "right"});
  await page.getByRole("menuitem", {name: "Ping host", exact: true}).click();
  const dialog = page.getByRole("dialog", {name: "Ping"});
  await expect(dialog).toContainText("example.test");
  await expect(dialog).toContainText("2001:db8::42");
  await expect(dialog).toContainText("Echo reply in 0 ms.");
  expect(await page.evaluate(() => (window as any).testCalls.find((call: any) => call.command === "ping_session").args)).toEqual({id: "ping-host"});
});

test("shows every compatible connection in a large import preview", async ({page}) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.locator(".side-heading").click({button: "right", position: {x: 8, y: 8}});
  await page.getByRole("menuitem", {name: "Import MobaXterm sessions…"}).click();
  const entries = Array.from({length: 120}, (_, i) => `Host ${i + 1}=#109#0%host-${i + 1}.example%22%ops`);
  await page.getByLabel("Import file").setInputFiles({name: "sessions.mxtsessions", mimeType: "text/plain", buffer: Buffer.from(["[Bookmarks]", ...entries].join("\n"))});
  const review = page.getByRole("dialog");
  await expect(review.getByRole("listitem")).toHaveCount(120);
  await expect(review.getByText("ops@host-120.example:22")).toBeAttached();
});

test("reviews SSH metadata from MobaXterm bookmarks before import", async ({ page }) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.locator(".side-heading").click({button: "right", position: {x: 8, y: 8}});
  await page.getByRole("menuitem", {name: "Import MobaXterm sessions…"}).click();
  const contents = "[Misc]\nOutside=#109#0%outside.example%22%ops\n[Bookmarks_1]\nDev box= #109#0%dev.example%2200%ops%startup-command\nOther=#98#1%other.example%23%ops\nMissing=#109#0%missing.example%22%<default>";
  await page.getByLabel("Import file").setInputFiles({name: "sessions.mxtsessions", mimeType: "text/plain", buffer: Buffer.from(contents)});
  const review = page.getByRole("dialog");
  await expect(review).toContainText("ops@dev.example:2200");
  await expect(review).not.toContainText(/outside.example|other.example|startup-command|missing.example/);
  await expect(page.getByRole("button", {name: "Open session: Dev box"})).toHaveCount(0);
  await review.getByRole("button", {name: "Import (1)", exact: true}).click();
  await expect(page.getByRole("button", {name: "Open session: Dev box"})).toBeVisible();
});

test("reviews a UTF-16 PuTTY export and ignores proxy sessions and commands", async ({ page }) => {
  await mockDesktop(page, true);
  await page.goto("/");
  await page.locator(".side-heading").click({button: "right", position: {x: 8, y: 8}});
  await page.getByRole("menuitem", {name: "Import PuTTY sessions…"}).click();
  const root = "HKEY_CURRENT_USER\\Software\\SimonTatham\\PuTTY\\Sessions";
  const contents = [
    "\ufeffWindows Registry Editor Version 5.00", "",
    `[${root}\\Dev%20box]`, '"Protocol"="ssh"', '"HostName"="dev.example"', '"PortNumber"=dword:00000898',
    '"UserName"="ops"', '"RemoteCommand"="ignored"', "",
    `[${root}\\Proxied]`, '"Protocol"="ssh"', '"HostName"="proxy.example"', '"ProxyMethod"=dword:00000001', "",
    `[${root}\\NoUser]`, '"Protocol"="ssh"', '"HostName"="nouser.example"',
  ].join("\r\n");
  await page.getByLabel("Import file").setInputFiles({name: "putty.reg", mimeType: "application/octet-stream", buffer: Buffer.from(contents, "utf16le")});
  const review = page.getByRole("dialog");
  await expect(review).toContainText("Dev box");
  await expect(review).toContainText("ops@dev.example:2200");
  await expect(review).not.toContainText("Proxied");
  await expect(review).not.toContainText("nouser.example");
  await expect(review).not.toContainText("ignored");
  await review.getByRole("button", {name: "Import (1)", exact: true}).click();
  await expect(page.getByRole("button", {name: "Open session: Dev box"})).toBeVisible();
});

test("opens selected SSH sessions in order and stops at cancellation", async ({ page }) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).hostStatus = "known";
    (window as any).savedSessions = ["Alpha", "Beta", "Gamma"].map(name => ({
      id: name, name, host: `${name.toLowerCase()}.example.test`, port: 22,
      username: "operator", kind: "ssh", group: "",
    }));
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Open multiple SSH sessions"}).click();
  const picker = page.getByRole("dialog", {name: "Open multiple SSH sessions"});
  for (const name of ["Beta", "Alpha", "Gamma"]) {
    await picker.getByLabel("Filter sessions").fill(name);
    await picker.getByRole("checkbox", {name: new RegExp(name)}).check();
  }
  await picker.getByRole("button", {name: "Open selected (3)"}).click();
  const ssh = page.getByRole("dialog");
  await expect(ssh).toContainText("beta.example.test");
  await ssh.getByRole("button", {name: "Connect", exact: true}).click();
  await expect(ssh).toContainText("alpha.example.test");
  await ssh.getByRole("button", {name: "Cancel", exact: true}).click();
  await expect(ssh).toHaveCount(0);
  await expect(page.getByRole("tab", {name: "Beta"})).toBeVisible();
  await expect(page.getByRole("tab", {name: "Gamma"})).toHaveCount(0);
});

test("SSH defaults persist port and font without copying the connection identity", async ({ page }) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    (window as any).savedSessions = [{id: "preset", name: "Preset source", host: "example.test", port: 2200, username: "operator", kind: "ssh", group: "", fontSize: 18}];
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Open session: Preset source", exact: true}).click({button: "right"});
  await page.getByRole("menuitem", {name: "Use port and font size as defaults"}).click();
  await page.reload();
  await page.getByRole("button", {name: "Add session", exact: true}).click();
  await expect(page.getByLabel("Port", {exact: true})).toHaveValue("2200");
  await expect(page.getByLabel("Hostname / IP", {exact: true})).toHaveValue("");
  await expect(page.getByRole("combobox").filter({has: page.getByRole("option", {name: "18 px", exact: true})})).toHaveValue("18");
});

test("save and launch an RDP session without creating a terminal tab", async ({ page }) => {
  await start(page);
  await page.getByRole("button", {name: "Add session", exact: true}).click();
  await page.getByLabel("Connection type", {exact: true}).selectOption("rdp");
  await expect(page.getByLabel("Port", {exact: true})).toHaveValue("3389");
  await page.getByLabel("Display name", {exact: true}).fill("Office");
  await page.getByLabel("Hostname / IP", {exact: true}).fill("desktop.example:3390");
  await expect(page.getByLabel("Authentication", {exact: true})).toHaveCount(0);
  await page.getByRole("button", {name: "Save session", exact: true}).click();
  await page.getByRole("button", {name: "Open session: Office", exact: true}).click();
  await expect.poll(() => page.evaluate(() => {
    const mock = window as any;
    const saved = mock.catalog.sessions.find((session: any) => session.name === "Office");
    const launch = mock.testCalls.find((call: any) => call.command === "open_rdp_session");
    return launch?.args.id === saved?.id ? saved : null;
  })).toMatchObject({kind: "rdp", host: "desktop.example", port: 3390, username: ""});
  await expect(page.getByRole("tab")).toHaveCount(1);
});

test("edit a session, preserve its ID and running terminal, duplicate and delete metadata", async ({ page }) => {
  await start(page); await createLocal(page, "Maintenance");
  const id = await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions[0].id);
  await page.getByRole("button", { name: "Open session: Maintenance", exact: true }).click();
  await expect(page.getByRole("tab", { name: "Maintenance", exact: true })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(2);
  await page.getByRole("button", { name: "Edit session: Maintenance", exact: true }).click();
  await page.getByLabel("Display name", { exact: true }).fill("Operations");
  await page.getByLabel("Default terminal", { exact: true }).selectOption("cmd");
  await page.getByRole("button", { name: "Save session", exact: true }).click();
  await expect(page.getByRole("button", { name: "Open session: Operations", exact: true })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Maintenance", exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(2);
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions[0].id)).toBe(id);
  await page.getByRole("button", { name: "Open session: Operations", exact: true }).click();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").at(-1)?.args.profile)).toBe("cmd");
  await page.getByRole("button", { name: "More session actions: Operations", exact: true }).click(); await page.getByRole("menuitem", { name: "Duplicate session", exact: true }).click();
  await expect(page.getByLabel("Display name", { exact: true })).toHaveValue("Operations (copy)"); await page.getByRole("button", { name: "Save session", exact: true }).click();
  const ids = await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions.map((s: any) => s.id)); expect(new Set(ids).size).toBe(2);
  await page.getByRole("button", { name: "More session actions: Operations", exact: true }).click(); await page.getByRole("menuitem", { name: "Delete session", exact: true }).click();
  await page.getByRole("button", { name: "Delete", exact: true }).click(); await expect(page.getByRole("button", { name: "Open session: Operations", exact: true })).toHaveCount(0);
  await expect(page.getByRole("tab", { name: "Maintenance", exact: true })).toBeVisible();
});

test("folders survive relaunch, favorites and recent work, deleting a folder preserves sessions", async ({ page }) => {
  await start(page); await page.getByRole("button", { name: "New folder", exact: true }).click(); await page.getByLabel("Folder name", { exact: true }).fill("Homelab"); await page.getByRole("button", { name: "Save folder", exact: true }).click();
  await page.getByRole("button", { name: "Homelab", exact: true }).click(); await createLocal(page, "Console");
  await page.getByRole("button", { name: "Add to favorites: Console", exact: true }).click();
  await page.getByRole("button", { name: "CONNECTIONS", exact: true }).click();
  await page.getByRole("button", { name: "Favorites", exact: true }).click(); await expect(page.getByRole("button", { name: "Open session: Console", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Open session: Console", exact: true }).click(); await page.getByRole("button", { name: "Recently used", exact: true }).click(); await expect(page.getByRole("button", { name: "Open session: Console", exact: true })).toBeVisible();
  await page.reload(); await expect(page.getByRole("button", { name: "Homelab", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Rename folder: Homelab", exact: true }).click(); await page.getByLabel("Folder name", { exact: true }).fill("Servers"); await page.getByRole("button", { name: "Save folder", exact: true }).click();
  await page.getByRole("button", { name: "Servers", exact: true }).click(); await preview(page, "TermiX-0.4.0-Library-Light");
  await page.getByRole("button", { name: "Delete folder: Servers", exact: true }).click(); await expect(page.getByRole("dialog")).toContainText("They will not be deleted"); await page.getByRole("button", { name: "Delete", exact: true }).click();
  await expect(page.getByRole("button", { name: "Open session: Console", exact: true })).toBeVisible(); expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions[0].group)).toBe("");
});

test("pasted HTTPS address becomes an SSH host, explicit ports are retained and paths are rejected", async ({ page }) => {
  await start(page); await page.getByRole("button", { name: "Add session", exact: true }).click();
  await page.getByLabel("Hostname / IP", { exact: true }).fill("https://SERVER.example/"); await expect(page.locator(".address-preview")).toContainText("server.example:22");
  await page.getByLabel("Username", { exact: true }).fill("user"); await page.getByRole("button", { name: "Save session", exact: true }).click();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions[0])).toMatchObject({ host: "server.example", port: 22 });
  await page.getByRole("button", { name: "Edit session: server.example", exact: true }).click(); await page.getByLabel("Hostname / IP", { exact: true }).fill("ssh://server.example:2222"); await page.getByRole("button", { name: "Save session", exact: true }).click();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions[0].port)).toBe(2222);
  await page.getByRole("button", { name: "Edit session: server.example", exact: true }).click(); await page.getByLabel("Hostname / IP", { exact: true }).fill("https://server.example/admin"); await page.getByRole("button", { name: "Save session", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("Remove paths");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions[0].host)).toBe("server.example");
});

test("save failure keeps edits visible and preserves saved sessions", async ({ page }) => {
  await start(page); await createLocal(page, "Keep me"); await page.getByRole("button", { name: "Edit session: Keep me", exact: true }).click(); await page.getByLabel("Display name", { exact: true }).fill("Unsaved");
  await page.evaluate(() => { (window as any).failLibrary = true; }); await page.getByRole("button", { name: "Save session", exact: true }).click(); await expect(page.getByRole("alert")).toContainText("could not be saved");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions[0].name)).toBe("Keep me");
  await page.evaluate(() => { (window as any).failLibrary = false; }); await page.getByRole("button", { name: "Save session", exact: true }).click(); await expect(page.getByRole("button", { name: "Open session: Unsaved", exact: true })).toBeVisible();
});

test("import requires preview confirmation, export uses metadata and invalid files leave the library intact", async ({ page }) => {
  await start(page); await createLocal(page, "Existing");
  await page.evaluate(() => { (window as any).importCatalog = { schemaVersion: 2, revision: 0, folders: [], sessions: [{ id: "imported", name: "Imported", kind: "ssh", host: "example.test", port: 22, username: "user", group: "" }] }; });
  await page.getByRole("button", { name: "Import", exact: true }).click(); await expect(page.getByRole("heading", { name: "Review import" })).toBeVisible(); expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions.length)).toBe(1);
  await page.getByRole("button", { name: "Import (1)", exact: true }).click(); await expect(page.getByRole("button", { name: "Open session: Imported", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Export", exact: true }).click();
  expect(await page.evaluate(() => (window as any).exportedCatalog.sessions.map((s: any) => s.name))).toEqual(["Existing", "Imported"]);
  await page.evaluate(() => { (window as any).failImport = true; }); await page.getByRole("button", { name: "Import", exact: true }).click(); await expect(page.getByRole("alert")).toContainText("unsupported or credential fields");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-catalog")!).sessions.length)).toBe(2);
});

test("UI scaling and editor discovery/manual override preserve terminal font and processes", async ({ page }) => {
  await start(page); await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(1);
  await page.getByRole("button", { name: "CONNECTIONS", exact: true }).click();
  const initialSize = await page.getByRole("button", { name: "All sessions", exact: true }).evaluate(e => parseFloat(getComputedStyle(e).fontSize));
  await page.evaluate(() => { (window as any).detectedEditorPath = "C:\\Tools\\Notepad++\\notepad++.exe"; (window as any).editorPickedPath = "C:\\Other\\Editor.exe"; });
  await page.getByRole("button", { name: "Settings", exact: true }).click(); await page.getByRole("tab", {name: "Appearance", exact: true}).click(); await page.getByRole("slider", { name: "Interface size", exact: true }).fill("150");
  await page.getByRole("tab", {name: "Preferred editor", exact: true}).click(); await page.getByLabel("Preferred editor", { exact: true }).selectOption("notepad++"); await expect(page.getByLabel("Full path to the editor executable", { exact: true })).toHaveValue("C:\\Tools\\Notepad++\\notepad++.exe");
  await page.getByRole("button", { name: "Browse…", exact: true }).click(); await expect(page.getByLabel("Full path to the editor executable", { exact: true })).toHaveValue("C:\\Other\\Editor.exe");
  await page.setViewportSize({ width: 900, height: 600 }); await expect(page.getByRole("button", { name: "Save changes", exact: true })).toBeInViewport({ ratio: 1 }); await preview(page, "TermiX-0.4.0-Settings-150pct");
  await page.getByRole("button", { name: "Save changes", exact: true }).click();
  expect(await page.getByRole("button", { name: "All sessions", exact: true }).evaluate(e => parseFloat(getComputedStyle(e).fontSize))).toBe(initialSize * 1.5);
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("test-preferences")!))).toMatchObject({ uiScale: 150, fontSize: 15, editorPath: "C:\\Other\\Editor.exe" });
  expect(await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "open_terminal").length)).toBe(1);
  await page.reload(); await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("external library changes require an explicit reload instead of overwriting the newer state", async ({ page }) => {
  await start(page); await createLocal(page, "Original"); await page.getByRole("button", { name: "Edit session: Original", exact: true }).click(); await page.getByLabel("Display name", { exact: true }).fill("My draft");
  await page.evaluate(() => { const w = window as any; w.failLibrary = true; w.libraryFailure = "session_changed"; w.externalCatalog = structuredClone(w.catalog); w.externalCatalog.revision += 10; w.externalCatalog.sessions[0].name = "Other window"; });
  await page.getByRole("button", { name: "Save session", exact: true }).click(); await expect(page.getByRole("alert")).toContainText("Another window");
  await page.getByRole("button", { name: "Cancel", exact: true }).click(); await page.getByRole("button", { name: "Reload library", exact: true }).click(); await expect(page.getByRole("button", { name: "Open session: Other window", exact: true })).toBeVisible();
});

test("session menus stay in the viewport and tab keyboard navigation retains focus", async ({ page }) => {
  await start(page); await createLocal(page, "Keyboard"); await page.setViewportSize({ width: 900, height: 600 });
  await page.getByRole("button", { name: "More session actions: Keyboard", exact: true }).click(); await expect(page.getByRole("menu")).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("menuitem", { name: "Open session", exact: true })).toBeFocused(); await page.keyboard.press("ArrowDown"); await expect(page.getByRole("menuitem", { name: "Edit session", exact: true })).toBeFocused(); await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "New tab", exact: true }).click(); const tabs = page.getByRole("tab"); await tabs.last().focus(); await page.keyboard.press("ArrowLeft"); await expect(tabs.first()).toBeFocused(); await expect(tabs.first()).toHaveAttribute("aria-selected", "true");
});
