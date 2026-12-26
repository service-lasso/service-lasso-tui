"""Linux generated-proof custody. Never adopts PID files or unowned processes."""
import os
from pathlib import Path
import select
import signal
import time


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def stat_fields(directory):
    raw = (directory / 'stat').read_text().rsplit(')', 1)[1].split()
    return int(raw[1]), int(raw[19])


class Held:
    def __init__(self, pid, images, parent=None):
        self.pid = pid
        self.fd = os.pidfd_open(pid)
        self.directory = Path('/proc') / str(pid)
        try:
            require(not self.exited(), 'owned process exited before capture')
            ppid, self.birth = stat_fields(self.directory)
            require(parent is None or ppid == parent, 'owned child parent changed')
            info = (self.directory / 'exe').stat()
            key = (info.st_dev, info.st_ino)
            require(key in images, 'unexpected owned child image')
            self.image = key
            self.role = images[key]
            self.valid()
        except BaseException:
            os.close(self.fd)
            raise

    def exited(self):
        poll = select.poll()
        poll.register(self.fd, select.POLLIN)
        return bool(poll.poll(0))

    def valid(self):
        require(not self.exited(), 'owned process no longer alive')
        _, birth = stat_fields(self.directory)
        info = (self.directory / 'exe').stat()
        require(birth == self.birth and (info.st_dev, info.st_ino) == self.image
                and not self.exited(), 'owned process identity changed')

    def children(self):
        self.valid()
        result = set()
        for task in (self.directory / 'task').iterdir():
            try:
                result.update(int(pid) for pid in (task / 'children').read_text().split())
            except FileNotFoundError:
                continue
        self.valid()
        return result

    def kill(self):
        if not self.exited():
            signal.pidfd_send_signal(self.fd, signal.SIGKILL)

    def close(self):
        os.close(self.fd)


class Custody:
    def __init__(self, paths):
        self.images = {}
        for role, path in paths.items():
            info = Path(path).stat()
            self.images[(info.st_dev, info.st_ino)] = role
        self.held = {}
        self.roots = []

    def root(self, pid):
        require(pid not in self.held, 'owned process number reused within retained roster')
        handle = Held(pid, self.images)
        self.held[pid] = handle
        self.roots.append(pid)
        return handle

    def capture(self):
        todo = list(self.roots)
        seen = set()
        while todo:
            pid = todo.pop()
            if pid in seen:
                continue
            seen.add(pid)
            parent = self.held[pid]
            if parent.exited():
                continue
            for child in parent.children():
                if child not in self.held:
                    require(len(self.held) < 32, 'generated process roster overflow')
                    self.held[child] = Held(child, self.images, parent.pid)
                elif self.held[child].exited():
                    # A reaped-status pidfd can coexist with the same zombie in
                    # its parent's children list. Compare birth before treating
                    # a still-listed number as a different process.
                    try:
                        _, birth = stat_fields(Path('/proc') / str(child))
                    except FileNotFoundError:
                        continue
                    require(birth == self.held[child].birth,
                            'owned descendant number reused within retained roster')
                todo.append(child)

    def drained(self, seconds=5):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if all(handle.exited() for handle in self.held.values()):
                return True
            time.sleep(.01)
        return all(handle.exited() for handle in self.held.values())

    def kill(self):
        for handle in reversed(list(self.held.values())):
            handle.kill()

    def close(self):
        for handle in self.held.values():
            handle.close()
