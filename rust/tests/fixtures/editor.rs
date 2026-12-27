//! Generated-fixture editor only. It never receives a runtime credential.
use std::{env,fs,io::{self,IsTerminal,Write},path::Path,process};
fn main(){
 let args:Vec<_>=env::args().skip(1).collect();assert_eq!(args.len(),5);
 assert_eq!(args[3],"literal $TOKEN");assert!(io::stdin().is_terminal()&&io::stdout().is_terminal());
 for key in ["SERVICE_LASSO_API_TOKEN","AWS_SECRET_ACCESS_KEY","EDITOR","CONFIG_TEST_ORIGIN"] {assert!(env::var_os(key).is_none(),"unexpected private environment name");}
 let document=Path::new(&args[4]);let root=document.parent().unwrap();assert_eq!(env::current_dir().unwrap(),root);
 let receipt=format!("{{\"pid\":{},\"directory\":{:?}}}",process::id(),root.to_str().unwrap());fs::write(&args[1],receipt).unwrap();
 match args[0].as_str(){
  "success"=>{let text=fs::read_to_string(document).unwrap();assert!(text.contains("monitoring.enabled:"));let mut out=String::new();for line in text.lines(){out.push_str(if line.starts_with("monitoring.enabled:"){"monitoring.enabled: true"}else{line});out.push('\n');}let replacement=root.join("replacement.yaml");fs::write(&replacement,out).unwrap();fs::rename(replacement,document).unwrap();},
  "nonzero"=>{fs::write(document,"monitoring.enabled: true\n").unwrap();process::exit(7);},
  "oversized"=>fs::write(document,vec![b'x';65537]).unwrap(),
  "invalid"=>fs::write(document,"unknown.private: value\n").unwrap(),
  #[cfg(unix)] "symlink"=>{fs::remove_file(document).unwrap();std::os::unix::fs::symlink(&args[2],document).unwrap();},
  "interrupt"=>{println!("EDITOR_READY_FOR_INTERRUPT");io::stdout().flush().unwrap();let mut line=String::new();loop{io::stdin().read_line(&mut line).unwrap();}},
  _=>panic!("unsupported generated editor mode"),
 }
}
