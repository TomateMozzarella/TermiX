import { test, expect, type Locator } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import { mockDesktop } from "../tests/desktop";

test("capture the TermiX workspace, terminal search and editor", async ({ page }) => {
  const directory = "docs/media/frames/walkthrough";
  mkdirSync(directory, { recursive: true });
  const frames: { file: string; duration: number }[] = [];
  await mockDesktop(page, true);
  await page.addInitScript(() => {
    Object.assign(window, {
      hostStatus: "known",
      savedSessions: [{ id: "demo", name: "Development", kind: "ssh", host: "dev.example.test", port: 22, username: "alex", group: "" }],
      sshTerminalOutput: "Welcome to the development workspace\r\n\r\nalex@dev:~$ docker compose ps\r\nNAME       SERVICE    STATUS\r\nweb-1      web        Up 2 hours\r\nworker-1   worker     Up 2 hours\r\n\r\nalex@dev:~$ ",
      sftpListings: {
        ".": { path: "/home/alex", entries: [
          { name: "docs", path: "/home/alex/docs", directory: true, link: false },
          { name: "compose.yaml", path: "/home/alex/compose.yaml", size: 77, directory: false, link: false },
          { name: "README.md", path: "/home/alex/README.md", size: 256, directory: false, link: false },
        ] },
      },
      editorText: 'services:\n  web:\n    image: nginx:alpine\n    ports:\n      - "8080:80"\n',
    });
    localStorage.setItem("test-preferences", JSON.stringify({
      schemaVersion: 2, setupVersion: 2, setupComplete: true, defaultShell: "powershell",
      fontSize: 16, language: "en", theme: "dark", accent: "#71c9bd", editor: "integrated",
      editorPath: "", uiScale: 100, sftpOpenOnConnect: false,
    }));
  });
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await page.goto("/");
  await button("Open session: Development").click();
  await button("Connect").click();
  await expect(page.getByRole("complementary", { name: "Remote monitoring", exact: true })).toContainText("SSH 3");
  const terminal = page.locator(".terminal-host:visible");
  await expect(terminal).toContainText("docker compose ps");

  let position = { x: 620, y: 310 };
  await page.evaluate(({ x, y }) => {
    const pointer = document.createElement("div");
    pointer.id = "demo-pointer";
    Object.assign(pointer.style, {
      position: "fixed", left: x + "px", top: y + "px", width: "16px", height: "16px",
      border: "2px solid white", background: "#71c9bd88", boxShadow: "0 0 0 1px #131925",
      borderRadius: "50%", transform: "translate(-50%, -50%)",
      zIndex: "99999", pointerEvents: "none",
    });
    document.body.append(pointer);
  }, position);

  async function shot(duration: number, still?: string) {
    const file = String(frames.length).padStart(3, "0") + ".png";
    await page.screenshot({path: directory + "/" + file, animations: "disabled"});
    frames.push({ file, duration });
    if (still) {
      await page.screenshot({
        path: "docs/media/" + still + ".png", animations: "disabled",
        style: "#demo-pointer { visibility: hidden }",
      });
    }
  }

  async function point(target: Locator, rightClick = false) {
    const box = await target.boundingBox();
    if (!box) throw new Error("Missing demo target");
    const end = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    for (let step = 1; step <= 5; step++) {
      const cursor = { x: position.x + (end.x - position.x) * step / 5, y: position.y + (end.y - position.y) * step / 5 };
      await page.evaluate(({ x, y }) => {
        const pointer = document.getElementById("demo-pointer")!;
        pointer.style.left = x + "px";
        pointer.style.top = y + "px";
      }, cursor);
      await shot(65);
    }
    await target.click({ button: rightClick ? "right" : "left" });
    position = end;
  }

  await shot(1800, "workspace-dark");
  await point(terminal, true);
  const find = page.getByRole("menuitem", { name: "Find", exact: true });
  await expect(find).toBeVisible();
  await shot(1100);
  await point(find);
  const terminalSearch = page.getByRole("textbox", { name: "Find in terminal" });
  await terminalSearch.fill("docker");
  await terminalSearch.press("Enter");
  await shot(1800, "terminal-search-dark");
  await terminalSearch.press("Escape");
  await point(button("SFTP"));
  await expect(page.getByRole("toolbar", { name: "File actions", exact: true })).toBeVisible();
  await expect(button("Edit: compose.yaml")).toBeVisible();
  await shot(1500, "sftp-dark");
  await point(button("Edit: compose.yaml"));
  await expect(page.locator(".monaco-editor .view-line").first()).toContainText("services:");
  await shot(1500, "editor-dark");
  await point(button("Find"));
  await page.getByRole("textbox", { name: "Find text", exact: true }).fill("nginx");
  await expect(page.getByRole("region", { name: "Editor search", exact: true })).toContainText("1 matches");
  await shot(2200, "editor-search-dark");
  writeFileSync(directory + "/frames.json", JSON.stringify(frames), "utf8");
});
