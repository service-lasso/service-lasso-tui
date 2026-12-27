"""Closed observations for the ordinary pause investigation; never raw log cells."""
import hashlib
import re
import os
import stat

SELECTED_ROW = re.compile(r'(?m)^│[^│]*│\s*> ([^\n]*?)\s*│\s*$')


def selected_row(frame):
    rows = SELECTED_ROW.findall(frame)
    return rows[-1] if rows else None


def row_observation(frame):
    row = selected_row(frame)
    return {'present': row is not None,
            'sha256': hashlib.sha256(row.encode('utf-8')).hexdigest() if row is not None else None,
            'bytes': len(row.encode('utf-8')) if row is not None else 0}


def read_observation(rows, pathname):
    selected = [row for row in rows if isinstance(row, dict)
                and row.get('method') == 'GET' and row.get('pathname') == pathname]
    sequences = {row['sequence'] for row in selected
                 if type(row.get('sequence')) is int and row['sequence'] > 0}
    return {'observedSequences': len(sequences),
            'successfulResponses': sum(row.get('statusCode') == 200 for row in selected),
            'unfinishedPublishedRows': sum(row.get('statusCode') is None for row in selected)}


def pause_observation(stable, later, composed_stable, composed_later, before, after, pathname, viewport):
    return {'schemaVersion': 1, 'kind': 'completed-response-snapshot-diagnostic',
            'columns': viewport[0], 'rows': viewport[1],
            'legacyBefore': row_observation(stable), 'legacyAfter': row_observation(later),
            'composedBefore': row_observation(composed_stable), 'composedAfter': row_observation(composed_later),
            'legacySelectionChanged': selected_row(stable) != selected_row(later),
            'composedSelectionChanged': selected_row(composed_stable) != selected_row(composed_later),
            'readsBefore': read_observation(before, pathname), 'readsAfter': read_observation(after, pathname),
            # Existing Core files are written on response finish. This record
            # must not pretend they are a complete request-start trace.
            'completeRequestStartTrace': False}


def paused_frame_row(frame, markers):
    """Admit only the current composed screen, never a resized output delta."""
    if not all(marker in frame for marker in markers):
        return None
    return selected_row(frame)


def unchanged_pause(before_row, after_row, before_reads, after_reads):
    # Missing selection and every additional completed read remain failures.
    return (before_row is not None and after_row == before_row
            and before_reads == after_reads)


def read_pinned_capture(path, expected_sha):
    """Read one regular, single-link fixture with a real allocation bound."""
    limit = 8 * 1024 * 1024
    if not re.fullmatch('[a-f0-9]{64}', expected_sha):
        raise ValueError('pinned actual PTY capture required')
    before = path.lstat()
    if not stat.S_ISREG(before.st_mode) or before.st_nlink != 1 or before.st_size > limit:
        raise ValueError('bounded regular actual PTY capture required')
    def identity(value):
        return (value.st_dev, value.st_ino, value.st_size, value.st_mtime_ns,
                value.st_ctime_ns, value.st_nlink, value.st_mode)
    descriptor = os.open(path, os.O_RDONLY | getattr(os, 'O_BINARY', 0)
                         | getattr(os, 'O_NOFOLLOW', 0) | getattr(os, 'O_NONBLOCK', 0))
    with os.fdopen(descriptor, 'rb') as file:
        if identity(os.fstat(file.fileno())) != identity(before):
            raise ValueError('actual PTY capture identity changed')
        raw = file.read(limit + 1)
        if len(raw) > limit or identity(os.fstat(file.fileno())) != identity(before):
            raise ValueError('actual PTY capture changed or exceeded bound')
        if identity(path.lstat()) != identity(before):
            raise ValueError('actual PTY capture named identity changed')
    if hashlib.sha256(raw).hexdigest() != expected_sha:
        raise ValueError('actual PTY capture digest changed')
    return raw
