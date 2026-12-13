use super::*;
use alloc::vec::Vec;

fn parts(path: &str) -> Vec<&str> {
    components(path).collect()
}

#[test_case]
fn test_components() {
    assert_eq!(parts("/usr/bin"), ["usr", "bin"]);
    assert_eq!(parts("usr/bin"), ["usr", "bin"]);
    assert_eq!(parts("a/./b/../c"), ["a", ".", "b", "..", "c"]);
}

#[test_case]
fn test_components_skip_empty() {
    assert_eq!(parts("//usr///bin//"), ["usr", "bin"]);
    assert!(parts("/").is_empty());
    assert!(parts("").is_empty());
    assert!(parts("///").is_empty());
}

#[test_case]
fn test_components_keep_spaces_and_unicode() {
    assert_eq!(parts("/дом/my file"), ["дом", "my file"]);
}

#[test_case]
fn test_is_absolute() {
    assert!(is_absolute("/"));
    assert!(is_absolute("/etc"));
    assert!(is_absolute("//etc"));
    assert!(!is_absolute("etc"));
    assert!(!is_absolute("./etc"));
    assert!(!is_absolute(""));
}

#[test_case]
fn test_split_last() {
    assert_eq!(split_last("a/b/c"), ("a/b", "c"));
    assert_eq!(split_last("/a/b"), ("/a", "b"));
    assert_eq!(split_last("/c"), ("/", "c"));
    assert_eq!(split_last("c"), ("", "c"));
}

#[test_case]
fn test_split_last_trailing_slashes() {
    assert_eq!(split_last("a/b/"), ("a", "b"));
    assert_eq!(split_last("/a//"), ("/", "a"));
}

#[test_case]
fn test_split_last_dots() {
    assert_eq!(split_last("a/.."), ("a", ".."));
    assert_eq!(split_last("."), ("", "."));
}

#[test_case]
fn test_split_last_without_name() {
    assert_eq!(split_last("/"), ("", ""));
    assert_eq!(split_last("//"), ("", ""));
    assert_eq!(split_last(""), ("", ""));
}
