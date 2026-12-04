use std::process::Command;

fn main() {
    let token = std::env::var("INPUT_TOKEN").unwrap();
    let ref_name = std::env::var("GITHUB_REF_NAME").unwrap();
    let (package, _) = ref_name.split_once('/').expect("no / in tag name");
    let mut cmd = Command::new("cargo");
    cmd.arg("publish");
    cmd.arg("--package").arg(package);
    cmd.env("CARGO_REGISTRY_TOKEN", token);
    assert!(cmd.status().unwrap().success());
}
