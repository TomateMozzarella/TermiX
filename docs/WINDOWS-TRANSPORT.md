# Windows transport and installer evaluation

The [Windows SSH comparison workflow](../.github/workflows/transport-comparison.yml) runs on demand and compares both clients against the same isolated SSH server. It verifies the fixture host key and collects five samples for each client. The CSV records authenticated connection setup, first terminal output, SFTP initialization and directory listing, and terminal and SFTP operations while a forwarding channel is open. The benchmark excludes user machines, public hosts, DNS and WAN latency. The libssh2 sample uses a dedicated forwarding connection, matching the shape of the shipping implementation. The russh sample multiplexes operations on one socket.

The candidate checks password authentication, PTY output, directory listings and concurrent channel operation. Production adoption also requires parity for keys, agents, recovery, remote forwarding, reconnect and compatible SFTP writes. TermiX ships libssh2 in v0.16. The normal Windows suite verifies stalled forwarding-channel and listener startup, SFTP and shell continuity, and both forwarding directions.

## Windows loopback results

Median of five measurements per client, in milliseconds. The [comparison run](https://github.com/TomateMozzarella/TermiX/actions/runs/52788895120) retains the raw samples and resolved dependency lockfile.

| Client | Connect and authenticate | First PTY output | First SFTP list | Shell and SFTP with a tunnel open |
| --- | ---: | ---: | ---: | ---: |
| libssh2 | 3.48 | 0.78 | 2.17 | 2.43 |
| russh | 3.00 | 0.79 | 2.57 | 2.69 |

The timings are specific to the loopback fixture. The tunnel columns also reflect the different connection layouts. They do not establish an overall performance advantage or justify a transport migration.

## Terminal output

The binary push experiment sends raw packets through a Tauri channel with a single outstanding acknowledgement. The Rust test checks byte preservation, backpressure and termination when the consumer goes away. This in-process test does not measure WebView delivery or window handoff. The shipping pull path already waits for xterm to consume each binary packet. It remains enabled while a future end-to-end push comparison covers WebView delivery and live handoff.

## Windows installer

Inno Setup supports per-user installation with [PrivilegesRequired=lowest](https://jrsoftware.org/ishelp/index.php?topic=setup_privilegesrequired). It maintains [its own uninstall identity](https://jrsoftware.org/ishelp/index.php?topic=setup_appid). A switch would need an explicit migration of the existing NSIS registration, install location, shortcuts and updater invocation. The TermiX updater currently detects NSIS through its install marker and uses the NSIS quiet upgrade and restart path.

Keep NSIS for v0.16. Windows release CI exercises an upgrade over v0.15.1 with the old app running and checks automatic restart, profiles, known hosts, shortcuts and publisher metadata. A future Inno Setup candidate needs the equivalent migration test, clean uninstall registration, a fallback after cancellation and a compatible signed-update handoff.
