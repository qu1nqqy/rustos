use super::{report, usage};
use crate::userland::shell::{CommandResult, Shell};
use core::fmt::Write;

pub(super) fn man(_shell: &mut Shell, args: &[&str], out: &mut dyn Write) -> CommandResult {
    let [name] = args else {
        return usage("man", out);
    };
    let Some(command) = crate::userland::shell::command(name) else {
        return report("man", name, "no manual entry", out);
    };
    if let Some(page) = page(name) {
        out.write_str(page)?;
    } else {
        writeln!(
            out,
            "NAME\n    {}\n\nDESCRIPTION\n    {}",
            command.name, command.help
        )?;
    }
    Ok(0)
}

fn page(name: &str) -> Option<&'static str> {
    match name {
        "cat" => Some(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/rootfs/man/cat.txt"
        ))),
        "grep" => Some(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/rootfs/man/grep.txt"
        ))),
        "find" => Some(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/rootfs/man/find.txt"
        ))),
        _ => None,
    }
}
