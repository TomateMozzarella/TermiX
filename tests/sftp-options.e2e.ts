import { test, expect } from "@playwright/test";
import { mockDesktop, preview } from "./desktop";

test("SFTP context deletion confirms the clicked file or folder before refreshing", async ({page}) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id: "ssh", name: "Example", host: "example.test", port: 22, username: "test", kind: "ssh", group: ""}];
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Open session: Example"}).click();
  await page.getByRole("button", {name: "Connect", exact: true}).click();
  const files = page.getByRole("region", {name: "Files", exact: true});
  const dialog = page.getByRole("dialog", {name: "Confirm changes"});
  const actions = () => page.evaluate(() => (window as any).testCalls
    .filter((call: {command: string}) => ["sftp_file_action", "sftp_start_delete"].includes(call.command))
    .map((call: {command: string; args: {path: string; action?: string}}) => [call.args.path, call.args.action ?? call.command]));
  const file = files.getByRole("button", {name: "hello.txt 15 B", exact: true});
  await file.click({button: "right"});
  await page.getByRole("menuitem", {name: "Delete file"}).click();
  await expect(dialog).toContainText("/home/test/hello.txt");
  await dialog.getByRole("button", {name: "Cancel", exact: true}).last().click();
  expect(await actions()).toEqual([]);
  await file.click({button: "right"});
  await page.getByRole("menuitem", {name: "Delete file"}).click();
  await dialog.getByRole("button", {name: "Confirm", exact: true}).click();
  await expect.poll(actions).toEqual([["/home/test/hello.txt", "delete"]]);

  await files.getByRole("button", {name: "docs", exact: true}).click({button: "right"});
  await page.getByRole("menuitem", {name: "Delete folder"}).click();
  await expect(dialog).toContainText("/home/test/docs");
  await expect(dialog).toContainText("all of its contents");
  await dialog.getByRole("button", {name: "Confirm", exact: true}).click();
  await expect.poll(actions).toEqual([["/home/test/hello.txt", "delete"], ["/home/test/docs", "sftp_start_delete"]]);
  await expect(files.getByText("Folder deleted", {exact: true})).toBeVisible();
  await expect.poll(() => page.evaluate(() => {
    const calls: {command: string; args: {path?: string}}[] = (window as any).testCalls;
    const deleted = calls.findLastIndex(call => call.command === "sftp_start_delete");
    return calls.slice(deleted + 1).some(call => call.command === "sftp_list" && call.args.path === "/home/test");
  })).toBe(true);

  const folder = files.getByRole("button", {name: "docs", exact: true});
  await folder.click();
  await expect(folder).toHaveAttribute("aria-pressed", "true");
  await expect(files.getByRole("textbox", {name: "Remote directory"})).toHaveValue("/home/test");
  await files.getByRole("button", {name: "Delete selected"}).click();
  await expect(dialog).toContainText("/home/test/docs");
  await expect(dialog).toContainText("all of its contents");
  await dialog.getByRole("button", {name: "Cancel", exact: true}).last().click();

  await folder.click({button: "right"});
  await page.getByRole("menuitem", {name: "Rename folder"}).click();
  const rename = page.getByRole("dialog", {name: "Rename folder"});
  const name = rename.getByLabel("New name");
  const submit = rename.getByRole("button", {name: "Rename", exact: true});
  await expect(submit).toBeDisabled();
  await name.fill("../outside");
  await expect(submit).toBeDisabled();
  await page.evaluate(() => { (window as any).sftpRenameError = "sftp_rename_exists"; });
  await name.fill("existing");
  await submit.click();
  await expect(rename.getByRole("alert")).toContainText("already has that name");
  await page.evaluate(() => { (window as any).sftpRenameError = undefined; });
  await name.fill("docs-archive");
  await name.press("Enter");
  await expect(rename).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).lastFileAction)).toMatchObject({
    path: "/home/test/docs", action: "rename", name: "docs-archive",
  });
});

