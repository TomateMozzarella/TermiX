use std::io::Read;

const CAPABILITY: &str = r#"case "$SHELL" in /*) case "${SHELL##*/}" in bash|sh|dash|zsh|ksh) if test -x "$SHELL" && test -d /proc/$$/cwd; then printf 'termix-cwd-v1\n'; fi;; esac;; esac"#;
const START: &str = r#"printf '\033]777;termix-cwd-pid=%s\007' "$$"; exec "$SHELL" -l"#;

pub(super) fn available(session: &ssh2::Session) -> bool {
    let Ok(mut probe) = session.channel_session() else { return false };
    if probe.exec(CAPABILITY).is_err() {
        return false;
    }
    let mut reply = Vec::new();
    let valid = (&mut probe).take(32).read_to_end(&mut reply).is_ok()
        && reply.as_slice() == b"termix-cwd-v1\n";
    valid && probe.wait_close().is_ok() && probe.exit_status().is_ok_and(|status| status == 0)
}

pub(super) fn start(channel: &mut ssh2::Channel, report_folder: bool) -> Result<(), ssh2::Error> {
    if report_folder && channel.exec(START).is_ok() {
        return Ok(());
    }
    channel.shell()
}
