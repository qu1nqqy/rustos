pub mod state;

pub type Pid = u32;

pub struct ProcessInfo {
    pub pid: Pid,
    pub name: &'static str,
}

pub const SHELL: ProcessInfo = ProcessInfo {
    pid: 1,
    name: "shell",
};

pub const TABLE: &[ProcessInfo] = &[SHELL];
