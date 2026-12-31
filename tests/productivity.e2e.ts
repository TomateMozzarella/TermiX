import { test, expect } from "@playwright/test";
import { mockDesktop, preview } from "./desktop";
async function ssh(page: import('@playwright/test').Page, external = false, sftpOpenOnConnect = false) {
 await mockDesktop(page, true, false, sftpOpenOnConnect); await page.addInitScript(({external}) => { const w = window as any; w.hostStatus = 'known'; w.savedSessions = [{id:'e1', name:'Editor host', host:'example.test', port:22, username:'test', kind:'ssh', group:'Production'}]; w.sftpListings = {'/home/test/docs': {path:'/home/test/docs', entries:[{name:'docs-cycle', path:'/home/test/docs', directory:true, link:false}, {name:'nested.txt', path:'/home/test/docs/nested.txt', directory:false, link:false, size:12}, {name:'nested-duplicate', path:'/home/test/docs/nested.txt', directory:false, link:false, size:12}]}}; if (external) localStorage.setItem('test-preferences', JSON.stringify({schemaVersion:2, setupVersion:2, setupComplete:true, defaultShell:'powershell', fontSize:15, language:'en', theme:'dark', accent:'#71c9bd', editor:'notepad++', editorPath:'C:\\Tools\\notepad++.exe', editorOpenMode:'external', uiScale:100})); }, {external});
 await page.goto('/'); await page.getByRole('button', {name:'Expand folder: Production', exact:true}).click(); await page.getByRole('button', {name:'Open session: Editor host', exact:true}).click(); await page.getByRole('button', {name:'Connect', exact:true}).click();
}
test('shared SFTP replaces the library, expandable directories do not change the current path', async ({page}) => {
 await ssh(page); await expect(page.locator('.folder-children').getByText('Editor host', {exact:true})).toBeVisible();
 await page.getByRole('button', {name:"SFTP", exact:true}).click(); await expect(page.locator('.sidebar')).toBeHidden(); await expect(page.locator('.files-container')).toHaveCount(0);
 await page.getByRole('button', {name:'Expand folder: docs', exact:true}).click(); await expect(page.getByText('nested.txt', {exact:true})).toBeVisible(); await expect(page.locator('.sftp-row')).toHaveCount(3); await expect(page.getByLabel('Remote directory', {exact:true})).toHaveValue('/home/test');
 await page.getByRole('button', {name:'Expand folder: docs', exact:true}).click(); await expect(page.getByText('nested.txt', {exact:true})).toHaveCount(0); await page.getByRole('button', {name:'Sessions', exact:true}).click(); await expect(page.locator('.sidebar')).toBeVisible();
});
test('external opening is nonmodal; unchanged return stays in terminal and changed saves need approval', async ({page}) => {
 const requests:string[]=[];page.on('request',r=>requests.push(r.url()));await ssh(page,true);await page.getByRole('button',{name:'SFTP',exact:true}).click();await page.evaluate(()=>{(window as any).externalDelay=true;});await page.getByRole('button',{name:'Edit: hello.txt',exact:true}).dblclick();
 await expect.poll(()=>page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='editor_external').length)).toBe(1);
 await expect(page.getByRole('button',{name:/^External files/})).toBeVisible(); await expect(page.getByRole('dialog')).toHaveCount(0); await expect(page.locator('.terminal-layer:visible .xterm-helper-textarea')).toBeFocused(); expect(requests.some(url=>url.includes("/assets/EditorDialog-"))).toBe(false);
 await page.evaluate(()=>window.dispatchEvent(new Event('focus')));await expect(page.getByRole('dialog')).toHaveCount(0);
 await page.evaluate(()=>{(window as any).externalText='external edit';(window as any).externalVersion='changed-1';window.dispatchEvent(new Event('focus'));});
 const dialog=page.getByRole('dialog',{name:'Transfer external changes?',exact:true});await expect(dialog).toBeVisible();expect(await page.evaluate(()=>(window as any).editorSaved)).toBeUndefined();
 await dialog.getByRole('button',{name:'Later',exact:true}).click();await expect(page.getByRole('dialog')).toHaveCount(0);
 await page.getByRole('button',{name:/^External files/}).click();
 await page.getByRole('button',{name:'Local copy',exact:true}).click();
 const localCopy=page.getByRole('dialog',{name:'Local working copy',exact:true});
 await expect(localCopy.getByLabel('Local file path')).toHaveValue("C:\\Temp\\TermiX\\hello.txt");
 await localCopy.getByRole('button',{name:'Close',exact:true}).click();
 await page.getByRole('button',{name:'Review changes',exact:true}).click();await page.getByRole('button',{name:'Transfer to server',exact:true}).click();await expect.poll(()=>page.evaluate(()=>(window as any).editorSaved)).toBe('external edit');await expect(page.getByRole('dialog')).toHaveCount(0);
 await page.getByRole('button',{name:'Finish editing',exact:true}).click();
 const finish=page.getByRole('dialog',{name:'Confirm changes',exact:true});
 await finish.getByRole('button',{name:'Cancel',exact:true}).last().click();
 await expect.poll(()=>page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='editor_close').length)).toBe(0);
 await page.getByRole('button',{name:'Finish editing',exact:true}).click();
 await finish.getByRole('button',{name:'Confirm',exact:true}).click();
 await expect.poll(()=>page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='editor_close').length)).toBe(1);
});

