import { test, expect, type Page } from "@playwright/test";
import { mockDesktop, preview } from "./desktop";
async function start(page: Page, status: string) {
  await mockDesktop(page, true); await page.goto("/");
  await page.evaluate(status => { const w = window as any; w.hostStatus = status; w.savedSessions = [{ id: "session-test", name: "Test server", host: "example.test", port: 22, username: "test-user", kind: "ssh", group: "General" }]; }, status);
  // Refreshing the session list uses the same normal app refresh path.
  await page.getByRole("button", { name: "Add session", exact: true }).click();
  await page.getByLabel("Hostname / IP", { exact: true }).fill("example.test"); await page.getByLabel("Username", { exact: true }).fill("test-user"); await page.getByRole("button", { name: "Save session", exact: true }).click();
  await page.getByRole("button", { name: "Expand folder: General", exact: true }).click();
  await page.getByRole("button", { name: "Open session: Test server", exact: true }).click();
}
test("unknown hosts require explicit trust before credentials appear", async ({ page }) => {
  await start(page, "unknown"); await expect(page.getByText(/This server is not known yet/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Trust server and continue", exact: true })).toBeDisabled(); await expect(page.getByLabel("Authentication", { exact: true })).toHaveCount(0);
  await preview(page, "TermiX-0.4.0-SSH-Verify");
  await page.getByRole("checkbox").check(); await page.getByRole("button", { name: "Trust server and continue", exact: true }).click(); await expect(page.getByLabel("Authentication", { exact: true })).toBeVisible();
});
test("changed host keys are blocked until fingerprint and exact hostname are confirmed", async ({ page }) => {
  await start(page, "changed"); await expect(page.getByText(/The server key has CHANGED/)).toBeVisible(); await expect(page.getByText("SHA256:old-test-fingerprint")).toBeVisible();
  const replace = page.getByRole("button", { name: "Replace trusted key and continue", exact: true }); await page.getByRole("checkbox").check(); await expect(replace).toBeDisabled();
  await page.getByLabel(/Type the hostname/).fill("wrong.test"); await expect(replace).toBeDisabled(); await page.getByLabel(/Type the hostname/).fill("example.test"); await expect(replace).toBeEnabled();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  expect(await page.evaluate(() => (window as any).testCalls.filter((c: any) => c.command === "ssh_open").length)).toBe(0);
});
test("password fields clear during authentication, no credentials enter preferences, late connection is closed", async ({ page }) => {
  await start(page, "known"); await page.getByLabel("Authentication", { exact: true }).selectOption("password");
  await page.getByLabel("Password", { exact: true }).fill("test-only-sensitive-value"); await page.evaluate(() => { (window as any).sshDelay = true; }); await page.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(page.getByLabel("Password", { exact: true })).toHaveValue("");
  expect(await page.evaluate(() => localStorage.getItem("test-preferences"))).toBeNull();
  await page.getByRole("button", { name: "Cancel", exact: true }).click(); await page.evaluate(() => (window as any).resolveSsh("late-result"));
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.some((c: any) => c.command === "close_terminal" && c.args.id === "late-result" && c.args.transport === "ssh"))).toBe(true);
});

for (const status of ['known', 'changed'] as const) {
  test(`saved password on sidebar click only connects automatically with a ${status} host after verification`, async ({page}) => {
    await mockDesktop(page, true);
    await page.addInitScript(status => {
      const mock = window as any;
      mock.hostStatus = status;
      mock.savedSessions = [{id: 'stored-test', name: 'Stored', host: 'example.test', port: 22, username: 'test', kind: 'ssh', group: '', authMethod: 'stored'}];
    }, status);
    await page.goto('/');
    await page.getByRole('button', {name: 'Open session: Stored', exact:true}).click();
    const calls = () => page.evaluate(() => (window as any).testCalls.filter((call: any) => call.command === 'ssh_open').map((call: any) => call.args));
    if (status === 'known') {
      await expect(page.getByRole('tab', {name:'Stored', exact:true})).toBeVisible();
      expect(await calls()).toEqual([expect.objectContaining({decision:'known', auth:expect.objectContaining({method:'stored',password:''})})]);
    } else {
      await expect(page.getByRole('button', {name: 'Replace trusted key and continue', exact:true})).toBeDisabled();
      expect(await calls()).toEqual([]);
    }
  });
}

