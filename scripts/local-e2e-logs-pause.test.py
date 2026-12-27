"""Controlled diagnostic checks, not native/PTY execution evidence."""
import json
import unittest
from local_e2e_logs_pause import pause_observation

PATH = '/api/operator/v2/services/demo/logs'
def frame(row):
    return '│rail│ > ' + row + ' │\n'
def observation(sequence, status):
    return {'sequence': sequence, 'method': 'GET', 'pathname': PATH, 'statusCode': status}
def sample(a, b, c, d, before=(), after=()):
    return pause_observation(frame(a), frame(b), frame(c), frame(d), before, after, PATH, (120, 32))

class PauseDiagnosticTests(unittest.TestCase):
    def test_late_completion_is_separate_from_an_observed_new_sequence(self):
        result = sample('row', 'row', 'row', 'row', [observation(1, 200), observation(2, None)],
                        [observation(1, 200), observation(2, 200)])
        self.assertEqual(result['readsBefore']['observedSequences'], result['readsAfter']['observedSequences'])
        self.assertEqual(result['readsBefore']['successfulResponses'] + 1, result['readsAfter']['successfulResponses'])
        self.assertFalse(result['completeRequestStartTrace'])
    def test_geometry_and_actual_selected_row_changes_are_distinct(self):
        result = sample('long-row-x', 'long-row', 'same-row', 'same-row')
        self.assertTrue(result['legacySelectionChanged'])
        self.assertFalse(result['composedSelectionChanged'])
        self.assertTrue(sample('row', 'row', 'first-row', 'different-row')['composedSelectionChanged'])
    def test_new_sequence_and_private_text_are_not_hidden(self):
        sentinel = 'PRIVATE_GENERATED_LOG_CELL'
        result = sample(sentinel, sentinel, sentinel, sentinel, [observation(1, 200)],
                        [observation(1, 200), observation(2, None)])
        self.assertEqual(result['readsAfter']['observedSequences'], 2)
        self.assertNotIn(sentinel, json.dumps(result))
        self.assertEqual(len(result['legacyBefore']['sha256']), 64)

if __name__ == '__main__': unittest.main()
