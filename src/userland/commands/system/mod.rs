use super::usage;
use crate::kernel::api;
use crate::userland::shell::{CommandResult, Shell};
use core::fmt::Write;

// TODO: поддержать несколько коротких флагов в одном вызове, включая группировку вроде -rm
pub(in crate::userland::commands) fn uname(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    let info = api::system_info();
    match args {
        [] | ["-s"] => writeln!(out, "{}", info.name)?,
        ["-r"] => writeln!(out, "{}", info.release)?,
        ["-m"] => writeln!(out, "{}", info.machine)?,
        ["-a"] => writeln!(out, "{} {} {}", info.name, info.release, info.machine)?,
        _ => return usage("uname", out),
    }
    Ok(0)
}
