import { test, expect } from "@playwright/test";
import { mockDesktop, preview } from "./desktop";

test("SFTP remembers visibility, returns to its configured start folder and confirms upload conflicts", async ({ page }) => {
  await mockDesktop(page, true, false, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.hostStatus = "known";
    mock.savedSessions = [{id: "ssh", name: "Example", host: "example.test", port: 22, username: "test", kind: "ssh", group: ""}];
    mock.sftpListings = {
      ".": {path: "/home/test", entries: [
        {name: ".env", path: "/home/test/.env", directory: false, link: false, size: 12},
        {name: "project", path: "/home/test/project", directory: true, link: false, ownerId: 0, groupId: 1001, mode: 0o40750, modified: 0},
      ]},
      "/home/test/project": {path: "/home/test/project", entries: []},
    };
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
  const projectDetails = files.getByRole("button", {name: "project", exact: true}).locator("..").locator("dl");
  await expect(projectDetails.locator("dd")).toHaveText([
    "0", "1001", "0750",
    await page.evaluate(() => new Intl.DateTimeFormat("en", {dateStyle: "short", timeStyle: "short"}).format(0)),
  ]);
  await expect(files.getByRole("button", {name: /^\.env\b/}).locator("..").locator("dl dd")).toHaveText(["—", "—", "—", "—"]);
  await hidden.click();
  await page.reload();
  await connect();
  await expect(hidden).toHaveAttribute("aria-pressed", "false");
  await expect(details).toHaveAttribute("aria-pressed", "true");
  await expect(files.getByText(".env", {exact: true})).toHaveCount(0);

  await files.getByRole("button", {name: "project", exact: true}).click();
  await expect(path).toHaveValue("/home/test/project");
  await expect(files.getByText("Options", {exact: true})).toHaveCount(0);
  await files.locator(".sftp-list").click({button: "right"});
  await page.getByRole("menuitem", {name: "Open SFTP start folder"}).click();
  await expect(path).toHaveValue("/home/test");
  await preview(page, "TermiX-SFTP-sidebar");

  await files.getByRole("button", {name: "Upload file…", exact: true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls
    .find((call: any) => call.command === "sftp_upload")?.args.conflictPolicy)).toBe("ask");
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