test('visible find/replace, read-only comparison and maximized editor preserve buffers', async ({page}) => {
 await ssh(page); await page.getByRole('button', {name:"SFTP", exact:true}).click(); await page.getByRole('button', {name:'Edit: hello.txt', exact:true}).click(); const dialog = page.getByRole('dialog', {name:'TermiX Editor', exact:true}); await expect(dialog.locator('.monaco-editor')).toBeVisible();
 await dialog.getByRole('button', {name:'Replace', exact:true}).click(); await expect(dialog.getByRole('region', {name: 'Editor search'})).toBeVisible(); const find = dialog.getByRole('region', {name: 'Editor search'}); await find.getByRole('textbox', {name:'Find text', exact:true}).fill('original'); await find.getByRole('textbox', {name:'Replacement text', exact:true}).fill('changed'); await find.getByRole('button', {name:"Replace all", exact:true}).click(); await dialog.getByRole('button', {name:'Save to server', exact:true}).click(); await expect.poll(()=>page.evaluate(()=>(window as any).editorSaved)).toBe('changed text\n'); await page.evaluate(() => {
   (window as any).sftpListings = {"/home/test/docs": {path:"/home/test/docs", entries:[{name:"second.txt",path:"/home/test/docs/second.txt",size:14,directory:false,link:false}]}};
 });
 await expect(dialog).toBeHidden(); await page.getByRole('textbox', {name:'Remote directory', exact:true}).fill('/home/test/docs'); await page.getByRole('textbox', {name:'Remote directory', exact:true}).press('Enter'); await page.getByRole('button', {name:'Edit: second.txt', exact:true}).click(); await expect(dialog.getByRole('tab')).toHaveCount(2); await dialog.getByRole('button', {name:'Compare files', exact:true}).click(); await expect(dialog.locator('.monaco-diff-editor')).toBeVisible(); await expect(dialog.locator('.monaco-diff-editor .line-insert').first()).toBeVisible(); await dialog.getByRole('button', {name:'Maximize editor', exact:true}).click(); expect((await dialog.boundingBox())!.width).toBe(1280); expect((await dialog.boundingBox())!.x).toBe(0); await expect(dialog.getByRole('button',{name:'Save to server',exact:true})).toBeInViewport({ratio:1}); await preview(page, 'TermiX-0.7.0-Compare'); await dialog.getByRole('button', {name:'Restore editor', exact:true}).click(); await expect(dialog.getByRole('button', {name:'Save to server', exact:true})).toBeDisabled();
});
test('tab menus split, rename and protect pinned tabs during bulk close without restarting shells', async ({page}) => {
 await mockDesktop(page, true); await page.goto('/'); await page.getByRole("button", { name: "New tab", exact: true }).click(); await page.getByRole('button', {name:'New tab', exact:true}).click(); await expect.poll(() => page.evaluate(() => (window as any).testCalls.filter((c:any)=>c.command==='open_terminal').length)).toBe(2);
 await page.locator('.tab').first().click({button:'right'}); await page.getByRole('menuitem', {name:'Rename tab', exact:true}).click(); await expect(page.getByRole('heading', {name:'Rename tab', exact:true})).toBeFocused(); await page.getByLabel('Tab name', {exact:true}).fill('Primary'); await page.getByRole('button', {name:'Save changes', exact:true}).click();
 await page.locator('.tab').first().click({button:'right'}); await page.getByRole('menuitem', {name:'Pin / unpin tab', exact:true}).click(); await page.locator('.tab').first().click({button:'right'}); await page.getByRole('menuitem', {name:'Split terminals', exact:true}).click(); await expect(page.locator('.terminal-layer:visible')).toHaveCount(2); await preview(page,'TermiX-0.7.0-Split');
 expect(await page.evaluate(() => (window as any).testCalls.filter((c:any)=>c.command==='open_terminal').length)).toBe(2); await page.locator('.tab').first().click({button:'right'}); await page.getByRole('menuitem', {name:'Close all unpinned tabs', exact:true}).click(); await expect(page.locator('.tab')).toHaveCount(1); await expect(page.getByRole('tab')).toContainText('Primary');
});
test('terminal context search finds output and saved commands run in the selected terminal', async ({page}) => {
 await mockDesktop(page,true); await page.addInitScript(()=>{(window as any).terminalOutput='Welcome unique needle\r\n';}); await page.goto('/'); await page.getByRole("button", { name: "New tab", exact: true }).click(); await page.locator('.terminal-host').click({button:'right'}); await page.getByRole('menuitem',{name:'Find',exact:true}).click(); await page.getByLabel('Find in terminal').fill('needle'); await page.getByRole('button',{name:'Next',exact:true}).click(); await expect(page.getByText('No match',{exact:true})).toHaveCount(0);
 const search = page.getByRole('search', {name:'Terminal search'});
 const horizontalInset = await search.evaluate(form => form.parentElement!.clientWidth - form.offsetWidth);
 expect(horizontalInset).toBe(16);
 const verticalGaps = await search.evaluate(form => {
   const pane = form.closest('.terminal-layer')!.getBoundingClientRect();
   const bar = form.getBoundingClientRect();
   const output = form.parentElement!.querySelector('.xterm-screen')!.getBoundingClientRect();
   return {above: bar.top - pane.top, below: output.top - bar.bottom};
 });
 expect(verticalGaps.above).toBeGreaterThan(0);
 expect(verticalGaps.below).toBeCloseTo(verticalGaps.above);
 const query = search.getByRole('textbox');
 await query.fill('absent-search-term');
 await query.press('Enter');
 await expect(search.getByRole('status')).toHaveText('No match');
 await query.press('Escape');
 await expect(search).toBeHidden();
 await expect(page.getByRole('textbox', {name:'Terminal input', exact:true})).toBeFocused();
 await page.keyboard.press('Control+f');
 await expect(query).toBeFocused();
 await query.press('Escape');
 const inputsBeforePalette = await page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='write_terminal').length); await page.keyboard.press('Control+Shift+P'); await expect(page.getByRole('dialog',{name:'Command palette',exact:true})).toBeVisible(); expect(await page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='write_terminal').length)).toBe(inputsBeforePalette); await page.getByRole('button',{name:'Command snippets',exact:true}).click(); await page.getByRole('button',{name:'New command',exact:true}).click(); await page.getByLabel('Name',{exact:true}).fill('Who am I'); await page.getByLabel('Command',{exact:true}).fill('whoami'); await page.getByRole('button',{name:'Save command',exact:true}).click(); const before=await page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='write_terminal').length);
 await expect(page.getByRole('tab', {name:'Windows PowerShell', exact:true})).toHaveAttribute('aria-selected', 'true');
 await page.getByRole('button',{name:'Run: Who am I',exact:true}).click(); await expect.poll(()=>page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='write_terminal').length)).toBeGreaterThan(before);await expect(page.locator('.terminal-layer:visible .xterm-helper-textarea')).toBeFocused();
});
test('records input from the selected terminal and lets the user edit before saving', async ({page}) => {
 await mockDesktop(page, true);
 await page.goto('/');
 await page.getByRole('button', {name: 'New tab', exact: true}).click();
 await page.getByRole('button', {name: 'Commands', exact: true}).click();
 const record = page.getByRole('button', {name: 'Record macro', exact: true});
 await expect(record).toBeEnabled();
 const search = page.getByRole('textbox', {name: 'Search commands'});
 expect(Math.abs((await record.boundingBox())!.width - (await search.boundingBox())!.width)).toBeLessThan(2);
 await expect(page.locator('.command-target')).toHaveCount(0);
 await record.click();
 await expect(page.locator('.terminal-layer:visible .xterm-helper-textarea')).toBeFocused();
 await page.keyboard.type('echo first');
 await page.keyboard.press('Enter');
 await page.keyboard.type('echo second');
 await expect(page.getByLabel('Recorded input')).toContainText('echo first ⏎');
 const stop = page.getByRole('button', {name: 'Stop and review'});
 const discard = page.getByRole('button', {name: 'Discard recording'});
 const actions = page.locator('.macro-recording-actions');
 expect((await stop.boundingBox())!.width).toBe((await actions.boundingBox())!.width);
 expect((await discard.boundingBox())!.width).toBe((await actions.boundingBox())!.width);
 await preview(page, 'TermiX-0.12.6-Macro-recording');
 await stop.click();
 const command = page.getByRole('textbox', {name: 'Command', exact: true});
 await expect(command).toHaveValue('echo first\necho second');
 await command.fill('echo first\necho second\necho added');
 await page.getByLabel('Name', {exact: true}).fill('Recorded commands');
 await page.getByRole('button', {name: 'Save command', exact: true}).click();
 await expect(page.getByRole('button', {name: 'Run: Recorded commands'})).toBeVisible();
 expect(await page.evaluate(() => JSON.parse(localStorage.getItem('test-commands') ?? '{}').entries[0])).toMatchObject({text: 'echo first\necho second\necho added', recorded: true});
 await page.getByRole('button', {name: 'Run: Recorded commands'}).click();
 await expect.poll(() => page.evaluate(() => {
  const writes = (window as any).testCalls.filter((call: any) => call.command === 'write_terminal');
  return new TextDecoder().decode(Uint8Array.from(writes.at(-1).args.data));
 })).toBe('echo first\recho second\recho added');
});
test('opens SFTP after SSH connection and remembers when disabled', async ({page}) => {
 await ssh(page, false, true);
 const sftp = page.getByRole('button', {name: 'SFTP', exact: true});
 await expect(sftp).toHaveAttribute('aria-pressed', 'true');
 await expect(page.getByRole('button', {name: 'Edit: hello.txt', exact: true})).toBeVisible();

 await page.getByRole('button', {name: 'Settings', exact: true}).click();
 const dialog = page.getByRole('dialog');
 await dialog.getByRole('tab', {name: 'Files', exact: true}).click();
 const automatic = dialog.getByLabel('Open SFTP after connecting via SSH');
 await expect(automatic).toBeChecked();
 await preview(page, 'TermiX-0.12.6-SFTP-settings');
 await automatic.uncheck();
 await dialog.getByRole('button', {name: 'Save changes', exact: true}).click();
 await expect(dialog).toHaveCount(0);

 await page.reload();
 await page.getByRole('button', {name: 'Expand folder: Production', exact:true}).click();
 await page.getByRole('button', {name: 'Open session: Editor host', exact: true}).click();
 await page.getByRole('button', {name: 'Connect', exact: true}).click();
 await expect(sftp).toBeEnabled();
 await expect(sftp).toHaveAttribute('aria-pressed', 'false');
 await sftp.click();
 await expect(page.getByRole('button', {name: 'Edit: hello.txt', exact: true})).toBeVisible();
});
test('workspace restoration retains tab order and widths but never automatically authenticates SSH', async ({page}) => {
 await ssh(page); await page.getByRole("button", { name: "New tab", exact: true }).click(); await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('test-workspace')??'null')?.tabs.length)).toBe(2); await page.reload(); await page.getByRole('button',{name:'Restore workspace',exact:true}).click(); await expect(page.getByRole('tab')).toHaveCount(2); expect(await page.evaluate(()=>(window as any).testCalls.filter((c:any)=>c.command==='ssh_open').length)).toBe(0); await page.getByRole('tab', {name: 'Editor host', exact:true}).click(); await expect(page.getByRole('button',{name:/^Reconnect/})).toBeVisible();
});

