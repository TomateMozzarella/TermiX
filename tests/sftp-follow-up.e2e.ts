import { test, expect } from "@playwright/test";
import { mockDesktop, preview } from "./desktop";

test("SFTP retries busy listings, remembers its folder and follows shell reports", async ({page}) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id: "ssh", name: "Example", host: "example.test", port: 22, username: "test", kind: "ssh", group: "", sftpStart: "/srv"}];
    mock.sftpBusyCount = 2;
    mock.sftpListings = {
      "/srv": {path: "/srv", entries: [
        {name: "project", path: "/srv/project", directory: true, link: false},
        {name: ".env", path: "/srv/.env", directory: false, link: false, size: 12},
      ]},
      "/srv/project": {path: "/srv/project", entries: [
        {name: "hello.sh", path: "/srv/project/hello.sh", regular: true, directory: false, link: false, size: 10},
      ]},
    };
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Open session: Example"}).click();
  await page.getByRole("button", {name: "Connect", exact: true}).click();
  const files = page.getByRole("region", {name: "Files", exact: true});
  await expect(files.getByRole("button", {name: "project", exact: true})).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls
    .filter((call: any) => call.command === "sftp_list" || call.command === "ssh_monitor")
    .slice(0, 4).map((call: any) => call.command)))
    .toEqual(["sftp_list", "sftp_list", "sftp_list", "ssh_monitor"]);

  const hidden = files.getByRole("button", {name: "Show hidden files and folders"});
  await hidden.click();
  await expect(files.getByText(".env", {exact: true})).toHaveCount(0);
  await hidden.click();
  await expect(files.getByText(".env", {exact: true})).toBeVisible();
  await files.getByRole("button", {name: "project", exact: true}).dblclick();

  const play = files.getByRole("button", {name: "Run script: hello.sh"});
  await play.click();
  const confirm = page.getByRole("dialog", {name: "Run script", exact: true});
  await expect(confirm).toContainText("/srv/project/hello.sh");
  await expect(confirm).toContainText("test@example.test");
  await preview(page, "TermiX-0.12.7-SFTP-script");
  await confirm.getByRole("button", {name: "Run script", exact: true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls
    .filter((call: any) => call.command === "write_terminal")
    .map((call: any) => new TextDecoder().decode(Uint8Array.from(call.args.data))))).toContain("sh '/srv/project/hello.sh'\r");

  await page.getByRole("button", {name: "Commands", exact: true}).click();
  await page.getByRole("button", {name: "SFTP", exact: true}).click();
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/srv/project");
  await expect(play).toBeVisible();
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  const settings = page.getByRole("dialog", {name: "Your workspace"});
  await settings.getByRole("tab", {name: "Files", exact: true}).click();
  await expect(settings.getByText("Session start path", {exact: false})).toContainText("/srv");
  await expect(settings.getByText("Open SFTP folder", {exact: false})).toContainText("/srv/project");
  await settings.getByLabel("Show Run script buttons in SFTP file rows").uncheck();
  await settings.getByLabel("Follow the terminal folder by default").check();
  await settings.getByRole("button", {name: "Save changes", exact: true}).click();
  await expect(play).toHaveCount(0);
  await files.getByText("hello.sh", {exact: true}).click({button: "right"});
  await expect(page.getByRole("menuitem", {name: "Run script", exact: true})).toBeVisible();
  await page.keyboard.press("Escape");

  const follow = files.getByRole("button", {name: "Follow terminal folder", exact: true});
  await expect(follow).toHaveAttribute("aria-pressed", "true");
  await page.evaluate(() => { (window as any).terminalOutput = "\x1b]7;file://example.test/srv\x07"; });
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/srv");
  await follow.click();
  await expect(follow).toHaveAttribute("aria-pressed", "false");
  await page.evaluate(() => { (window as any).terminalOutput = "\x1b]7;file://example.test/srv/project\x07"; });
  await page.getByRole("button", {name: "Commands", exact: true}).click();
  await page.getByRole("button", {name: "SFTP", exact: true}).click();
  await expect(follow).toHaveAttribute("aria-pressed", "false");
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/srv");
  await follow.click();
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/srv/project");

  await page.evaluate(() => {
    (window as any).sftpFailure = "sftp_failed";
    (window as any).terminalOutput = "\x1b]7;file://example.test/srv\x07";
  });
  await expect(files.getByRole("alert")).toBeVisible();
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/srv/project");
  await page.evaluate(() => { (window as any).sftpFailure = undefined; });
  await files.getByRole("button", {name: "Open / refresh directory"}).click();
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/srv");
  await expect(files.getByRole("alert")).toHaveCount(0);

  await page.evaluate(() => {
    (window as any).sftpFailure = "sftp_failed";
    (window as any).terminalOutput = "\x1b]7;file://example.test/srv/project\x07";
  });
  await expect(files.getByRole("alert")).toBeVisible();
  await page.evaluate(() => {
    (window as any).sftpFailure = undefined;
    (window as any).terminalOutput = "\x1b]7;file://example.test/srv/project\x07";
  });
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/srv/project");
  await expect(files.getByRole("alert")).toHaveCount(0);
});

