#!/usr/bin/env python3
"""Runs the built binary in a pseudo-terminal and checks how it treats the terminal.

Usage: python3 tests/terminal_test.py [path/to/cgmonitor]
"""

import fcntl
import os
import pty
import re
import resource
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time

BINARY = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "target/release/cgmonitor")
HIDE_CURSOR, SHOW_CURSOR = "\x1b[?25l", "\x1b[?25h"
WRAP_OFF, WRAP_ON = "\x1b[?7l", "\x1b[?7h"
CURSOR_UP = re.compile(r"\x1b\[\d+A")
failures = 0


def check(name, passed):
    global failures
    print(("ok   " if passed else "FAIL ") + name)
    failures += not passed


class Monitor:
    def __init__(self, interval="0.2", options=("--top",), file_limit=None):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            if file_limit:
                # Writing past the limit then fails like a full disk.
                signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
                resource.setrlimit(resource.RLIMIT_FSIZE, (file_limit, file_limit))
            os.execv(BINARY, [BINARY, "-n", interval, *options])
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


def run(*args):
    return subprocess.run([BINARY, *args], capture_output=True, text=True, timeout=5)


version = run("--version")
check("--version prints the name and version",
      version.returncode == 0 and re.fullmatch(r"cgmonitor \d+\.\d+\.\d+\n", version.stdout))
usage = run("--help")
check("--help prints the usage", usage.returncode == 0 and "--top" in usage.stdout)
wrong = run("--nope")
check("an unknown argument is an error", wrong.returncode == 2 and "Usage" in wrong.stderr)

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

check("lists the CPU and GPU processes", "Top CPU" in start and "Top GPU" in start)

plain = Monitor(options=())
table = plain.read()
check("shows no process lists without --top", "Usage" in table and "Top " not in table)
plain.kill()

# A long interval shows that a resize redraws at once, without waiting for the next sample.
slow = Monitor(interval="30")
slow.read(1.0)
fcntl.ioctl(slow.fd, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 25, 0, 0))
resized = slow.read(0.5)
check("resize clears the screen and redraws", "\x1b[2J" in resized and "Usage" in resized)


def redrawn_lines(rows):
    """Lines of the frame drawn right after resizing to `rows`."""
    fcntl.ioctl(slow.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, 80, 0, 0))
    return slow.read(0.5).split("\x1b[2J")[-1].count("\n")


# 3 table lines, then 2 blocks of a blank line, a header and the rows.
check("a tall window shows 5 processes per list", redrawn_lines(40) == 17)
check("a short window shortens both lists", redrawn_lines(12) == 11)
check("a very short window drops the lists", redrawn_lines(6) == 3)

check("shows no peaks without --peak", "Peak" not in start)
peak = Monitor(interval="30", options=("--top", "--peak"))
peaks = peak.read(1.0)
check("--peak shows both peak lines", "Peak CPU" in peaks and "Peak GPU" in peaks)
fcntl.ioctl(peak.fd, termios.TIOCSWINSZ, struct.pack("HHHH", 14, 80, 0, 0))
# 5 table lines, then 2 blocks of a blank line, a header and 2 rows.
check("peak lines leave fewer rows for the lists",
      peak.read(0.5).split("\x1b[2J")[-1].count("\n") == 13)
peak.kill()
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
check("resume draws below the shell output", not CURSOR_UP.search(first_frame))

os.write(app.fd, b"\x03")  # Ctrl+C
tail = app.read(0.4)
check("Ctrl+C restores cursor and wrapping", SHOW_CURSOR in tail and WRAP_ON in tail)
status = app.wait()
check("Ctrl+C exits cleanly", status is None or os.waitstatus_to_exitcode(status) == 0)
app.kill()

folder = tempfile.TemporaryDirectory()
path = os.path.join(folder.name, "log.csv")
logging = Monitor(options=("--log", path))
logging.read(1.0)
os.write(logging.fd, b"\x03")
logging.wait()
logging.kill()
rows = open(path).read().splitlines()
check("--log writes a header and one row per sample",
      rows[0].startswith("time,cpu_usage_percent,") and 3 <= len(rows) <= 8)
check("every row is complete, with a local time and a CPU usage",
      all(row.count(",") == 8 and re.match(r"\d{4}-\d\d-\d\d \d\d:\d\d:\d\d,\d", row)
          for row in rows[1:]))
check("the logged time is the local time",
      rows[1][:15] in {time.strftime("%Y-%m-%d %H:%M", time.localtime(time.time() - s))[:15]
                       for s in (0, 30, 60)})

with open(os.path.join(folder.name, "notes.txt"), "w") as notes:
    notes.write("keep me\n")
refused = run("--log", notes.name)
check("refuses to append to another file",
      refused.returncode == 1 and "not a cgmonitor log" in refused.stderr
      and open(notes.name).read() == "keep me\n")
missing = run("--log", os.path.join(folder.name, "no", "such.csv"))
check("an unusable log path is an error before the screen",
      missing.returncode == 1 and "Usage" not in missing.stdout and "no/such.csv" in missing.stderr)

full = Monitor(options=("--log", os.path.join(folder.name, "full.csv")), file_limit=300)
output = full.read(1.5)
check("a log that cannot be written is reported and the table goes on",
      "cannot write the log" in output and full.read().count("Usage") > 0)
full.kill()
folder.cleanup()

app = Monitor()
app.read()
os.write(app.fd, b"\x1c")  # Ctrl+\
tail = app.read(0.4)
check("Ctrl+\\ restores the terminal", SHOW_CURSOR in tail and WRAP_ON in tail)
app.kill()

sys.exit(1 if failures else 0)
