/** Exercise the Rust client against an isolated, actual Core server.
 * Usage: node rust/tests/catalog_core.mjs /absolute/path/to/built/Core
 * Requires that Core checkout's dist/ and tests/helpers/ be present. All services,
 * registry state and catalog archive downloads remain in a disposable workspace.
 */
import { createHash } from "node:crypto";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdir, writeFile, readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const core = path.resolve(process.argv[2] ?? "");
if (process.argv.length !== 3) throw new Error("Pass an explicit built Core checkout");
const { catalogFixture } = await import(pathToFileURL(path.join(core, "tests/helpers/operator-v2-catalog-fixture.mjs")));
const { startApiServer } = await import(pathToFileURL(path.join(core, "dist/server/index.js")));
const { ZipArchive } = await import(pathToFileURL(path.join(core,"tests/helpers/zip-fixture.mjs")));
const originalHome = process.env.HOME;
const fixture = await catalogFixture();
process.env.SERVICE_LASSO_INSTANCE_REGISTRY_PATH = path.join(fixture.root, "instances.json");
process.env.SERVICE_LASSO_HOST_PORT_REGISTRY_PATH = path.join(fixture.root, "ports.json");
process.env.HOME = fixture.root;
const repo = "service-lasso/lasso-node", tag = "v1.0.0", commit = "b".repeat(40);
const manifest = {
  id: "register-route-service", name: "Register route service",
  description: "Isolated Rust Core registration proof.", executable: process.execPath,
  args: ["runtime/register-route-service.mjs"], healthcheck: { type: "process" },
  artifact: { kind: "archive", source: { type: "github-release", repo, tag }, platforms: {
    win32: { assetName: "register-route.zip", archiveType: "zip", command: "register-route.exe",
      checksum: { algorithm: "sha256", value: "a".repeat(64) } },
  } },
};
const digest = createHash("sha256").update(JSON.stringify(manifest)).digest("hex");
const originalFetch = globalThis.fetch;
// Local fixture responses stand in for external release metadata only. Operator
// requests and all guarded behavior execute in the actual Core HTTP server.
globalThis.fetch = async (input, init) => {
  const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
  if (url === `https://api.github.com/repos/${repo}/git/ref/tags/${tag}`)
    return new Response(JSON.stringify({ object: { type: "commit", sha: commit } }), { status: 200 });
  if (url === `https://api.github.com/repos/${repo}/releases/tags/${tag}`)
    return new Response(JSON.stringify({ tag_name: tag, assets: [{ name: "service.json",
      browser_download_url: `https://github.com/${repo}/releases/download/${tag}/service.json` }] }), { status: 200 });
  if (url === `https://github.com/${repo}/releases/download/${tag}/service.json`)
    return new Response(JSON.stringify(manifest), { status: 200 });
  return originalFetch(input, init);
};
async function run(command, args, env) {
  await new Promise((resolve, reject) => {
    const child = spawn(command, args, { env, stdio: "inherit" });
    child.on("error", reject);
    child.on("exit", code => code === 0 ? resolve() : reject(new Error(`Probe exit ${code}`)));
  });
}
const target = process.env.LASSO_CORE_PROBE_TARGET ?? path.join(fixture.root, "target");
const env = { PATH: process.env.PATH, HOME: fixture.root, CARGO_HOME: process.env.CARGO_HOME ?? path.join(originalHome, ".cargo"), RUSTUP_HOME: process.env.RUSTUP_HOME ?? path.join(originalHome, ".rustup"), CARGO_TARGET_DIR: target };
let runtime, releases;
try {
  const distDigest = createHash("sha256");
  const dist = path.join(core, "dist");
  for (const relative of (await readdir(dist, { recursive: true })).sort()) {
    if (!relative.endsWith(".js")) continue;
    distDigest.update(relative).update("\0").update(await readFile(path.join(dist, relative)));
  }
  console.log(`Core dist JavaScript SHA256 ${distDigest.digest("hex")}`);
  const zip=new ZipArchive();zip.addFile("runtime/update-fixture.mjs",Buffer.from('console.log("isolated update fixture");\n'));
  const archive=zip.toBuffer(), archiveDigest=createHash("sha256").update(archive).digest("hex");
  let downloadCount=0;
  releases=createServer((req,res)=>{
    if(req.url==="/repos/service-lasso/update-fixture/releases/latest") {
      res.setHeader("content-type","application/json");res.end(JSON.stringify({tag_name:"new",name:"new",html_url:"https://example.invalid/new",published_at:"2026-01-01T00:00:00Z",assets:[{name:"update.zip",browser_download_url:`http://127.0.0.1:${releases.address().port}/update.zip`,digest:`sha256:${archiveDigest}`}]}));
    }else if(req.url==="/update.zip"){downloadCount++;res.end(archive);}else{res.writeHead(404);res.end();}
  });
  await new Promise(resolve=>releases.listen(0,"127.0.0.1",resolve));
  const updateRoot=path.join(fixture.context.servicesRoot,"update-fixture");await mkdir(path.join(updateRoot,".state"),{recursive:true});
  await writeFile(path.join(updateRoot,"service.json"),JSON.stringify({id:"update-fixture",name:"Update fixture",description:"Isolated Rust update proof",version:"old",artifact:{kind:"archive",source:{type:"github-release",repo:"service-lasso/update-fixture",tag:"old",api_base_url:`http://127.0.0.1:${releases.address().port}`},platforms:{default:{assetName:"update.zip",archiveType:"zip",command:"node",args:["runtime/update-fixture.mjs"]}}},updates:{mode:"install",track:"latest",runningService:"require-stopped",installWindow:{start:"00:00",end:"00:00",timezone:"UTC"}}}));
  await writeFile(path.join(updateRoot,".state/install.json"),JSON.stringify({installed:true,artifact:{sourceType:"github-release",repo:"service-lasso/update-fixture",tag:"old",assetName:"update.zip",archivePath:"active/old/update.zip"}}));
  const project = path.join(fixture.root, "probe");
  await mkdir(path.join(project, "src"), { recursive: true });
  const client = fileURLToPath(new URL("../crates/lasso-core", import.meta.url));
  await writeFile(path.join(project, "Cargo.toml"), `[package]\nname="catalog-core-probe"\nversion="0.0.0"\nedition="2024"\n[dependencies]\nlasso-core={path=${JSON.stringify(client)}}\n`);
  await writeFile(path.join(project, "Cargo.lock"), await readFile(new URL("../Cargo.lock", import.meta.url)));
  await writeFile(path.join(project, "src/main.rs"), `
use lasso_core::{Client,RegisterInput,LifecycleAction,LifecycleError};
fn main(){
 let c=Client::local(&std::env::var("LASSO_PROBE_URL").unwrap()).unwrap();
 if std::env::args().nth(1).as_deref()==Some("updates") {
   for action in [LifecycleAction::UpdateCheck,LifecycleAction::UpdateDownload] {
     let p=c.preview("update-fixture",action).expect("actual Core update preview");let phrase=p.phrase().to_owned();
     let mut r=c.execute(p,&phrase).expect("actual Core update execute");
     for _ in 0..100{if r.terminal(){break}std::thread::sleep(std::time::Duration::from_millis(50));r=c.operation(&r).expect("actual Core update receipt");}
     assert_eq!(r.status(),"succeeded");println!("VERIFIED {:?} {:?}",action,r.postconditions());
   }
   match c.preview("update-fixture",LifecycleAction::UpdateInstall) {
     Ok(p)=>{assert_eq!(p.candidate_id(),Some("new"));let phrase=p.phrase().to_owned();let mut r=c.execute(p,&phrase).expect("actual Core update install execute");for _ in 0..100{if r.terminal(){break}std::thread::sleep(std::time::Duration::from_millis(50));r=c.operation(&r).expect("actual Core installed candidate readback");}assert_eq!(r.status(),"succeeded");assert!(r.postconditions().join(" ").contains("exact confirmed artifact tag new"));println!("VERIFIED UpdateInstall {:?}",r.postconditions());},
     Err(LifecycleError::Denied("unsupported by Core"))=>println!("VERIFIED baseline Core update_install unavailable: no mutation submitted"),
     Err(e)=>panic!("unexpected update install refusal: {e}"),
   }
   return;
 }
 let p=if std::env::args().nth(1).as_deref()==Some("register") {
   c.registration_preview(RegisterInput{repo:"service-lasso/lasso-node".into(),tag:"v1.0.0".into(),expected_commit:"b".repeat(40),expected_manifest_sha256:std::env::var("LASSO_MANIFEST_DIGEST").unwrap()})
 }else{c.catalog_preview("different-package")}.expect("actual Core preview");
 println!("ADMITTED {:?} {}",p.action(),p.service_id());
 let phrase=p.phrase().to_owned();let mut receipt=c.catalog_execute(p,&phrase).expect("actual Core execute");
 for _ in 0..100 {if receipt.terminal(){break}std::thread::sleep(std::time::Duration::from_millis(50));receipt=c.operation(&receipt).expect("actual Core receipt");}
 assert_eq!(receipt.status(),"succeeded");assert!(!receipt.postconditions().is_empty());
 println!("VERIFIED {} {:?}",receipt.status(),receipt.postconditions());
}
`);
  await run("cargo", ["build", "--manifest-path", path.join(project, "Cargo.toml"), "--quiet"], env);
  const context = fixture.context;
  runtime = await startApiServer({ port: 0, servicesRoot: context.servicesRoot,
    workspaceRoot: context.workspaceRoot, serviceCatalogUrl: context.catalogUrl,
    serviceCatalogGithubApiBaseUrl: context.githubApiBaseUrl,
    runtimeGenerationId: context.generation, autostart: false, updateScheduler:false });
  for (const mode of ["catalog", "register", "updates"]) {
    await run(path.join(target, "debug", process.platform === "win32" ? "catalog-core-probe.exe" : "catalog-core-probe"), [mode],
      { ...env, LASSO_PROBE_URL: runtime.url, LASSO_MANIFEST_DIGEST: digest });
  }
  if(downloadCount<1)throw new Error("Update download did not reach the isolated archive server");
  console.log("PASS actual isolated Core Catalog install, registration, update check/download, granted or unsupported update-install and durable readback");
} finally {
  await runtime?.stop();
  if(releases)await new Promise(resolve=>releases.close(resolve));
  globalThis.fetch = originalFetch;
  await fixture.close();
}
