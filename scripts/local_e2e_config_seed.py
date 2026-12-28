"""Closed observations for the existing ordinary config-history seed."""
import json
import urllib.error


def seed_config_history(request_json, checks):
    observation = {'journey': 'config-history-seed', 'steps': []}
    checks.append(observation)

    def step(name, operation, method=None):
        row = {'step': name, 'outcome': 'started'}
        if method is not None:
            row['method'] = method
        observation['steps'].append(row)
        try:
            result = operation()
        except Exception as error:
            row['outcome'] = 'failed'
            if isinstance(error, urllib.error.HTTPError):
                row['category'] = 'http-error'
                if type(error.code) is int and 100 <= error.code <= 599:
                    row['statusCode'] = error.code
            elif isinstance(error, TimeoutError):
                row['category'] = 'timeout'
            elif isinstance(error, urllib.error.URLError):
                row['category'] = 'transport-error'
            elif isinstance(error, json.JSONDecodeError):
                row['category'] = 'invalid-json'
            elif isinstance(error, (KeyError, TypeError, AttributeError)):
                row['category'] = 'invalid-shape'
            else:
                row['category'] = 'operation-error'
            raise
        row['outcome'] = 'passed'
        return result

    original_document = step('config-read', lambda: request_json('/api/services/operator-e2e/config'), 'GET')
    original_content = step('content-extract', lambda: original_document['content'])
    changed_manifest = step('content-parse', lambda: json.loads(original_content))

    def change_manifest():
        changed_manifest['description'] = 'Operator E2E changed for config history'
    step('manifest-update', change_manifest)
    changed_content = step('content-serialize', lambda: json.dumps(changed_manifest, indent=2) + '\n')
    seeded = step('config-save', lambda: request_json('/api/services/operator-e2e/config', method='PUT',
                  body={'content': changed_content, 'actor': 'config-history-e2e',
                        'reason': 'seed config history'}), 'PUT')

    def validate_save():
        if not isinstance(seeded, dict) or seeded.get('serviceId') != 'operator-e2e' or not seeded.get('hash'):
            raise RuntimeError('config history fixture save was not accepted')
    step('save-acceptance', validate_save)
    backups_document = step('backups-read', lambda: request_json(
        '/api/operator/v2/services/operator-e2e/config/backups'), 'GET')
    backups_before_restore = step('backups-extract', lambda: backups_document['data'])

    def select_backup():
        backup = next((row for row in backups_before_restore['revisions']
                       if row.get('reason') == 'seed config history'), None)
        if backup is None:
            raise RuntimeError('seeded config history backup missing from a fresh GET')
        return backup
    backup = step('backup-select', select_backup)
    revision_id = step('revision-extract', lambda: backup['revisionId'])
    return original_content, backups_before_restore, revision_id
