# SFTP navigation

Under **Settings → Files**, choose the default SFTP starting directory and whether to open SFTP automatically. A saved SSH session can inherit the global directory, use the server's default with a dot, or specify an absolute path. The server’s starting directory can differ from the interactive shell’s home. Use the actual absolute home path as the session override when the server starts in a parent folder. Switching tabs keeps the last directory for the live connection. Right-click the file list and choose **Open SFTP start folder** to return to the effective start path.

Use **Settings → Files** to set the workspace default. In a saved SSH profile, set **Follow terminal folder** to On, Off or the workspace default. TermiX applies that choice when connecting. The folder-sync button in the SFTP header overrides it for the current connection.

TermiX uses OSC 7 when the remote shell reports its directory. On compatible Linux hosts, TermiX can also read the login shell’s current directory over SFTP while the panel is open. Shell startup files stay intact. The server must make `/proc` visible over SFTP for this to work. A nested shell, such as a shell started through `sudo` or inside a multiplexer, needs to report its own directory through OSC 7.

The **File details** button in the SFTP header switches to a compact table showing name, size, owner, group, access and last modification. Account names are resolved when the server supports the OpenSSH account-name extension; numeric IDs are shown otherwise. Unavailable metadata is blank. Hover over the access value for octal permissions. Widen the sidebar or scroll horizontally to view the remaining columns. The view selection is remembered.

![SFTP details table with example files](media/sftp-details.png) The SFTP and sidebar dividers show a guide while dragging and resize the terminal when released.

The SFTP toolbar eye button toggles dotfiles and preserves the choice across app restarts. To run a regular `.sh` file, use **Run script** on the file and confirm the path and session when that terminal is at an empty POSIX shell prompt. The shortcut in the file row can be hidden under **Settings → Files**.

Uploads ask when a regular file already exists. Replace, skip or cancel from the dialog. You can remember the file rule for the current host key and account. Reset it in **Settings → Files → Active SSH session → Ask again on upload conflicts**. An existing folder has a separate merge confirmation. Files unique to either folder stay in place. The active directory refreshes after transfer completion, including a successful replacement.

Successful integrated editor saves refresh the current SFTP directory. The editor hides by default and retains open tabs. Disable **Hide editor after successful save** under **Settings → Preferred editor** to keep it visible.