test('workspace restore waits for the session catalog and drops deleted references', async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    const mock = window as any;
    mock.waitForCatalog = true;
    mock.savedSessions = [{id: "present", name: "Saved SSH", host: "example.test", port: 22, username: "test", kind: "ssh", group: ""}];
    localStorage.setItem("test-workspace", JSON.stringify({
      schemaVersion: 1, active: 0, sidebarWidth: 310, filesWidth: 310, verticalSplit: false,
      tabs: ["deleted", "present"].map(sessionId => ({sessionId, profile: null, pinned: false, color: null})),
    }));
  });
  await page.goto("/");
  const restore = page.getByRole("button", {name: "Restore workspace"});
  await expect(restore).toBeDisabled();
  await expect.poll(() => page.evaluate(() => typeof (window as any).releaseCatalog)).toBe("function");
  await page.evaluate(() => {
    const mock = window as any;
    mock.waitForCatalog = false;
    mock.releaseCatalog();
  });
  await restore.click();
  await expect(page.getByRole("tab", {name: "Saved SSH", exact: true})).toBeVisible();
  await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem("test-workspace") ?? "null")?.tabs.map((tab: {sessionId: string}) => tab.sessionId))).toEqual(["present"]);
  expect(await page.evaluate(() => (window as any).testCalls.some((call: {command: string}) => call.command === "ssh_open"))).toBe(false);
});

