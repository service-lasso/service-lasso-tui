"""Real generated-process controls for the Linux keyboard proof's custody."""
import os
from pathlib import Path
import select
import subprocess
import sys
import unittest
from native_terminal_custody import Custody

@unittest.skipUnless(sys.platform=='linux' and hasattr(os,'pidfd_open'),'Linux pidfd required')
class NativeCustody(unittest.TestCase):
    def test_surviving_descendant_after_leader_exit_is_not_drained(self):
        program=('import subprocess,sys; '
                 'p=subprocess.Popen([sys.executable,"-c","import time; time.sleep(60)"]); '
                 'print("ready",flush=True); sys.stdin.buffer.read(1)')
        child=subprocess.Popen([sys.executable,'-c',program],stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        owner=Custody({'python':Path(sys.executable).resolve()})
        try:
            owner.root(child.pid)
            self.assertTrue(select.select([child.stdout],[],[],5)[0])
            self.assertEqual(child.stdout.readline(),b'ready\n')
            owner.capture()
            self.assertEqual(len(owner.held),2)
            child.stdin.close()
            self.assertEqual(child.wait(timeout=5),0)
            self.assertFalse(owner.drained(.05))
            owner.kill()
            self.assertTrue(owner.drained(5))
        finally:
            owner.kill()
            child.wait(timeout=5)
            owner.close()
            child.stdout.close()
            child.stderr.close()

if __name__=='__main__': unittest.main()
