use super::*;
use crate::kernel::fs::FsError::*;

/// Дерево для тестов:
///
/// ```text
/// /
/// ├── etc/
/// │   └── hostname        файл
/// ├── home/
/// │   └── user/
/// │       ├── notes       файл
/// │       ├── etc -> /etc
/// │       ├── up -> ..
/// │       └── host -> ../../etc/hostname
/// └── tmp/
/// ```
struct Tree {
    fs: Filesystem,
    etc: Ino,
    hostname: Ino,
    home: Ino,
    user: Ino,
    notes: Ino,
    tmp: Ino,
}

fn tree() -> Tree {
    let mut fs = Filesystem::new(|| 0);
    let etc = fs.mkdir(ROOT, "etc").unwrap();
    let hostname = fs.create(etc, "hostname").unwrap();
    let home = fs.mkdir(ROOT, "home").unwrap();
    let user = fs.mkdir(home, "user").unwrap();
    let notes = fs.create(user, "notes").unwrap();
    fs.symlink(user, "etc", "/etc").unwrap();
    fs.symlink(user, "up", "..").unwrap();
    fs.symlink(user, "host", "../../etc/hostname").unwrap();
    let tmp = fs.mkdir(ROOT, "tmp").unwrap();
    Tree {
        fs,
        etc,
        hostname,
        home,
        user,
        notes,
        tmp,
    }
}

// без ссылок

#[test_case]
fn test_resolve_absolute() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.tmp, "/", true), Ok(ROOT));
    assert_eq!(t.fs.resolve(t.tmp, "/etc", true), Ok(t.etc));
    assert_eq!(t.fs.resolve(t.tmp, "/etc/hostname", true), Ok(t.hostname));
    assert_eq!(t.fs.resolve(t.tmp, "/home/user/notes", true), Ok(t.notes));
}

#[test_case]
fn test_resolve_relative() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.home, "user", true), Ok(t.user));
    assert_eq!(t.fs.resolve(t.home, "user/notes", true), Ok(t.notes));
    assert_eq!(t.fs.resolve(ROOT, "etc/hostname", true), Ok(t.hostname));
}

#[test_case]
fn test_resolve_dot_and_dotdot() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.user, ".", true), Ok(t.user));
    assert_eq!(t.fs.resolve(t.user, "..", true), Ok(t.home));
    assert_eq!(t.fs.resolve(t.user, "../..", true), Ok(ROOT));
    assert_eq!(
        t.fs.resolve(t.user, "../../etc/./hostname", true),
        Ok(t.hostname)
    );
    assert_eq!(t.fs.resolve(t.user, "./notes", true), Ok(t.notes));
}

#[test_case]
fn test_resolve_dotdot_above_root() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.user, "../../../..", true), Ok(ROOT));
    assert_eq!(t.fs.resolve(t.tmp, "/../etc", true), Ok(t.etc));
}

#[test_case]
fn test_resolve_extra_slashes() {
    let t = tree();
    assert_eq!(t.fs.resolve(ROOT, "//etc///hostname", true), Ok(t.hostname));
    assert_eq!(t.fs.resolve(ROOT, "etc/", true), Ok(t.etc));
}

#[test_case]
fn test_resolve_errors() {
    let t = tree();
    assert_eq!(t.fs.resolve(ROOT, "", true), Err(NotFound));
    assert_eq!(t.fs.resolve(ROOT, "/nope", true), Err(NotFound));
    assert_eq!(t.fs.resolve(ROOT, "/etc/nope/x", true), Err(NotFound));
    // файл в середине пути
    assert_eq!(t.fs.resolve(ROOT, "/etc/hostname/x", true), Err(NotDir));
    assert_eq!(t.fs.resolve(ROOT, "/etc/hostname/..", true), Err(NotDir));
    // `/` в конце требует каталог
    assert_eq!(t.fs.resolve(ROOT, "/etc/hostname/", true), Err(NotDir));
}

