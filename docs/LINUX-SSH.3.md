Linux x86_64 prerelease. **Settings → About** shows `0.1.0-rc.5-linux.ssh.3`.

- Right-click **Paste** or press **Ctrl+Shift+V** inside the terminal. A clean single line is inserted without running it, including after a reconnect.
- Multiline text and a trailing newline open a local review. **Send to terminal** is enabled only if the current session supports bracketed paste. Cancel sends nothing; Send does not add an Enter.
- **Set up SSH** now shows how to create a local key when no public key is available. Private keys stay on your computer.
- The terminal can be expanded higher. Your saved device inventory stays in its existing location.

**Download:** Save the Linux tarball and `SHA256SUMS.txt` together, verify with `sha256sum -c SHA256SUMS.txt`, extract to a fresh directory, and run `./DrakOps`. Linux x86_64, glibc 2.39 or newer, OpenGL, X11 or Wayland. Keep the previous executable if you need to roll back. Run `./DrakOps --demo --demo-terminal` for a preview without a live SSH connection.

**Verified:** 109 tests passed, 3 ignored. Clipboard and terminal behavior were verified with isolated X11 and Wayland sessions and synthetic PTYs. The exact binary also launched through the app menu on Omarchy. No live SSH server or operating system changes were part of release QA. This release is Linux-only; it does not replace the existing Windows/macOS downloads.
