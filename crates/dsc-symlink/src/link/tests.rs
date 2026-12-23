use super::{create, find, remove};
use crate::Found;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn sandbox() -> TempDir {
    tempfile::tempdir().expect("a temporary directory")
}

/// A file in `dir`, for a link to point at.
fn file_in(dir: &Path, name: &str) -> PathBuf {
    let file = dir.join(name);
    fs::write(&file, "").expect("a file");
    file
}

/// A directory in `dir` holding one file, for a link to point at.
fn directory_in(dir: &Path, name: &str) -> PathBuf {
    let directory = dir.join(name);
    fs::create_dir(&directory).expect("a directory");
    fs::write(directory.join("SKILL.md"), "").expect("a file in it");
    directory
}

#[cfg(unix)]
fn plant_file_link(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("a link");
}

#[cfg(windows)]
fn plant_file_link(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_file(target, link).expect("a link");
}

#[cfg(unix)]
fn plant_directory_link(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("a link");
}

#[cfg(windows)]
fn plant_directory_link(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_dir(target, link).expect("a link");
}

#[test]
fn finds_nothing_at_a_missing_path() {
    let dir = sandbox();
    assert_eq!(find(&dir.path().join("link")), Ok(Found::Missing));
}

#[test]
fn finds_a_link_s_stored_target() {
    let dir = sandbox();
    let link = dir.path().join("link");
    let target = Path::new("..").join("missing").join("target");
    plant_file_link(&target, &link);
    assert_eq!(find(&link), Ok(Found::Symlink(target)));
}

#[test]
fn finds_a_file_that_is_no_link() {
    let dir = sandbox();
    let file = file_in(dir.path(), "file");
    assert_eq!(find(&file), Ok(Found::Other));
}

#[test]
fn creates_the_link_and_its_directory() {
    let dir = sandbox();
    let target = file_in(dir.path(), "target");
    let link = dir.path().join("etc").join("ssh").join("start_agent.sh");
    create(&link, &target).expect("created");
    assert_eq!(fs::read_link(&link).ok(), Some(target));
}

#[test]
fn reaches_a_directory_target_s_contents_through_the_link() {
    let dir = sandbox();
    let target = directory_in(dir.path(), "skills");
    let link = dir.path().join("link");
    create(&link, &target).expect("created");
    assert!(link.join("SKILL.md").is_file());
}

#[test]
fn reaches_a_relative_directory_target_s_contents_through_the_link() {
    let dir = sandbox();
    directory_in(dir.path(), "skills");
    let link = dir.path().join("claude").join("skills");
    create(&link, &Path::new("..").join("skills")).expect("created");
    assert!(link.join("SKILL.md").is_file());
}

#[test]
fn replaces_a_link_to_another_target() {
    let dir = sandbox();
    let link = dir.path().join("link");
    plant_file_link(&file_in(dir.path(), "old"), &link);
    let new = file_in(dir.path(), "new");
    create(&link, &new).expect("replaced");
    assert_eq!(fs::read_link(&link).ok(), Some(new));
}

#[test]
fn replaces_a_directory_link_to_another_target() {
    let dir = sandbox();
    let link = dir.path().join("link");
    plant_directory_link(&directory_in(dir.path(), "old"), &link);
    let new = directory_in(dir.path(), "new");
    create(&link, &new).expect("replaced");
    assert_eq!(fs::read_link(&link).ok(), Some(new));
}

#[test]
fn replaces_a_directory_link_left_staged_by_an_earlier_run() {
    let dir = sandbox();
    let link = dir.path().join("link");
    plant_directory_link(
        &directory_in(dir.path(), "old"),
        &dir.path().join("link.dsc-symlink"),
    );
    let new = directory_in(dir.path(), "new");
    create(&link, &new).expect("created");
    assert_eq!(fs::read_link(&link).ok(), Some(new));
}

#[test]
fn replaces_a_file_in_the_way() {
    let dir = sandbox();
    let link = file_in(dir.path(), "link");
    let new = file_in(dir.path(), "new");
    create(&link, &new).expect("replaced");
    assert_eq!(fs::read_link(&link).ok(), Some(new));
}

/// A program running from `path`, stopped when dropped.
///
/// Windows won't delete the file a running program was loaded from, and
/// replacing it by rename is a delete, but it will move it.
#[cfg(windows)]
struct Running(std::process::Child);