#[test_case]
fn test_resolve_from_removed_cwd() {
    let mut t = tree();
    let gone = t.fs.mkdir(t.tmp, "gone").unwrap();
    t.fs.rmdir(t.tmp, "gone").unwrap();
    assert_eq!(t.fs.resolve(gone, "x", true), Err(NotFound));
    assert_eq!(t.fs.resolve(gone, "/etc", true), Ok(t.etc));
}

// символические ссылки

#[test_case]
fn test_symlink_absolute() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.user, "etc", true), Ok(t.etc));
    assert_eq!(t.fs.resolve(t.user, "etc/hostname", true), Ok(t.hostname));
}

#[test_case]
fn test_symlink_relative_to_its_directory() {
    let t = tree();
    // `up -> ..` отсчитывается от /home/user, где лежит ссылка, а не от cwd
    assert_eq!(t.fs.resolve(ROOT, "/home/user/up", true), Ok(t.home));
    assert_eq!(t.fs.resolve(t.tmp, "/home/user/host", true), Ok(t.hostname));
}

#[test_case]
fn test_symlink_not_followed_at_end() {
    let t = tree();
    let link = t.fs.resolve(t.user, "etc", false).unwrap();
    assert_eq!(t.fs.stat(link).unwrap().kind, Kind::Symlink);
    assert_eq!(t.fs.read_link(link), Ok("/etc"));
}

#[test_case]
fn test_symlink_followed_in_middle_even_without_follow() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.user, "etc/hostname", false), Ok(t.hostname));
    assert_eq!(t.fs.resolve(t.user, "up/user/notes", false), Ok(t.notes));
}

#[test_case]
fn test_symlink_trailing_slash_follows() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.user, "etc/", false), Ok(t.etc));
}

#[test_case]
fn test_symlink_to_symlink() {
    let mut t = tree();
    t.fs.symlink(t.tmp, "a", "b").unwrap();
    t.fs.symlink(t.tmp, "b", "/home/user/host").unwrap();
    assert_eq!(t.fs.resolve(t.tmp, "a", true), Ok(t.hostname));
}

#[test_case]
fn test_dangling_symlink() {
    let mut t = tree();
    let link = t.fs.symlink(t.tmp, "dangling", "/nowhere").unwrap();
    assert_eq!(t.fs.resolve(t.tmp, "dangling", true), Err(NotFound));
    assert_eq!(t.fs.resolve(t.tmp, "dangling", false), Ok(link));
}

#[test_case]
fn test_symlink_to_file_in_middle() {
    let t = tree();
    assert_eq!(t.fs.resolve(t.user, "host/x", true), Err(NotDir));
}

#[test_case]
fn test_symlink_loop() {
    let mut t = tree();
    t.fs.symlink(t.tmp, "a", "b").unwrap();
    t.fs.symlink(t.tmp, "b", "a").unwrap();
    t.fs.symlink(t.tmp, "self", "self").unwrap();
    assert_eq!(t.fs.resolve(t.tmp, "a", true), Err(Loop));
    assert_eq!(t.fs.resolve(t.tmp, "self", true), Err(Loop));
    assert_eq!(t.fs.resolve(t.tmp, "self/x", false), Err(Loop));
    // саму ссылку найти можно
    assert!(t.fs.resolve(t.tmp, "self", false).is_ok());
}

#[test_case]
fn test_symlink_limit() {
    let mut t = tree();
    // цепочка s0 -> s1 -> ... -> sN -> /etc из N + 1 ссылок
    let chain = |t: &mut Tree, length: u32| {
        let dir =
            t.fs.mkdir(t.tmp, &alloc::format!("chain{}", length))
                .unwrap();
        for i in 0..length {
            let target = alloc::format!("s{}", i + 1);
            t.fs.symlink(dir, &alloc::format!("s{}", i), &target)
                .unwrap();
        }
        t.fs.symlink(dir, &alloc::format!("s{}", length), "/etc")
            .unwrap();
        dir
    };
    let dir = chain(&mut t, MAX_SYMLINKS - 1);
    assert_eq!(t.fs.resolve(dir, "s0", true), Ok(t.etc));
    let dir = chain(&mut t, MAX_SYMLINKS);
    assert_eq!(t.fs.resolve(dir, "s0", true), Err(Loop));
}

