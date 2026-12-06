# SFTP navigation

Under **Settings → Files**, choose the default SFTP starting directory and whether to open SFTP automatically. A saved SSH session can inherit the global directory, use the server's default with a dot, or specify an absolute path. Switching tabs keeps the last directory for the live connection.

Enable **Options → Follow terminal folder** in the SFTP sidebar. A remote shell that emits OSC 7 reports its working directory whenever its prompt returns. If the shell does not report a directory, the sidebar continues to support manual navigation.

For Bash without shell integration, you can add this optional example to the remote user's interactive Bash configuration. If you already have prompt hooks, add the function to the existing prompt configuration instead of replacing it.

~~~bash
termix_report_folder() {
    local path="$PWD"
    path="${path//%/%25}"
    path="${path//#/%23}"
    path="${path//\?/%3F}"
    printf '\033]7;file://%s\007' "$path"
}
PROMPT_COMMAND+=(termix_report_folder)
~~~

The SFTP toolbar eye button toggles dotfiles. To run a regular `.sh` file, use **Run script** on the file and confirm the path and session when that terminal is at an empty POSIX shell prompt. The shortcut in the file row can be hidden under **Settings → Files**.