#[cfg(windows)]
impl Running {
    fn at(path: &Path) -> Self {
        let system = std::env::var_os("SystemRoot").expect("SystemRoot set");
        fs::copy(Path::new(&system).join("System32").join("PING.EXE"), path).expect("a program");
        Self(
            std::process::Command::new(path)
                .args(["-n", "60", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .spawn()
                .expect("running"),
        )
    }

    fn stop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(windows)]
impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
#[test]
fn replaces_a_running_program_in_the_way() {
    let dir = sandbox();
    let link = dir.path().join("claude.exe");
    let _running = Running::at(&link);
    let new = file_in(dir.path(), "new");
    create(&link, &new).expect("replaced");
    assert_eq!(fs::read_link(&link).ok(), Some(new));
}

#[cfg(windows)]
#[test]
fn removes_a_program_set_aside_once_it_stops() {
    let dir = sandbox();
    let link = dir.path().join("claude.exe");
    let mut running = Running::at(&link);
    let _ = create(&link, &file_in(dir.path(), "old"));
    running.stop();
    create(&link, &file_in(dir.path(), "new")).expect("replaced");
    assert_eq!(fs::read_dir(dir.path()).expect("listed").count(), 3);
}

/* A handle that doesn't share delete access refuses even a rename of the
file, unlike a running program's, so there's nothing to move aside. */
#[cfg(windows)]
#[test]
fn keeps_a_file_open_without_shared_delete() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = sandbox();
    let link = dir.path().join("link");
    fs::write(&link, "kept").expect("a file");
    let _open = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&link)
        .expect("opened");
    let _ = create(&link, &file_in(dir.path(), "new"));
    assert_eq!(find(&link), Ok(Found::Other));
}

#[test]
fn refuses_to_replace_a_directory() {
    let dir = sandbox();
    let link = directory_in(dir.path(), "link");
    assert!(create(&link, &file_in(dir.path(), "new")).is_err());
}

#[test]
fn keeps_a_directory_it_refuses_to_replace() {
    let dir = sandbox();
    let link = directory_in(dir.path(), "link");
    let _ = create(&link, &file_in(dir.path(), "new"));
    assert!(link.is_dir());
}

/* Windows fixes a link's kind, file or directory, when it creates one,
and takes it from the target, so a missing target leaves nothing to take
it from. */
#[cfg(windows)]
#[test]
fn refuses_a_target_that_does_not_exist() {
    let dir = sandbox();
    let link = dir.path().join("link");
    assert!(create(&link, &dir.path().join("missing")).is_err());
}

#[cfg(windows)]
#[test]
fn names_the_link_when_refusing_a_missing_target() {
    let dir = sandbox();
    let link = dir.path().join("link");
    let error = create(&link, &dir.path().join("missing")).expect_err("refused");
    assert!(
        error.starts_with(&format!("couldn't link {}:", link.display())),
        "{error}"
    );
}

#[test]
fn keeps_a_directory_where_the_link_would_be_staged() {
    let dir = sandbox();
    let staged = dir.path().join("link.dsc-symlink");
    fs::create_dir(&staged).expect("a directory");
    let _ = create(&dir.path().join("link"), &file_in(dir.path(), "target"));
    assert!(staged.is_dir());
}

#[test]
fn removes_a_link() {
    let dir = sandbox();
    let link = dir.path().join("link");
    plant_file_link(&file_in(dir.path(), "target"), &link);
    remove(&link).expect("removed");
    assert_eq!(find(&link), Ok(Found::Missing));
}

#[test]
fn removes_a_directory_link() {
    let dir = sandbox();
    let link = dir.path().join("link");
    plant_directory_link(&directory_in(dir.path(), "target"), &link);
    remove(&link).expect("removed");
    assert_eq!(find(&link), Ok(Found::Missing));
}

#[test]
fn keeps_the_directory_a_removed_link_pointed_at() {
    let dir = sandbox();
    let link = dir.path().join("link");
    let target = directory_in(dir.path(), "target");
    plant_directory_link(&target, &link);
    let _ = remove(&link);
    assert!(target.join("SKILL.md").is_file());
}

#[test]
fn leaves_a_file_that_is_no_link() {
    let dir = sandbox();
    let file = dir.path().join("file");
    fs::write(&file, "kept").expect("a file");
    let _ = remove(&file);
    assert_eq!(fs::read_to_string(&file).ok(), Some("kept".into()));
}
