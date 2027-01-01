"""Bind a completed candidate to its producing job and retain only closed files."""
import json
import os
from pathlib import Path
import sys
from api import REPO, metadata
from build import builder_module, clean
from verify import BUILDER, BUILDER_TREE, BUILDER_SCRIPT, TARGETS, digest, hexstr, require


def finalize(product,builder,raw,out,target,revision,tree):
    require(target in TARGETS and hexstr(revision,40) and hexstr(tree,40))
    clean(product,revision,tree);clean(builder,BUILDER,BUILDER_TREE)
    module=builder_module(builder)
    original=json.loads((raw/'receipt.json').read_bytes())
    require(type(original) is dict and set(original)=={'classification','target','revision','version','sha256','binarySha256','path','members'}
            and original['classification']=='development-only' and original['target']==target
            and original['revision']==revision and original['version']==module.identity(revision)
            and hexstr(original['sha256'],64) and hexstr(original['binarySha256'],64))
    version=module.identity(revision);ext='zip' if target.startswith('win32-') else 'tar.gz'
    name=f'service-lasso-tui-{version}-{target}.{ext}'
    source=Path(original['path'])
    require(source == raw/name and source.is_file() and not source.is_symlink()
            and original['members']==['service-lasso-tui'+('.exe' if target.startswith('win32-') else '')])
    blob=source.read_bytes();fn=module.verify_windows if target.startswith('win32-') else module.verify
    binary=fn(blob,original['sha256'],original['binarySha256'],target)
    require(digest(blob)==original['sha256'] and digest(binary)==original['binarySha256'])
    run_id=int(os.environ['GITHUB_RUN_ID']);attempt=int(os.environ['GITHUB_RUN_ATTEMPT'])
    recipe=os.environ['GITHUB_SHA'];require(run_id>0 and attempt>0 and hexstr(recipe,40))
    jobs=metadata(f'/repos/{REPO}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100')['jobs']
    matches=[j for j in jobs if j.get('name')=='Retain native TUI / '+target]
    require(len(matches)==1);job=matches[0]
    require(type(job.get('id')) is int and job['id']>0 and job.get('run_id')==run_id
            and job.get('run_attempt')==attempt and job.get('head_sha')==recipe
            and job.get('status')=='in_progress' and TARGETS[target] in job.get('labels',[])
            and type(job.get('runner_name')) is str and bool(job['runner_name']))
    require(out.is_absolute() and not out.exists() and not out.is_symlink())
    out.mkdir(mode=0o700)
    with (out/name).open('xb') as stream: stream.write(blob)
    receipt=dict(schema='service-lasso.tui-retention.v1',qualified=False,target=target,
                 productRevision=revision,productTree=tree,builderRevision=BUILDER,builderTree=BUILDER_TREE,
                 builderScriptSha256=BUILDER_SCRIPT,builderMaterialization=module.RETENTION_MATERIALIZATION,recipeRevision=recipe,runId=run_id,runAttempt=attempt,
                 jobId=job['id'],archiveName=name,archiveSha256=original['sha256'],binarySha256=original['binarySha256'])
    with (out/'receipt.json').open('x',encoding='utf-8',newline='\n') as stream:
        json.dump(receipt,stream,separators=(',',':'));stream.write('\n');stream.flush();os.fsync(stream.fileno())
    require(digest((out/name).read_bytes())==receipt['archiveSha256'])
    clean(product,revision,tree);clean(builder,BUILDER,BUILDER_TREE)


if __name__=='__main__':
    try:
        require(len(sys.argv)==8)
        product,builder,raw,out=(Path(p).resolve() for p in sys.argv[1:5])
        finalize(product,builder,raw,out,*sys.argv[5:])
    except Exception:
        print('development receipt unavailable',file=sys.stderr)
        raise SystemExit(1)
