"""Closed observations for the ordinary pause investigation; never raw log cells."""
import hashlib
import re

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
