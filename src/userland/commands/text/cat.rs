use crate::kernel::api;
use crate::userland::commands::{each, report};
use crate::userland::shell::{CommandResult, Shell};
use alloc::string::String;
use core::fmt::Write;

pub(in crate::userland::commands) fn cat(
    _shell: &mut Shell,
    args: &[&str],
    out: &mut dyn Write,
) -> CommandResult {
    each("cat", args, out, |path, out| match api::read_to_end(path) {
        Ok(bytes) => {
            out.write_str(&String::from_utf8_lossy(&bytes))?;
            Ok(0)
        }
        Err(error) => report("cat", path, error, out),
    })
}
