"""Controlled seed diagnostics, not Windows/real-runtime acceptance."""
import json
import unittest
import urllib.error
from local_e2e_config_seed import seed_config_history

PRIVATE = 'PRIVATE_URL_TOKEN_CONTENT_BODY'


class SeedTests(unittest.TestCase):
    def run_seed(self, failure_index=None, error=None, values=None):
        self.calls, self.checks = [], []
        results = values or [{'content': json.dumps({'description': PRIVATE})},
                             {'serviceId': 'operator-e2e', 'hash': PRIVATE},
                             {'data': {'revisions': [{'reason': 'seed config history', 'revisionId': PRIVATE}]}}]
        def request(path, method='GET', body=None):
            self.calls.append((path, method, body))
            if len(self.calls) == failure_index:
                raise error
            return results[len(self.calls) - 1]
        return seed_config_history(request, self.checks)

    def test_http_failures_keep_identity_and_stop_without_retry(self):
        for index, step in [(1, 'config-read'), (2, 'config-save'), (3, 'backups-read')]:
            error = urllib.error.HTTPError(PRIVATE, 403, PRIVATE, {}, None)
            with self.subTest(index=index), self.assertRaises(urllib.error.HTTPError) as raised:
                self.run_seed(index, error)
            self.assertIs(raised.exception, error)
            self.assertEqual(len(self.calls), index)
            self.assertEqual(self.checks[0]['steps'][-1], {
                'step': step, 'outcome': 'failed', 'method': 'PUT' if index == 2 else 'GET',
                'category': 'http-error', 'statusCode': 403})
            self.assertNotIn(PRIVATE, json.dumps(self.checks))
            error.close()

    def test_transport_timeout_json_and_other_errors_are_closed(self):
        for error, category in [(urllib.error.URLError(PRIVATE), 'transport-error'),
                                (TimeoutError(PRIVATE), 'timeout'),
                                (json.JSONDecodeError(PRIVATE, PRIVATE, 0), 'invalid-json'),
                                (RuntimeError(PRIVATE), 'operation-error')]:
            with self.subTest(category=category), self.assertRaises(type(error)) as raised:
                self.run_seed(1, error)
            self.assertIs(raised.exception, error)
            self.assertEqual(self.checks[0]['steps'][-1]['category'], category)
            self.assertNotIn(PRIVATE, json.dumps(self.checks))

    def test_success_preserves_payload_and_single_mutation(self):
        content, backups, revision = self.run_seed()
        self.assertEqual(revision, PRIVATE)
        self.assertEqual(json.loads(content), {'description': PRIVATE})
        self.assertEqual([call[1] for call in self.calls], ['GET', 'PUT', 'GET'])
        self.assertEqual(self.calls[1][2], {'actor': 'config-history-e2e', 'reason': 'seed config history',
            'content': json.dumps({'description': 'Operator E2E changed for config history'}, indent=2) + '\n'})
        self.assertTrue(all(row['outcome'] == 'passed' for row in self.checks[0]['steps']))
        self.assertNotIn(PRIVATE, json.dumps(self.checks))

    def test_original_acceptance_and_shape_errors_remain(self):
        for values, step, exception in [([{}, {}, {}], 'content-extract', KeyError),
                ([{'content': '[]'}, {}, {}], 'manifest-update', TypeError),
                ([{'content': '{}'}, {}, {}], 'save-acceptance', RuntimeError),
                ([{'content': '{}'}, {'serviceId': 'operator-e2e', 'hash': 'x'}, {'data': {'revisions': []}}],
                 'backup-select', RuntimeError)]:
            with self.subTest(step=step), self.assertRaises(exception):
                self.run_seed(values=values)
            self.assertEqual(self.checks[0]['steps'][-1]['step'], step)


if __name__ == '__main__':
    unittest.main()
