"""Read-only bounded GitHub Actions metadata and artifact downloads."""
import json
import os
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

API='https://api.github.com'
REPO='service-lasso/service-lasso-tui'


class Redirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if urlsplit(newurl).scheme != 'https': raise ValueError('redirect unavailable')
        redirected=super().redirect_request(req,fp,code,msg,headers,newurl)
        if redirected and urlsplit(newurl).netloc != urlsplit(req.full_url).netloc:
            redirected.remove_header('Authorization')
        return redirected


def fetch(path,limit):
    if not path.startswith('/repos/'+REPO+'/actions/') or '\n' in path or '\r' in path:
        raise ValueError('request unavailable')
    token=os.environ.get('GH_TOKEN','')
    if not token: raise ValueError('authentication unavailable')
    req=Request(API+path,headers={'Authorization':'Bearer '+token,'Accept':'application/vnd.github+json',
                                 'User-Agent':'tui-development-retention'})
    with build_opener(Redirect()).open(req,timeout=60) as response:
        data=response.read(limit+1)
    if not 0 < len(data) <= limit: raise ValueError('response unavailable')
    return data


def metadata(path): return json.loads(fetch(path,2*1024*1024))
