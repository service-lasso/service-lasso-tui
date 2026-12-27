"""Real generated-process controls for the Linux keyboard proof's custody."""
import os
from pathlib import Path
import select
import subprocess
import sys
import unittest
from unittest import mock
import native_terminal_custody as native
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
            original = owner.root(child.pid)
            with self.assertRaisesRegex(RuntimeError, 'number reused'):
                owner.root(child.pid)
            original.valid()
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

    def test_held_exited_child_still_listed_as_zombie_is_not_pid_reuse(self):
        program=('import subprocess,sys,time; '
                 'p=subprocess.Popen([sys.executable,"-c","import sys; sys.stdin.buffer.read(1)"],stdin=subprocess.PIPE); '
                 'print("ready",flush=True); sys.stdin.buffer.read(1); p.stdin.close(); '
                 'time.sleep(.1); print("ended",flush=True); sys.stdin.buffer.read(1); p.wait()')
        child=subprocess.Popen([sys.executable,'-c',program],stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        owner=Custody({'python':Path(sys.executable).resolve()})
        try:
            owner.root(child.pid)
            self.assertTrue(select.select([child.stdout],[],[],5)[0])
            self.assertEqual(child.stdout.readline(),b'ready\n')
            owner.capture()
            self.assertEqual(len(owner.held),2)
            descendant=next(h for pid,h in owner.held.items() if pid!=child.pid)
            child.stdin.write(b'x'); child.stdin.flush()
            self.assertTrue(select.select([child.stdout],[],[],5)[0])
            self.assertEqual(child.stdout.readline(),b'ended\n')
            self.assertTrue(descendant.exited())
            owner.capture()
            self.assertFalse(owner.drained(.01))
            child.stdin.close()
            self.assertEqual(child.wait(timeout=5),0)
            self.assertTrue(owner.drained(5))
        finally:
            owner.kill()
            child.wait(timeout=5)
            owner.close()
            child.stdout.close(); child.stderr.close()

    def test_exit_between_birth_and_exe_observations_requires_original_pidfd(self):
        child=subprocess.Popen([sys.executable,'-c','import sys; print("ready",flush=True); sys.stdin.buffer.read(1)'],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        owner=Custody({'python':Path(sys.executable).resolve()})
        try:
            held=owner.root(child.pid)
            self.assertTrue(select.select([child.stdout],[],[],5)[0])
            self.assertEqual(child.stdout.readline(),b'ready\n')
            original=native.stat_fields
            def exit_after_birth(directory):
                observed=original(directory)
                child.stdin.close()
                self.assertEqual(child.wait(timeout=5),0)
                return observed
            with mock.patch.object(native,'stat_fields',side_effect=exit_after_birth):
                self.assertEqual(held.children(),set())
            self.assertTrue(held.exited())
            self.assertTrue(owner.drained(.01))
        finally:
            owner.kill(); child.wait(timeout=5); owner.close()
            child.stdout.close(); child.stderr.close()

    def test_missing_proc_observation_for_live_held_process_still_fails(self):
        child=subprocess.Popen([sys.executable,'-c','import sys; print("ready",flush=True); sys.stdin.buffer.read(1)'],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        owner=Custody({'python':Path(sys.executable).resolve()})
        try:
            held=owner.root(child.pid)
            self.assertTrue(select.select([child.stdout],[],[],5)[0])
            self.assertEqual(child.stdout.readline(),b'ready\n')
            with mock.patch.object(native,'stat_fields',side_effect=FileNotFoundError):
                with self.assertRaises(FileNotFoundError): held.children()
            self.assertFalse(held.exited())
            held.valid()
            child.stdin.close()
            self.assertEqual(child.wait(timeout=5),0)
        finally:
            owner.kill(); child.wait(timeout=5); owner.close()
            child.stdout.close(); child.stderr.close()

    def test_invalid_pidfd_does_not_count_as_exit(self):
        child=subprocess.Popen([sys.executable,'-c','import sys; print("ready",flush=True); sys.stdin.buffer.read(1)'],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        owner=Custody({'python':Path(sys.executable).resolve()})
        try:
            held=owner.root(child.pid)
            self.assertTrue(select.select([child.stdout],[],[],5)[0])
            self.assertEqual(child.stdout.readline(),b'ready\n')
            original=held.fd
            invalid=os.dup(original)
            os.close(invalid)
            held.fd=invalid
            try:
                with self.assertRaisesRegex(RuntimeError,'pidfd observation failed'): held.exited()
            finally:
                held.fd=original
            held.valid()
            child.stdin.close()
            self.assertEqual(child.wait(timeout=5),0)
        finally:
            owner.kill(); child.wait(timeout=5); owner.close()
            child.stdout.close(); child.stderr.close()

if __name__=='__main__': unittest.main()