test("SFTP can navigate away and stop a confirmed folder deletion", async ({page}) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.holdDeletion = true;
    mock.savedSessions = [{id:"delete-browse", name:"Delete host", host:"example.test", port:22, username:"test", kind:"ssh", group:""}];
  });
  await page.goto("/");
  await page.getByRole("button", {name:"Open session: Delete host", exact:true}).click();
  await page.getByRole("button", {name:"Connect", exact:true}).click();
  const files = page.getByRole("region", {name:"Files", exact:true});
  const path = files.getByLabel("Remote directory");
  await expect(path).toHaveValue("/home/test");
  await files.getByRole("button", {name:"docs", exact:true}).click({button:"right"});
  await page.getByRole("menuitem", {name:"Delete folder"}).click();
  await page.getByRole("dialog", {name:"Confirm changes"}).getByRole("button", {name:"Confirm", exact:true}).click();
  await expect(files.getByText("Deleting on server…")).toBeVisible();
  await expect(files.getByRole("button", {name:"New folder", exact:true})).toBeDisabled();
  await path.fill("/home/other");
  await path.press("Enter");
  await expect(path).toHaveValue("/home/other");
  await expect(files.getByText("Deleting on server…")).toBeVisible();
  await page.getByRole("button", {name:"Sessions", exact:true}).click();
  await page.getByRole("button", {name:"SFTP", exact:true}).click();
  const stop = files.getByRole("button", {name:"Stop deletion"});
  await expect(stop).toBeVisible();
  await expect(files.getByRole("button", {name:"Pause", exact:true})).toHaveCount(0);
  await stop.click();
  await expect(stop).toBeDisabled();
  await expect(files.getByText("Stopping deletion…")).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.findLast((call: {command: string}) =>
    call.command === "sftp_cancel")?.args.transfer)).toBe("delete-operation");
  await page.evaluate(() => (window as any).completeDeletion());
  await expect(files.getByText(/Items already deleted remain deleted/)).toBeVisible();
  await expect(files.getByRole("button", {name:"New folder", exact:true})).toBeEnabled();
  await expect(path).toHaveValue("/home/other");
  const target = await page.evaluate(() => (window as any).testCalls.find((call: {command: string}) =>
    call.command === "sftp_start_delete").args.path);
  expect(target).toBe("/home/test/docs");
});

test("long SFTP lists scroll without a visible scrollbar in both views", async ({page}) => {
  await page.setViewportSize({width: 1000, height: 600});
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id: "ssh", name: "Example", host: "example.test", port: 22, username: "test", kind: "ssh", group: ""}];
    mock.sftpListings = {".": {path: "/home/test", entries: Array.from({length: 40}, (_, index) => {
      const name = `folder-${index}`;
      return {name, path: `/home/test/${name}`, directory: true, link: false};
    })}};
    mock.sftpListings["/home/test"] = mock.sftpListings["."];
  });
  await page.goto("/");
  await page.getByRole("button", {name: "Open session: Example"}).click();
  await page.getByRole("button", {name: "Connect", exact: true}).click();
  const files = page.getByRole("region", {name: "Files", exact: true});
  const list = files.locator(".sftp-list");
  await expect(files.getByRole("button", {name: "folder-0", exact: true})).toBeVisible();
  for (const details of [false, true]) {
    if (details) await files.getByRole("button", {name: "File details"}).click();
    await expect(list).toHaveAttribute("aria-busy", "false");
    await expect(list).toHaveCSS("scrollbar-width", "none");
    await list.evaluate(element => { element.scrollTop = 0; });
    await list.hover();
    await page.mouse.wheel(0, 600);
    await expect.poll(() => list.evaluate(element => element.scrollTop)).toBeGreaterThan(0);
  }
});

