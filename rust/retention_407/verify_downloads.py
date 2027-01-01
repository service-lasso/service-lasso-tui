"""Download and independently verify all six retained Actions artifacts."""
import json
import os
from pathlib import Path
import sys
from api import REPO, fetch, metadata
from build import builder_module, clean
from verify import BUILDER, BUILDER_TREE, LIMIT, TARGETS, hexstr, require, verify_one


def verify_all(builder, product, tree):
    require(hexstr(product,40) and hexstr(tree,40))
    clean(builder,BUILDER,BUILDER_TREE);module=builder_module(builder)
    run_id=int(os.environ['GITHUB_RUN_ID']);attempt=int(os.environ['GITHUB_RUN_ATTEMPT']);recipe=os.environ['GITHUB_SHA']
    require(run_id>0 and attempt>0 and hexstr(recipe,40))
    prefix=f'/repos/{REPO}/actions'
    run=metadata(f'{prefix}/runs/{run_id}')
    jobs_page=metadata(f'{prefix}/runs/{run_id}/attempts/{attempt}/jobs?per_page=100')
    artifacts_page=metadata(f'{prefix}/runs/{run_id}/artifacts?per_page=100')
    jobs, artifacts=jobs_page['jobs'], artifacts_page['artifacts']
    require(type(jobs) is list and type(artifacts) is list
            and jobs_page['total_count']==len(jobs) and artifacts_page['total_count']==len(artifacts))
    results=[]
    for target in TARGETS:
        matching_jobs=[j for j in jobs if j.get('name')=='Retain native TUI / '+target]
        name=f'native-tui-407-{target}-attempt-{attempt}'
        matching_artifacts=[a for a in artifacts if a.get('name')==name]
        require(len(matching_jobs)==1 and len(matching_artifacts)==1)
        artifact=matching_artifacts[0]
        require(type(artifact.get('id')) is int and artifact['id']>0)
        blob=fetch(f'{prefix}/artifacts/{artifact["id"]}/zip',LIMIT)
        results.append(verify_one(blob,run,matching_jobs[0],artifact,target,product,tree,recipe,module))
    clean(builder,BUILDER,BUILDER_TREE)
    return dict(qualified=False,scope='six-host-retained-tui-development-candidates',
                productRevision=product,productTree=tree,recipeRevision=recipe,
                builderRevision=BUILDER,runId=run_id,runAttempt=attempt,results=results)


if __name__=='__main__':
    try:
        require(len(sys.argv)==4)
        row=verify_all(Path(sys.argv[1]).resolve(),sys.argv[2],sys.argv[3])
        print(json.dumps(row,separators=(',',':')))
    except Exception:
        print('retained candidate verification unavailable',file=sys.stderr)
        raise SystemExit(1)
