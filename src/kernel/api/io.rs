use super::{Fd, Flags, FsError, Result, close, open, read, write};
use alloc::vec::Vec;

pub fn read_to_end(path: &str) -> Result<Vec<u8>> {
    let fd = open(path, Flags::READ)?;
    let mut content = Vec::new();
    let mut buf = [0; 512];
    let result = loop {
        match read(fd, &mut buf) {
            Ok(0) => break Ok(content),
            Ok(count) => content.extend_from_slice(&buf[..count]),
            Err(error) => break Err(error),
        }
    };
    close(fd)?;
    result
}

pub fn write_all(fd: Fd, mut data: &[u8]) -> Result<()> {
    while !data.is_empty() {
        let count = write(fd, data)?;
        if count == 0 {
            return Err(FsError::Invalid.into());
        }
        data = &data[count..];
    }
    Ok(())
}
