"""Closed diagnostic controls; no native execution is claimed."""
import unittest
from unittest.mock import patch
import windows_native_workspace as workspace


class FailureProjection(unittest.TestCase):
    def test_only_closed_categories_survive(self):
        name = workspace.SELECTED['lasso_core'][0]
        class Result:
            returncode = 1
            stdout = (f'test {name} ... FAILED\n---- {name} stdout ----\nTUI_PRIVATE_REFUSAL=owner-mismatch\n'
                      'TUI_PRIVATE_OBJECT=existing-open\npanicked at PRIVATE_PATH/windows_driver.rs:69:7:\n'
                      'called `Result::unwrap()` on an `Err` value').encode()
            stderr = b'error[E0123]: PRIVATE_DETAIL_MUST_NOT_APPEAR'
        with patch.object(workspace.subprocess, 'run', return_value=Result()):
            with self.assertRaises(ValueError):
                workspace.checked(['cargo', '--no-run'])
        result = workspace.LAST
        self.assertEqual(result['stage'], 'compile')
        self.assertEqual(result['compilerCodes'], ['E0123'])
        self.assertEqual(result['failedSelected'], [name])
        self.assertEqual(result['privateRefusals'], ['owner-mismatch'])
        self.assertEqual(result['privateObjects'], ['existing-open'])
        self.assertEqual(result['failureDetails'], [dict(test=name, refusals=['owner-mismatch'], objects=['existing-open'],
                                                       panicKind='unwrap-error', locations=[dict(file='windows_driver.rs', line=69)])])
        self.assertNotIn('PRIVATE_PATH', str(result))
        self.assertNotIn('PRIVATE_DETAIL', str(result))


if __name__ == '__main__':
    unittest.main()
