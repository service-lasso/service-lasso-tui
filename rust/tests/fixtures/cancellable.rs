//! Owned cancellation fixture: two live processes, private PID file, no network.
use std::{env,fs,process::{self,Command},thread,time::Duration};
fn main(){
 if env::args().nth(1).as_deref()==Some("leaf") {loop{thread::sleep(Duration::from_secs(1));}}
 fs::create_dir_all("data").unwrap();
 let child=Command::new(env::current_exe().unwrap()).arg("leaf").spawn().unwrap();
 fs::write("data/held.json",format!("[{},{}]",process::id(),child.id())).unwrap();
 loop{thread::sleep(Duration::from_secs(1));}
}
