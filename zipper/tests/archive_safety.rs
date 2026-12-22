use std::{fs, path::Path, process::Command};
use tempfile::tempdir;
use zip::ZipArchive;

fn archive(input: &Path, output: &Path) -> bool {
    Command::new(env!("CARGO_BIN_EXE_zipper"))
        .arg(input)
        .arg("-o")
        .arg(output)
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn preserve_source_and_previous_output() {
    let tmp = tempdir().unwrap();
    let source = tmp.path().join("data");
    let output = tmp.path().join("result.zip");
    fs::write(&source, "original").unwrap();
    fs::hard_link(&source, &output).unwrap();
    assert!(!archive(&source, &source));
    assert!(!archive(&source, &output));
    assert_eq!(fs::read(&source).unwrap(), b"original");
    fs::remove_file(&output).unwrap();
    assert!(archive(&source, &output));
    let previous = fs::read(&output).unwrap();
    let secret = tmp.path().join(".env");
    fs::write(&secret, "dummy").unwrap();
    assert!(!archive(&secret, &output));
    assert_eq!(fs::read(output).unwrap(), previous);
}

#[test]
fn filter_project_files_at_every_depth() {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("project");
    let output = root.join("out.zip");
    for dir in ["dist", "sub/.git", ".env.backup", "nested"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    for file in [
        "dist/build",
        "sub/.git/config",
        ".env.backup/data",
        "nested/.git",
        "main.rs",
        ".env.example",
        ".env.local",
    ] {
        fs::write(root.join(file), "test").unwrap();
    }
    fs::write(root.join(".gitignore"), "dist/\n").unwrap();
    fs::write(root.join(".ignore"), "main.rs\n").unwrap();
    for _ in 0..2 {
        assert!(archive(&root, &output));
        let zip = ZipArchive::new(fs::File::open(&output).unwrap()).unwrap();
        let mut names: Vec<_> = zip.file_names().filter(|n| !n.ends_with('/')).collect();
        names.sort();
        assert_eq!(names, [".env.example", ".gitignore", ".ignore", "main.rs"]);
    }
}

#[cfg(unix)]
#[test]
fn preserve_unix_names_and_modes_and_abort_on_unrepresentable_paths() {
    use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("project");
    fs::create_dir(&root).unwrap();
    let output = tmp.path().join("out.zip");
    let script = root.join(r"run\script");
    fs::write(&script, "test").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        root.join(std::ffi::OsStr::from_bytes(b".env.\xff")),
        "dummy",
    )
    .unwrap();
    assert!(archive(&root, &output));
    let previous = fs::read(&output).unwrap();
    let mut zip = ZipArchive::new(std::io::Cursor::new(&previous)).unwrap();
    assert_eq!(zip.len(), 1);
    assert_eq!(
        zip.by_name(r"run\script").unwrap().unix_mode().unwrap() & 0o777,
        0o755
    );
    fs::write(root.join(std::ffi::OsStr::from_bytes(b"bad\xff")), "test").unwrap();
    assert!(!archive(&root, &output));
    assert_eq!(fs::read(output).unwrap(), previous);
}
