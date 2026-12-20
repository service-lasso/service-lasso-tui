#!/usr/bin/env python3
"""Conditional header assertions; no external Core or user service access."""
import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location('terminal_probe', pathlib.Path(__file__).with_name('local-e2e-pty.py'))
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


class InboxBadgeTests(unittest.TestCase):
    def page(self, rows=None, cursor=None, truncated=False):
        return dict(snapshotId='test', rows=rows or [], nextCursor=cursor, truncated=truncated)

    def test_empty_header_has_no_badge(self):
        expected = probe.inbox_badge(self.page())
        self.assertIsNone(expected)
        self.assertTrue(probe.inbox_badge_observed(b'Stack > Services  live', expected))
        self.assertFalse(probe.inbox_badge_observed(b'0 unread', expected))
        self.assertFalse(probe.inbox_badge_observed(b'1 unread', expected))

    def test_only_visible_unread_rows_count(self):
        rows = [dict(status='unread', visibility='visible'), dict(status='read', visibility='visible'), dict(status='unread', visibility='hidden')]
        expected = probe.inbox_badge(self.page(rows))
        self.assertEqual(expected, b'1 unread')
        self.assertTrue(probe.inbox_badge_observed(b'\x1b[33m1 unread\x1b[0m', expected))
        self.assertFalse(probe.inbox_badge_observed(b'11 unread', expected))
        self.assertFalse(probe.inbox_badge_observed(b'1+ unread', expected))
        self.assertFalse(probe.inbox_badge_observed(b'live', expected))

    def test_partial_page_keeps_lower_bound(self):
        rows = [dict(status='unread', visibility='visible')]
        for page in [self.page(rows, cursor='next'), self.page(rows, truncated=True)]:
            self.assertEqual(probe.inbox_badge(page), b'1+ unread')
            self.assertFalse(probe.inbox_badge_observed(b'1 unread', probe.inbox_badge(page)))
        self.assertIsNone(probe.inbox_badge(self.page(cursor='next')))

    def test_invalid_or_unavailable_projection_is_not_empty(self):
        for page in [None, {}, dict(error='unavailable'), self.page([{}]), self.page(cursor=3), dict(self.page(), truncated='false')]:
            with self.assertRaises(ValueError):
                probe.inbox_badge(page)


if __name__ == '__main__':
    unittest.main()