test('shows the terminal menu focus ring only after arrow navigation', async ({page}) => {
  await mockDesktop(page, true);
  await page.goto('/');
  await page.getByRole('button', {name: 'New tab', exact: true}).click();
  const terminal = page.locator('.terminal-host');
  const menu = page.getByRole('menu');
  const copy = menu.getByRole('menuitem', {name: 'Copy', exact: true});
  const copyAll = menu.getByRole('menuitem', {name: 'Copy all', exact: true});

  await terminal.click({button: 'right'});
  await expect(copy).toBeFocused();
  await expect(copy).toHaveCSS('outline-style', 'none');
  await page.keyboard.press('ArrowDown');
  await expect(copyAll).toBeFocused();
  await expect(copyAll).toHaveCSS('outline-style', 'solid');
  await page.keyboard.press('ArrowUp');
  await expect(copy).toBeFocused();
  await expect(copy).toHaveCSS('outline-style', 'solid');
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();

  await terminal.click({button: 'right'});
  await expect(copy).toBeFocused();
  await expect(copy).toHaveCSS('outline-style', 'none');
});

test('uses the same remembered clipboard consent for menu paste and Ctrl+V', async ({page}) => {
 await page.emulateMedia({colorScheme: 'dark'});
 await mockDesktop(page, true);
 await page.addInitScript(() => { (window as any).clipboardText = 'clipboard example'; });
 await page.goto('/');
 await page.getByRole('button', {name: 'New tab', exact: true}).click();
 const terminal = page.locator('.terminal-host');
 const consent = page.getByRole('dialog', {name: 'Allow clipboard access?'});
 // Linux can emit a paste event on middle-click independently of our shortcuts.
 await terminal.locator('.xterm-helper-textarea').dispatchEvent('paste');
 await expect(consent).toBeHidden();
 expect(await page.evaluate(() => (window as any).testCalls.some((call: any) => call.command === 'read_terminal_clipboard'))).toBe(false);

 await terminal.click({button: 'right'});
 await expect(consent).toBeHidden();
 await page.getByRole('menuitem', {name: 'Paste', exact: true}).click();
 await expect(consent).toBeVisible();
 expect(await page.evaluate(() => (window as any).testCalls.some((call: any) => call.command === 'read_terminal_clipboard'))).toBe(false);
 await preview(page, 'TermiX-Clipboard-Consent');
 await consent.getByRole('checkbox', {name: 'Always allow for terminal pastes'}).check();
 await consent.getByRole('button', {name: 'Allow', exact: true}).click();
 const writes = () => page.evaluate(() => (window as any).testCalls.filter((call: any) => call.command === 'write_terminal').map((call: any) => new TextDecoder().decode(Uint8Array.from(call.args.data))));
 await expect.poll(writes).toEqual(['clipboard example']);
 await page.keyboard.press('Control+v');
 await expect.poll(writes).toEqual(['clipboard example', 'clipboard example']);
 await expect(consent).toBeHidden();
 await page.evaluate(() => { (window as any).clipboardText = 'one\ntwo'; });
 await page.keyboard.press('Control+Shift+v');
 const multiline = page.getByRole('dialog', {name: 'Paste multiple lines?'});
 await expect(multiline).toContainText('Paste multiple lines');
 await multiline.getByRole('button', {name: 'Cancel', exact: true}).last().click();
 expect(await writes()).toEqual(['clipboard example', 'clipboard example']);
 await terminal.locator('.xterm-helper-textarea').focus();
 await page.keyboard.press('Control+v');
 await multiline.getByRole('checkbox', {name: 'Remember for this terminal'}).check();
 await multiline.getByRole('button', {name: 'Paste', exact: true}).click();
 await expect.poll(writes).toEqual(['clipboard example', 'clipboard example', 'one\rtwo']);
 await page.keyboard.press('Control+v');
 await expect.poll(writes).toEqual(['clipboard example', 'clipboard example', 'one\rtwo', 'one\rtwo']);
 await expect(multiline).toHaveCount(0);
 await page.evaluate(() => { (window as any).clipboardText = ''; });
 await terminal.locator('.xterm-helper-textarea').focus();
 const before = await terminal.boundingBox();
 const resizeCount = () => page.evaluate(() => (window as any).testCalls.filter((call: any) => call.command === 'resize_terminal').length);
 const count = await resizeCount();
 await page.keyboard.press('Control+v');
 const toast = page.getByRole('status').filter({hasText: 'The clipboard contains no text.'});
 await expect(toast).toBeVisible();
 const toastBox = await toast.boundingBox();
 expect(before!.x + before!.width - toastBox!.x - toastBox!.width).toBeGreaterThanOrEqual(20);
 await preview(page, "TermiX-Clipboard-Notice");
 expect(await terminal.boundingBox()).toEqual(before);
 await toast.click();
 await expect(toast).toHaveCount(0);
 expect(await terminal.boundingBox()).toEqual(before);
 expect(await resizeCount()).toBe(count);
 const viewport = terminal.locator('.xterm-viewport');
 const scrollLayout = () => viewport.evaluate(element => ({
   overflows: element.scrollHeight > element.clientHeight,
   width: element.clientWidth,
   overflowY: getComputedStyle(element).overflowY,
 }));
 const emptyViewport = await scrollLayout();
 expect(emptyViewport).toMatchObject({overflows: false, overflowY: 'auto'});
 await page.evaluate(() => { (window as any).terminalOutput = 'scrollback line\r\n'.repeat(150); });
 await expect.poll(scrollLayout).toEqual({...emptyViewport, overflows: true});
 expect(await viewport.evaluate(element => getComputedStyle(element, '::-webkit-scrollbar-button').display)).not.toBe('none');
});