test("SFTP remembers visibility, returns to its configured start folder and confirms upload conflicts", async ({ page }) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id: "ssh", name: "Example", host: "example.test", port: 22, username: "test", kind: "ssh", group: ""}];
    mock.sftpListings = {
      ".": {path: "/home/test", entries: [
        {name: ".env", path: "/home/test/.env", directory: false, link: false, size: 12},
        {name: "project", path: "/home/test/project", directory: true, link: false, ownerId: 0, groupId: 1001, ownerName: "root", groupName: "ops", mode: 0o40750, modified: 0},
        {name: "config.yaml", path: "/home/test/config.yaml", directory: false, link: false, size: 31285, ownerId: 1000, groupId: 1001, ownerName: "deploy", groupName: "ops", mode: 0o100644, modified: 1766000000},
        {name: "docker-compose.yaml", path: "/home/test/docker-compose.yaml", directory: false, link: false, size: 1298, ownerId: 1000, groupId: 1001, ownerName: "deploy", groupName: "ops", mode: 0o100640, modified: 1766040000},
      ]},
      "/home/test/project": {path: "/home/test/project", entries: []},
    };
    mock.sftpListings["/home/test"] = mock.sftpListings["."];
  });
  const files = page.getByRole("region", {name: "Files", exact: true});
  const hidden = files.getByRole("button", {name: "Show hidden files and folders"});
  const path = files.getByRole("textbox", {name: "Remote directory"});
  const connect = async () => {
    await page.getByRole("button", {name: "Open session: Example"}).click();
    await page.getByRole("button", {name: "Connect", exact: true}).click();
    await expect(files.getByRole("button", {name: "project", exact: true})).toBeEnabled();
  };
  await page.goto("/");
  await connect();
  await expect(path).toHaveValue("/home/test");
  const details = files.getByRole("button", {name: "File details"});
  await expect(details).toHaveAttribute("aria-pressed", "false");
  await details.click();
  const projectDetails = files.getByRole("button", {name: "project", exact: true}).locator("../..").locator("dl");
  await expect(projectDetails.locator("dd")).toHaveText([
    "root", "ops", "rwxr-x---",
    await page.evaluate(() => new Intl.DateTimeFormat("en", {dateStyle: "short", timeStyle: "short"}).format(0)),
  ]);
  await expect(files.getByRole("button", {name: /^\.env\b/}).locator("../..").locator("dl dd")).toHaveText(["", "", "", ""]);
  await hidden.click();
  await page.reload();
  await connect();
  await expect(hidden).toHaveAttribute("aria-pressed", "false");
  await expect(details).toHaveAttribute("aria-pressed", "true");
  await expect(files.getByText(".env", {exact: true})).toHaveCount(0);

  await files.getByRole("button", {name: "project", exact: true}).dblclick();
  await expect(path).toHaveValue("/home/test/project");
  await expect(files.getByText("Options", {exact: true})).toHaveCount(0);
  await files.locator(".sftp-list").click({button: "right"});
  await page.getByRole("menuitem", {name: "Open SFTP start folder"}).click();
  await expect(path).toHaveValue("/home/test");
  await preview(page, "TermiX-SFTP-sidebar");
  await page.emulateMedia({colorScheme:"dark"});
  await expect(page.locator("html")).toHaveAttribute("data-theme","dark");
  await expect(files.getByText("rwxr-x---", {exact:true})).toBeVisible();
  await page.setViewportSize({width: 1600, height: 900});
  const sidebar = page.getByRole("separator", {name: "Resize sidebar"});
  const bounds = await sidebar.boundingBox();
  if (bounds) {
    await page.mouse.move(bounds.x + bounds.width / 2, bounds.y + 100);
    await page.mouse.down();
    await page.mouse.move(bounds.x + 480, bounds.y + 100);
    await page.mouse.up();
  }
  await page.mouse.move(900, 200);
  await preview(page, "TermiX-SFTP-details");

  await files.getByRole("button", {name: "Upload file…", exact: true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls
    .find((call: any) => call.command === "sftp_upload")?.args.conflictPolicy)).toBe("ask");
  const progress = files.getByRole("progressbar", {name: "SFTP transfer progress"});
  await expect(progress).toHaveAttribute("value", "5");
  await expect(progress).toHaveAttribute("max", "15");
  await expect(progress).toHaveCSS("appearance", "none");
  await expect(files.getByRole("status")).toContainText("5 / 15 B");
  await page.evaluate(() => {
    (window as any).sftpProgress.conflict = {id: "file-conflict", path: "/home/test/hello.txt", directory: false};
  });
  const fileDialog = page.getByRole("dialog", {name: "Replace existing file?"});
  await expect(fileDialog).toContainText("/home/test/hello.txt");
  await fileDialog.getByLabel("Remember for file uploads to this server and user").check();
  await fileDialog.getByRole("button", {name: "Skip", exact: true}).click();
  await expect(fileDialog).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => (window as any).testCalls
    .find((call: any) => call.command === "sftp_resolve_upload_conflict")?.args)).toMatchObject({
      conflict: "file-conflict", replace: false,
    });


  await files.getByRole("button", {name: "Upload folder", exact: true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls
    .find((call: any) => call.command === "sftp_upload_folder")?.args.conflictPolicy)).toBe("skip");
  await page.evaluate(() => {
    (window as any).sftpProgress.conflict = {id: "folder-conflict", path: "/home/test/project", directory: true};
  });
  const folderDialog = page.getByRole("dialog", {name: "Merge folders?"});
  await expect(folderDialog).toContainText("/home/test/project");
  await folderDialog.getByRole("button", {name: "Merge", exact: true}).click();
  await expect(folderDialog).toHaveCount(0);
  await page.getByRole("button", {name: "Settings", exact: true}).click();
  const settings = page.getByRole("dialog");
  await settings.getByRole("tab", {name: "Files", exact: true}).click();
  const reset = settings.getByRole("button", {name: "Ask again on upload conflicts"});
  await expect(reset).toBeVisible();
  await reset.click();
  await expect(reset).toHaveCount(0);
});

