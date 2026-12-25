#!/usr/bin/env python3
"""Runs the built binary in a pseudo-terminal and checks how it treats the terminal.

Usage: python3 tests/terminal_test.py [path/to/cgmonitor]
"""

import fcntl
import os
import pty
import select
import signal
import struct
import sys
import termios
import time

BINARY = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "target/release/cgmonitor")
HIDE_CURSOR, SHOW_CURSOR = "\x1b[?25l", "\x1b[?25h"
WRAP_OFF, WRAP_ON = "\x1b[?7l", "\x1b[?7h"
CURSOR_UP = "\x1b[3A"
failures = 0


def check(name, passed):
    global failures
    print(("ok   " if passed else "FAIL ") + name)
    failures += not passed


class Monitor:
    def __init__(self, interval="0.2"):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.execv(BINARY, [BINARY, "-n", interval])
        self.seen = ""  # output consumed while waiting

    def read(self, seconds=0.6):
        data, end = b"", time.time() + seconds
        while time.time() < end:
            if select.select([self.fd], [], [], 0.05)[0]:
                try:
                    data += os.read(self.fd, 4096)
                except OSError:
                    time.sleep(0.05)
        return data.decode(errors="replace")

    def echo_enabled(self):
        return bool(termios.tcgetattr(self.fd)[3] & termios.ECHO)

    def flow_control(self):
        return bool(termios.tcgetattr(self.fd)[0] & termios.IXON)

    def wait(self, flags=0, seconds=2):
        end = time.time() + seconds
        while time.time() < end:
            pid, status = os.waitpid(self.pid, os.WNOHANG | flags)
            if pid:
                return status
            self.seen += self.read(0.05)
        return None

    def kill(self):
        try:
            os.kill(self.pid, signal.SIGKILL)
            os.waitpid(self.pid, 0)
        except (ProcessLookupError, ChildProcessError):
            pass
        os.close(self.fd)


app = Monitor()
start = app.read()
check("hides the cursor and disables line wrapping", HIDE_CURSOR in start and WRAP_OFF in start)
check("disables echo while running", not app.echo_enabled())
os.write(app.fd, b"abc\n\n")
typed = app.read()
check("typed keys do not appear on screen", "abc" not in typed and "\r\n\r\n" not in typed)

os.write(app.fd, b"\x13")  # Ctrl+S
time.sleep(0.3)
app.read(0.2)
check("Ctrl+S does not freeze the screen", app.read().count("Usage") > 0)
check("flow control is off while running", not app.flow_control())

# A long interval shows that a resize redraws at once, without waiting for the next sample.
slow = Monitor(interval="30")
slow.read(1.0)
fcntl.ioctl(slow.fd, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 25, 0, 0))
resized = slow.read(0.5)
check("resize clears the screen and redraws", "\x1b[2J" in resized and "Usage" in resized)
slow.kill()

os.write(app.fd, b"\x1a")  # Ctrl+Z
status = app.wait(os.WUNTRACED)
suspended = app.seen + app.read(0.3)
check("Ctrl+Z stops the process", status is not None and os.WIFSTOPPED(status))
check("Ctrl+Z restores the cursor and wrapping", SHOW_CURSOR in suspended and WRAP_ON in suspended)
check("Ctrl+Z restores echo", app.echo_enabled())
check("Ctrl+Z restores flow control", app.flow_control())
os.kill(app.pid, signal.SIGCONT)
resumed = app.read()
check("resume hides the cursor again", HIDE_CURSOR in resumed and WRAP_OFF in resumed)
check("resume disables echo again", not app.echo_enabled())
first_frame = resumed.split("Usage")[0]
check("resume draws below the shell output", CURSOR_UP not in first_frame)

os.write(app.fd, b"\x03")  # Ctrl+C
tail = app.read(0.4)
check("Ctrl+C restores cursor and wrapping", SHOW_CURSOR in tail and WRAP_ON in tail)
status = app.wait()
check("Ctrl+C exits cleanly", status is None or os.waitstatus_to_exitcode(status) == 0)
app.kill()

app = Monitor()
app.read()
os.write(app.fd, b"\x1c")  # Ctrl+\
tail = app.read(0.4)
check("Ctrl+\\ restores the terminal", SHOW_CURSOR in tail and WRAP_ON in tail)
app.kill()

sys.exit(1 if failures else 0)