test("recovered editor files appear on startup without SSH or automatic upload", async ({page}) => {
  await mockDesktop(page, true);
  await page.addInitScript(() => { (window as any).recoveryCopies = [{id: "copy", active: false, remotePath: "/srv/config.yaml", localPath: "C:\\Recovery\\config.yaml"}]; });
  await page.goto("/");
  await page.getByRole("button", {name: "Recovered files · 1"}).click();
  const dialog = page.getByRole("dialog", {name: "Recovered external editor files"});
  await expect(dialog.getByLabel("/srv/config.yaml")).toHaveValue("C:\\Recovery\\config.yaml");
  await preview(page, "TermiX-Recovered-Files");
  expect(await page.evaluate(() => (window as any).testCalls.some((c: any) => ["ssh_open", "editor_save", "editor_external"].includes(c.command)))).toBe(false);
  const discard = dialog.getByRole("button", {name: "Discard local copy"});
  const confirmation = page.getByRole("dialog", {name: "Confirm changes"});
  await discard.click();
  await expect(confirmation).toContainText("C:\\Recovery\\config.yaml");
  await confirmation.getByRole("button", {name: "Cancel", exact: true}).last().click();
  await expect(discard).toBeVisible();
  await discard.click();
  await confirmation.getByRole("button", {name: "Confirm", exact: true}).click();
  await expect(discard).toHaveCount(0);
  const actions = await page.evaluate(() => (window as any).testCalls
    .filter((call: {command: string}) => ["editor_discard_recovery", "editor_save"].includes(call.command))
    .map((call: {command: string; args: {id: string}}) => [call.command, call.args.id]));
  expect(actions).toEqual([["editor_discard_recovery", "copy"]]);
});
