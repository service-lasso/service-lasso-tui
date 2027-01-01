"""Invoke the pinned builder on the separately checked-out product source."""
import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys

from verify import BUILDER, BUILDER_TREE, BUILDER_SCRIPT, TARGETS, require


def git(root, *args):
    env={k:v for k,v in os.environ.items() if k not in ('GH_TOKEN','GITHUB_TOKEN')}
    return subprocess.check_output(['git','-C',str(root),*args],text=True,env=env).strip()


def clean(root, revision, tree):
    require(git(root,'rev-parse','HEAD') == revision and git(root,'rev-parse','HEAD^{tree}') == tree
            and not git(root,'status','--porcelain','--untracked-files=all'))


def materialization(tracked, disk):
    require(hashlib.sha256(tracked).hexdigest()==BUILDER_SCRIPT)
    if disk == tracked: return 'exact'
    require(b'\r' not in tracked and disk == tracked.replace(b'\n',b'\r\n'))
    return 'crlf-only'


def builder_module(root):
    script=root/'rust/packaging/native_archive.py'
    env={k:v for k,v in os.environ.items() if k not in ('GH_TOKEN','GITHUB_TOKEN')}
    tracked=subprocess.check_output(['git','-C',str(root),'show','HEAD:rust/packaging/native_archive.py'],env=env)
    observed=materialization(tracked,script.read_bytes())
    spec=importlib.util.spec_from_file_location('pinned_native_archive',script)
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    module.RETENTION_MATERIALIZATION=observed
    return module


def mac_native():
    # Apple documents ENOENT as native on systems without the translation key.
    import ctypes
    import errno
    library=ctypes.CDLL(None,use_errno=True)
    library.sysctlbyname.argtypes=[ctypes.c_char_p,ctypes.c_void_p,ctypes.POINTER(ctypes.c_size_t),ctypes.c_void_p,ctypes.c_size_t]
    value=ctypes.c_int();size=ctypes.c_size_t(ctypes.sizeof(value))
    result=library.sysctlbyname(b'sysctl.proc_translated',ctypes.byref(value),ctypes.byref(size),None,0)
    if result != 0:
        return ctypes.get_errno()==errno.ENOENT
    return size.value==ctypes.sizeof(value) and value.value==0


def native_host(module, target):
    require(module.host()==target)
    if target.startswith('darwin-'):
        # A native universal Python is valid; builder checks the resulting thin image.
        require(mac_native())
    else:
        module.image(Path(sys.executable).read_bytes(),target)
    if target.startswith('win32-'):
        import ctypes
        from ctypes import wintypes
        kernel=ctypes.WinDLL('kernel32',use_last_error=True)
        kernel.GetCurrentProcess.restype=wintypes.HANDLE
        kernel.IsWow64Process2.argtypes=[wintypes.HANDLE,ctypes.POINTER(wintypes.USHORT),ctypes.POINTER(wintypes.USHORT)]
        process,native=wintypes.USHORT(),wintypes.USHORT()
        require(bool(kernel.IsWow64Process2(kernel.GetCurrentProcess(),ctypes.byref(process),ctypes.byref(native)))
                and process.value==0 and native.value==({'win32-amd64':0x8664,'win32-arm64':0xaa64}[target]))


def run(product,builder,out,target_dir,target,revision,tree):
    require(target in TARGETS and product.is_dir() and builder.is_dir() and product != builder
            and not product.is_relative_to(builder) and not builder.is_relative_to(product)
            and out.is_absolute() and target_dir.is_absolute() and not out.exists() and not target_dir.exists()
            and not out.is_relative_to(product) and not target_dir.is_relative_to(product)
            and not out.is_relative_to(builder) and not target_dir.is_relative_to(builder))
    clean(product,revision,tree);clean(builder,BUILDER,BUILDER_TREE)
    module=builder_module(builder)
    native_host(module,target)
    subprocess.run([sys.executable,'-B',str(builder/'rust/packaging/test_windows_image.py')],check=True,timeout=60)
    if target=='linux-amd64':
        subprocess.run([sys.executable,'-B',str(builder/'rust/packaging/test_native_archive.py')],check=True,timeout=60)
    os.environ['CARGO_TARGET_DIR']=str(target_dir);os.environ['CARGO_BUILD_BUILD_DIR']=str(target_dir)
    module.ROOT=product
    with contextlib.redirect_stdout(io.StringIO()):module.build(out,target_dir,target)
    row=json.loads((out/'receipt.json').read_bytes())
    expected={'classification','target','revision','version','sha256','binarySha256','path','members'}
    require(type(row) is dict and set(row)==expected and row['classification']=='development-only'
            and row['target']==target and row['revision']==revision and row['version']==module.identity(revision))
    path=Path(row['path'])
    require(path.parent==out and path.is_file() and not path.is_symlink())
    blob=path.read_bytes();fn=module.verify_windows if target.startswith('win32-') else module.verify
    binary=fn(blob,row['sha256'],row['binarySha256'],target)
    # Preserve both the product's current PTY checks and the pinned builder's
    # PTY checks, whose source differs on this product revision.
    if target.startswith('linux-'):
        module.ROOT=builder;module.exercise(binary,module.identity(revision),revision)
    clean(product,revision,tree);clean(builder,BUILDER,BUILDER_TREE)
    return row


if __name__=='__main__':
    try:
        require(len(sys.argv)==8)
        product,builder,out,target_dir=(Path(p).resolve() for p in sys.argv[1:5])
        run(product,builder,out,target_dir,*sys.argv[5:])
    except Exception:
        print('development candidate unavailable',file=sys.stderr)
        raise SystemExit(1)