for (const trigger of ['key', 'button', 'changed'] as const) {
  test(`reconnect after disconnect uses saved credentials only after host verification (${trigger})`, async ({page}) => {
    await mockDesktop(page, true);
    await page.addInitScript(() => {
      const mock = window as any;
      mock.hostStatus = 'known';
      mock.savedSessions = [{id:'reconnect-stored', name:'Reconnect host', host:'example.test', port:22, username:'test', kind:'ssh', group:'', authMethod:'stored'}];
    });
    await page.goto('/');
    await page.getByRole('button', {name:'Open session: Reconnect host', exact:true}).click();
    await expect(page.getByRole('tab', {name:'Reconnect host', exact:true})).toBeVisible();
    await page.getByRole('button', {name:'SFTP', exact:true}).click();
    await page.getByRole('button', {name:'Edit: hello.txt', exact:true}).click();
    const editor = page.getByRole('dialog', {name:'TermiX Editor', exact:true});
    await editor.getByRole('button', {name:'Close editor', exact:true}).click();
    await expect(editor).toBeHidden();
    await page.evaluate(() => { (window as any).disconnectSsh = true; });
    const reconnect = page.getByRole('button', {name:/^Reconnect/});
    await expect(reconnect).toBeVisible();
    await page.evaluate(changed => {
      const mock = window as any;
      mock.disconnectSsh = false;
      mock.hostStatus = changed ? 'changed' : 'known';
      mock.sshResult = 'ssh-reconnected';
    }, trigger === 'changed');
    if (trigger === 'key') await page.getByRole('textbox', {name:'Terminal input'}).press('r');
    else await reconnect.click();
    const calls = () => page.evaluate(() => (window as any).testCalls.filter((call: any) => call.command === 'ssh_open').map((call: any) => call.args));
    if (trigger === 'changed') {
      await expect(page.getByRole('button', {name:'Replace trusted key and continue', exact:true})).toBeDisabled();
      expect(await calls()).toHaveLength(1);
    } else {
      await expect.poll(calls).toHaveLength(2);
      expect((await calls())[1]).toEqual(expect.objectContaining({decision:'known', auth:expect.objectContaining({method:'stored',password:''})}));
      await expect(reconnect).toHaveCount(0);
      await expect(page.getByRole('tab', {name:'Reconnect host', exact:true})).toHaveCount(1);
    }
  });
}

test("SSH password Enter submits once and themed context menu protects secrets", async ({page}) => {
  await start(page, "known");
  await page.getByLabel("Authentication", {exact:true}).selectOption("password");
  const password = page.getByLabel("Password", {exact:true});
  await password.fill("fixture-password");
  await password.selectText();
  await password.click({button:"right"});
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitem", {name:"Copy",exact:true})).toBeDisabled();
  await expect(menu.getByRole("menuitem", {name:"Cut",exact:true})).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await expect(password).toHaveValue("fixture-password");
  await page.evaluate(() => {
    const title = document.querySelector(".ssh-dialog .preferences-brand span")!;
    const range = document.createRange();
    range.selectNodeContents(title);
    document.getSelection()!.removeAllRanges();
    document.getSelection()!.addRange(range);
  });
  await page.locator(".ssh-dialog .preferences-brand span").click({button:"right"});
  await expect(menu.getByRole("menuitem", {name:"Copy",exact:true})).toBeEnabled();
  await menu.getByRole("menuitem", {name:"Copy",exact:true}).click();
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.find((c:any) => c.command === "write_terminal_clipboard")?.args.text)).toBe("Secure connection");
  await password.press("Enter");
  await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c:any) => c.command === "ssh_open").length)).toBe(1);
  await expect(page.getByRole("dialog")).toHaveCount(0);
});
