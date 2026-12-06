# SFTP navigation

Under **Settings → Files**, choose the default SFTP starting directory and whether to open SFTP automatically. A saved SSH session can inherit the global directory, use the server's default with a dot, or specify an absolute path. Switching tabs keeps the last directory for the live connection.

Enable **Follow the terminal folder by default** under **Settings → Files**, or use **Options → Follow terminal folder** in the SFTP sidebar for the current connection.

A shell that already sends OSC 7 works directly. In Bash without folder reporting, wait for an empty prompt, then click **Set up folder following in Bash** in SFTP and confirm the target. TermiX adds a prompt hook in memory for that shell. It keeps existing prompt hooks and works until you leave the shell or disconnect. A failed `cd` keeps SFTP on the actual working folder.

For a permanent Bash setup across connections, you can add an equivalent prompt hook to your remote Bash configuration.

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
