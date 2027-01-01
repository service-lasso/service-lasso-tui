"""Validate retained development candidates against GitHub metadata and bytes."""
import hashlib
import io
import json
import re
import zipfile

BUILDER = '1f3c80d5fb8c6d6b25a133fa318b2bb15a3f46a2'
BUILDER_TREE = 'ade5b1314e1c558e40a4e6ca8e034e22f7c12f32'
BUILDER_SCRIPT = 'd9e1d67cd443e517b95cc89b750db010609cdef16b70ddcadd89a02f4ee4b87e'
TARGETS = {'linux-amd64':'ubuntu-latest','linux-arm64':'ubuntu-24.04-arm',
           'win32-amd64':'windows-latest','win32-arm64':'windows-11-arm',
           'darwin-amd64':'macos-15-intel','darwin-arm64':'macos-15'}
LIMIT = 70 * 1024 * 1024


def require(value):
    if not value: raise ValueError('retained candidate unavailable')


def digest(data): return hashlib.sha256(data).hexdigest()


def hexstr(value, size):
    return type(value) is str and re.fullmatch('[0-9a-f]{%d}' % size, value) is not None


def decode(raw):
    def unique(items):
        result = dict(items)
        require(len(result) == len(items))
        return result
    return json.loads(raw, object_pairs_hook=unique,
                      parse_constant=lambda _: (_ for _ in ()).throw(ValueError('invalid constant')))


def verify_one(blob, run, job, artifact, target, product, product_tree, recipe, builder):
    require(target in TARGETS and hexstr(product,40) and hexstr(product_tree,40) and hexstr(recipe,40))
    require(type(run) is dict and type(job) is dict and type(artifact) is dict)
    run_id, attempt = run.get('id'), run.get('run_attempt')
    require(type(run_id) is int and run_id > 0 and type(attempt) is int and attempt > 0
            and run.get('head_sha') == recipe and run.get('event') == 'push'
            and run.get('repository',{}).get('full_name') == 'service-lasso/service-lasso-tui'
            and str(run.get('path','')).split('@',1)[0] == '.github/workflows/native-retention-407.yml')
    require(type(job.get('id')) is int and job['id'] > 0 and job.get('run_id') == run_id
            and job.get('run_attempt') == attempt and job.get('head_sha') == recipe
            and job.get('name') == 'Retain native TUI / ' + target
            and job.get('status') == 'completed' and job.get('conclusion') == 'success'
            and type(job.get('runner_name')) is str and bool(job['runner_name'])
            and type(job.get('labels')) is list and TARGETS[target] in job['labels'])
    artifact_name = f'native-tui-407-{target}-attempt-{attempt}'
    require(artifact.get('name') == artifact_name and artifact.get('expired') is False
            and type(artifact.get('id')) is int and artifact['id'] > 0
            and artifact.get('workflow_run',{}).get('id') == run_id
            and artifact.get('workflow_run',{}).get('head_sha') == recipe
            and artifact.get('workflow_run',{}).get('repository_id') == run.get('repository',{}).get('id')
            and type(blob) is bytes and 0 < len(blob) <= LIMIT
            and artifact.get('digest') == 'sha256:' + digest(blob))
    with zipfile.ZipFile(io.BytesIO(blob)) as wrapper:
        entries = wrapper.infolist()
        require(len(entries) == 2 and len({e.filename for e in entries}) == 2)
        require(all(not e.is_dir() and '/' not in e.filename and '\\' not in e.filename
                    and not (e.external_attr >> 16) & 0o170000 == 0o120000
                    and 0 < e.file_size <= LIMIT for e in entries))
        receipt_info = next((e for e in entries if e.filename == 'receipt.json'),None)
        require(receipt_info is not None and receipt_info.file_size <= 16384)
        receipt = decode(wrapper.read(receipt_info))
        fields = {'schema','qualified','target','productRevision','productTree','builderRevision','builderTree',
                  'builderScriptSha256','builderMaterialization','recipeRevision','runId','runAttempt','jobId','archiveName','archiveSha256','binarySha256'}
        require(type(receipt) is dict and set(receipt) == fields and receipt['schema'] == 'service-lasso.tui-retention.v1'
                and receipt['qualified'] is False and receipt['target'] == target
                and receipt['productRevision'] == product and receipt['productTree'] == product_tree
                and receipt['builderRevision'] == BUILDER and receipt['builderTree'] == BUILDER_TREE
                and receipt['builderScriptSha256'] == BUILDER_SCRIPT
                and receipt['builderMaterialization'] in ('exact','crlf-only') and receipt['recipeRevision'] == recipe
                and type(receipt['runId']) is int and receipt['runId'] == run_id
                and type(receipt['runAttempt']) is int and receipt['runAttempt'] == attempt
                and type(receipt['jobId']) is int and receipt['jobId'] == job['id']
                and hexstr(receipt['archiveSha256'],64) and hexstr(receipt['binarySha256'],64))
        version = '0.1.0-dev.' + product[:12]
        ext = 'zip' if target.startswith('win32-') else 'tar.gz'
        name = f'service-lasso-tui-{version}-{target}.{ext}'
        require(receipt['archiveName'] == name and {e.filename for e in entries} == {'receipt.json',name})
        archive = wrapper.read(name)
    require(digest(archive) == receipt['archiveSha256'])
    fn = builder.verify_windows if target.startswith('win32-') else builder.verify
    binary = fn(archive, receipt['archiveSha256'], receipt['binarySha256'], target)
    require(digest(binary) == receipt['binarySha256'])
    return {'target':target,'productRevision':product,'archiveSha256':receipt['archiveSha256'],
            'binarySha256':receipt['binarySha256'],'jobId':job['id'],'artifactId':artifact['id']}