test("saved SSH profiles follow the login shell without sending terminal input", async ({page}) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id: "ssh", name: "Observer", host: "example.test", port: 22, username: "test", kind: "ssh", group: "", sftpFollow: true}];
    mock.sshTerminalOutput = "\x1b]777;termix-cwd-pid=4242\x07";
    mock.processDirectory = "/home/test";
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Edit session: Observer"}).click();
  await expect(page.getByLabel("Follow terminal folder")).toHaveValue("on");
  await page.getByRole("button", {name: "Save session", exact: true}).click();
  await page.getByRole("button", {name: "Open session: Observer"}).click();
  await page.getByRole("button", {name: "Connect", exact: true}).click();
  const files = page.getByRole("region", {name: "Files", exact: true});
  const path = files.getByRole("textbox", {name: "Remote directory"});
  const follow = files.getByRole("button", {name: "Follow terminal folder", exact: true});
  await expect(follow).toHaveAttribute("aria-pressed", "true");
  await expect(path).toHaveValue("/home/test");
  await page.evaluate(() => { (window as any).processDirectory = "/home/test/project"; });
  await expect(path).toHaveValue("/home/test/project");
  await follow.click();
  await page.evaluate(() => { (window as any).processDirectory = "/home/test/other"; });
  await expect(follow).toHaveAttribute("aria-pressed", "false");
  await expect(path).toHaveValue("/home/test/project");
  await follow.click();
  await expect(path).toHaveValue("/home/test/other");
  expect(await page.evaluate(() => (window as any).testCalls.some((call: any) => call.command === "write_terminal"))).toBe(false);
});

test("terminal selection copies via Ctrl+C and the context menu", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => { (window as any).terminalOutput = "selected text\r\n"; });
  await page.goto("/");
  await page.getByRole("button", {name: "New tab", exact: true}).click();
  const terminal = page.locator(".terminal-host:visible");
  async function selectAll() {
    await terminal.click({button: "right"});
    await page.getByRole("menuitem", {name: "Select all", exact: true}).click();
    await terminal.locator("textarea").focus();
  }
  await selectAll();
  await page.keyboard.press("Control+c");
  const copies = () => page.evaluate(() => (window as any).testCalls
    .filter((call: any) => call.command === "write_terminal_clipboard")
    .map((call: any) => call.args.text));
  await expect.poll(copies).toEqual([expect.stringContaining("selected text")]);
  await selectAll();
  await terminal.click({button: "right"});
  await page.getByRole("menuitem", {name: "Copy", exact: true}).click();
  await expect.poll(copies).toEqual([expect.stringContaining("selected text"), expect.stringContaining("selected text")]);
});