test("SFTP browsing and progress height stay usable during an upload", async ({page}) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id:"upload-browse", name:"Upload host", host:"example.test", port:22, username:"test", kind:"ssh", group:""}];
  });
  await page.goto("/");
  await page.getByRole("button", {name:"Open session: Upload host", exact:true}).click();
  await page.getByRole("button", {name:"Connect", exact:true}).click();
  const files = page.getByRole("region", {name:"Files", exact:true});
  const path = files.getByLabel("Remote directory");
  await expect(path).toHaveValue("/home/test");
  const start = "small.txt";
  await page.evaluate(name => {
    (window as any).sftpProgress = {id:"running-upload", name, direction:"upload", bytes:123, total:456, state:"running"};
  }, start);
  const progress = files.locator(".sftp-progress");
  await expect(progress).toContainText(start);
  const height = await progress.evaluate(element => element.getBoundingClientRect().height);

  const longName = "nested/very-long-folder-name/".repeat(12) + "example.txt";
  await page.evaluate(name => { (window as any).sftpProgress.name = name; }, longName);
  await expect(progress.getByText(longName, {exact:true})).toHaveAttribute("title", longName);
  expect(await progress.evaluate(element => element.getBoundingClientRect().height)).toBe(height);
  await files.getByRole("button", {name:"Upload file…", exact:true}).click();
  const cancelQueued = files.getByRole("button", {name: "Cancel queued hello.txt"});
  await expect(cancelQueued).toBeVisible();
  await cancelQueued.click();
  await expect(cancelQueued).toBeHidden();
  await files.locator(".sftp-queue summary").click();
  await expect(files.getByRole("list", {name: "Transfers"})).toContainText("Cancelled");
  await expect(progress).toContainText("Transferring");
  await files.getByRole("button", {name:"Expand folder: docs"}).click();
  await expect(files.getByRole("button", {name:"Expand folder: docs"}).first()).toHaveAttribute("aria-expanded", "true");
  await files.getByRole("button", {name:"docs", exact:true}).first().dblclick();
  await expect(path).toHaveValue("/home/test/docs");
  await expect(progress).toContainText("Transferring");

  await page.evaluate(() => { (window as any).sftpProgress.state = "done"; });
  await expect(progress).toContainText("Completed");
  await expect(path).toHaveValue("/home/test/docs");
});

test("immediate SFTP upload completion refreshes the current folder", async ({page}) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id:"refresh-test", name:"Refresh host", host:"example.test", port:22, username:"test", kind:"ssh", group:""}];
    mock.immediateUpload = true;
  });
  await page.goto("/");
  await page.getByRole("button", {name:"Open session: Refresh host", exact:true}).click();
  await page.getByRole("button", {name:"Connect", exact:true}).click();
  await expect(page.getByLabel("Remote directory")).toHaveValue("/home/test");
  const count = () => page.evaluate(() => (window as any).testCalls.filter((c:any) => c.command === "sftp_list" && c.args.path === "/home/test").length);
  const before = await count();
  await page.getByRole("button", {name:"Upload file…", exact:true}).click();
  await expect.poll(count).toBeGreaterThan(before);
  await expect(page.getByLabel("Remote directory")).toHaveValue("/home/test");
});