#[test_case]
fn test_symlink_limit_is_per_path() {
    let mut t = tree();
    // 30 ссылок в одном пути, но каждая по отдельности короткая:
    // счётчик общий на весь путь, поэтому 30 < 40 - нормально, а 50 - нет
    let path = |count: usize| "up/user/".repeat(count) + "notes";
    assert_eq!(t.fs.resolve(t.user, &path(30), true), Ok(t.notes));
    assert_eq!(t.fs.resolve(t.user, &path(50), true), Err(Loop));
    t.fs.unlink(t.user, "up").unwrap();
}

// resolve_parent

#[test_case]
fn test_resolve_parent() {
    let t = tree();
    assert_eq!(t.fs.resolve_parent(t.tmp, "/etc/new"), Ok((t.etc, "new")));
    assert_eq!(t.fs.resolve_parent(t.tmp, "new"), Ok((t.tmp, "new")));
    assert_eq!(t.fs.resolve_parent(t.tmp, "/new"), Ok((ROOT, "new")));
    assert_eq!(
        t.fs.resolve_parent(t.home, "user/notes"),
        Ok((t.user, "notes"))
    );
    assert_eq!(t.fs.resolve_parent(t.tmp, "../etc/x/"), Ok((t.etc, "x")));
}

#[test_case]
fn test_resolve_parent_follows_symlinks_in_parent() {
    let t = tree();
    assert_eq!(t.fs.resolve_parent(t.user, "etc/new"), Ok((t.etc, "new")));
    // последнее имя не разбирается: это сама ссылка
    assert_eq!(
        t.fs.resolve_parent(ROOT, "/home/user/etc"),
        Ok((t.user, "etc"))
    );
}

#[test_case]
fn test_resolve_parent_dots() {
    let t = tree();
    assert_eq!(t.fs.resolve_parent(t.user, ".."), Ok((t.user, "..")));
    assert_eq!(t.fs.resolve_parent(t.user, "a/."), Err(NotFound));
}

#[test_case]
fn test_resolve_parent_errors() {
    let t = tree();
    assert_eq!(t.fs.resolve_parent(ROOT, ""), Err(NotFound));
    assert_eq!(t.fs.resolve_parent(ROOT, "/"), Err(Invalid));
    assert_eq!(t.fs.resolve_parent(ROOT, "/nope/new"), Err(NotFound));
    assert_eq!(t.fs.resolve_parent(ROOT, "/etc/hostname/new"), Err(NotDir));
}

// path_of

#[test_case]
fn test_path_of() {
    let t = tree();
    assert_eq!(t.fs.path_of(ROOT).unwrap(), "/");
    assert_eq!(t.fs.path_of(t.etc).unwrap(), "/etc");
    assert_eq!(t.fs.path_of(t.user).unwrap(), "/home/user");
}

#[test_case]
fn test_path_of_ignores_symlinks() {
    let t = tree();
    // путь каталога настоящий, без ссылок, по которым к нему пришли (`pwd -P`)
    let dir = t.fs.resolve(t.user, "etc", true).unwrap();
    assert_eq!(t.fs.path_of(dir).unwrap(), "/etc");
}

#[test_case]
fn test_path_of_round_trip() {
    let mut t = tree();
    let deep = t.fs.mkdir(t.tmp, "a b").unwrap();
    let deep = t.fs.mkdir(deep, "дом").unwrap();
    let path = t.fs.path_of(deep).unwrap();
    assert_eq!(path, "/tmp/a b/дом");
    assert_eq!(t.fs.resolve(ROOT, &path, true), Ok(deep));
}

#[test_case]
fn test_path_of_removed_directory() {
    let mut t = tree();
    let gone = t.fs.mkdir(t.tmp, "gone").unwrap();
    t.fs.rmdir(t.tmp, "gone").unwrap();
    assert_eq!(t.fs.path_of(gone), Err(NotFound));
}
