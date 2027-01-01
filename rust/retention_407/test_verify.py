import copy
import io
import json
import unittest
import zipfile
import verify


class Builder:
    def verify(self, archive, archive_sha, binary_sha, target):
        verify.require(verify.digest(archive)==archive_sha and verify.digest(archive)==binary_sha)
        return archive
    verify_windows = verify


def fixture(target):
    product='a'*40; tree='b'*40; recipe='c'*40; run_id=12; attempt=2; job_id=34
    archive=b'generated-native-image'
    ext='zip' if target.startswith('win32-') else 'tar.gz'
    name=f'service-lasso-tui-0.1.0-dev.{product[:12]}-{target}.{ext}'
    receipt=dict(schema='service-lasso.tui-retention.v1',qualified=False,target=target,
        productRevision=product,productTree=tree,builderRevision=verify.BUILDER,builderTree=verify.BUILDER_TREE,
        builderScriptSha256=verify.BUILDER_SCRIPT,builderMaterialization='exact',recipeRevision=recipe,runId=run_id,runAttempt=attempt,
        jobId=job_id,archiveName=name,archiveSha256=verify.digest(archive),binarySha256=verify.digest(archive))
    out=io.BytesIO()
    with zipfile.ZipFile(out,'w') as z:
        z.writestr(name,archive);z.writestr('receipt.json',json.dumps(receipt))
    blob=out.getvalue()
    run=dict(id=run_id,run_attempt=attempt,head_sha=recipe,event='push',path='.github/workflows/native-retention-407.yml@refs/heads/feature/407-retain-native-candidates',repository=dict(full_name='service-lasso/service-lasso-tui',id=99))
    job=dict(id=job_id,run_id=run_id,run_attempt=attempt,head_sha=recipe,name='Retain native TUI / '+target,
             status='completed',conclusion='success',runner_name='hosted',labels=[verify.TARGETS[target]])
    artifact=dict(id=56,name=f'native-tui-407-{target}-attempt-{attempt}',expired=False,
                  workflow_run=dict(id=run_id,head_sha=recipe,repository_id=99),digest='sha256:'+verify.digest(blob))
    return blob,run,job,artifact,target,product,tree,recipe


class Evidence(unittest.TestCase):
    def test_all_hosts_and_metadata_refusals(self):
        for target in verify.TARGETS:
            args=fixture(target)
            self.assertEqual(verify.verify_one(*args,Builder())['target'],target)
            for index,change in [(1,lambda v:v.update(head_sha='0'*40)),
                                 (2,lambda v:v.update(conclusion='failure')),
                                 (2,lambda v:v.update(id=999)),
                                 (2,lambda v:v.update(labels=['wrong'])),
                                 (3,lambda v:v.update(digest='sha256:'+'0'*64)),
                                 (3,lambda v:v.update(expired=True))]:
                altered=list(copy.deepcopy(args));change(altered[index])
                with self.assertRaises(ValueError):verify.verify_one(*altered,Builder())
            altered=list(args);altered[0]=args[0]+b'changed'
            with self.assertRaises(ValueError):verify.verify_one(*altered,Builder())

    def test_missing_and_substituted_artifact_members_refused(self):
        args=list(fixture('linux-amd64'))
        for members in ({'receipt.json':b'{}'},{'receipt.json':b'{}','../archive':b'x'}):
            out=io.BytesIO()
            with zipfile.ZipFile(out,'w') as z:
                for name,value in members.items():z.writestr(name,value)
            args[0]=out.getvalue();args[3]['digest']='sha256:'+verify.digest(args[0])
            with self.assertRaises(ValueError):verify.verify_one(*args,Builder())

    def test_duplicate_receipt_fields_refused(self):
        with self.assertRaises(ValueError):verify.decode(b'{"runId":1,"runId":1}')


if __name__=='__main__':unittest.main()
