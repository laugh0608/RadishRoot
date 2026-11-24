//! 锁定 FAT 库的名称与 create-new 边界。这里只提供相对 DATA 路径，不是 shell 路径解析器。
use fatfs::{DefaultTimeProvider, Dir, File, LossyOemCpConverter, ReadWriteSeek};

pub type Directory<'a, IO> = Dir<'a, IO, DefaultTimeProvider, LossyOemCpConverter>;
pub type OpenFile<'a, IO> = File<'a, IO, DefaultTimeProvider, LossyOemCpConverter>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Length,
    Character,
    Component,
    Path,
}

/// 对照锁定 fatfs 的 Unicode 大写比较，同时识别磁盘长名和解码后的 OEM 短名。
pub(crate) fn matches_entry_name<IO: ReadWriteSeek>(
    entry: &fatfs::DirEntry<'_, IO, DefaultTimeProvider, LossyOemCpConverter>,
    name: &str,
    target: &str,
) -> Result<bool, NameError> {
    let same = |s: &str| {
        s.chars()
            .flat_map(char::to_uppercase)
            .eq(target.chars().flat_map(char::to_uppercase))
    };
    if let Some(raw) = entry.long_file_name_as_ucs2_units() {
        // 含非法代理项的长名无法建立可供预览复核的无损路径。
        if char::decode_utf16(raw.iter().copied()).any(|c| c.is_err()) {
            return Err(NameError::Character);
        }
        if same(name) {
            return Ok(true);
        }
    }
    Ok(same(&entry.short_file_name()))
}
pub fn validate_component(name: &str) -> Result<(), NameError> {
    // 上游 validate_long_name 使用 UTF-8 字节数，并拒绝 BMP 之外字符。
    if name.is_empty() || name.len() > 255 {
        return Err(NameError::Length);
    }
    if matches!(name, "." | "..") || name.ends_with([' ', '.']) {
        return Err(NameError::Component);
    }
    if name
        .chars()
        .any(|c| c.is_control() || c as u32 > 0xffff || "\"*/:<>?\\|".contains(c))
    {
        return Err(NameError::Character);
    }
    Ok(())
}
pub fn validate_path(path: &str) -> Result<(), NameError> {
    if path.len() > 1024 || path.split('/').count() > 8 {
        return Err(NameError::Path);
    }
    for component in path.split('/') {
        validate_component(component)?;
    }
    Ok(())
}

/// 单 BSP 同步调用；检查与创建之间没有其他写入者，不能直接换成上游 create_file。
pub fn create_new<'a, IO: ReadWriteSeek>(
    directory: &Directory<'a, IO>,
    path: &str,
) -> Result<OpenFile<'a, IO>, fatfs::Error<IO::Error>> {
    require_absent(directory, path)?;
    directory.create_file(path)
}

pub fn create_new_directory<'a, IO: ReadWriteSeek>(
    directory: &Directory<'a, IO>,
    path: &str,
) -> Result<Directory<'a, IO>, fatfs::Error<IO::Error>> {
    require_absent(directory, path)?;
    directory.create_dir(path)
}

pub fn rename_file<IO: ReadWriteSeek>(
    directory: &Directory<'_, IO>,
    source: &str,
    destination: &str,
) -> Result<(), fatfs::Error<IO::Error>> {
    // 先核对源是普通文件并关闭句柄，避免上游对别名原地返回成功。
    drop(directory.open_file(source)?);
    require_absent(directory, destination)?;
    directory.rename(source, directory, destination)
}

fn require_absent<IO: ReadWriteSeek>(
    directory: &Directory<'_, IO>,
    path: &str,
) -> Result<(), fatfs::Error<IO::Error>> {
    validate_path(path).map_err(|e| match e {
        NameError::Length => fatfs::Error::InvalidFileNameLength,
        NameError::Character => fatfs::Error::UnsupportedFileNameCharacter,
        _ => fatfs::Error::InvalidInput,
    })?;
    // 使用库本身的 Unicode 大写比较与短名查找，避免另造一套等价性规则。
    match directory.open_file(path) {
        Ok(_) => Err(fatfs::Error::AlreadyExists),
        Err(fatfs::Error::NotFound) => Ok(()),
        Err(fatfs::Error::InvalidInput) => Err(match directory.open_dir(path) {
            Ok(_) => fatfs::Error::AlreadyExists,
            Err(error) => error,
        }),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    #[test]
    fn names_follow_pinned_byte_limit_and_preserve_bmp() {
        for valid in [
            "萝卜 文件.txt",
            " hello.txt",
            "é.txt",
            "e\u{301}.txt",
            "a;b.txt",
        ] {
            assert_eq!(validate_component(valid), Ok(()));
        }
        assert!(validate_component(&"a".repeat(255)).is_ok());
        assert!(validate_component(&"卜".repeat(85)).is_ok());
        assert_eq!(validate_component(&"a".repeat(256)), Err(NameError::Length));
        assert_eq!(validate_component(&"卜".repeat(86)), Err(NameError::Length));
        assert_eq!(validate_component("🦀.txt"), Err(NameError::Character));
        for invalid in [
            "", ".", "..", "x.", "x ", "a/b", "a\\b", "x:y", "a\0b", "a\u{7f}b", "a\u{85}b",
        ] {
            assert!(validate_component(invalid).is_err(), "{invalid:?}");
        }
    }
    #[test]
    fn relative_path_cannot_escape_or_silently_normalize() {
        assert!(validate_path("folder/萝卜.txt").is_ok());
        for invalid in ["/data/x", "a//b", "a/", "../b", "a/./b", "a/../b"] {
            assert!(validate_path(invalid).is_err(), "{invalid}");
        }
        assert!(validate_path(&("a/".repeat(8) + "x")).is_err());
        assert!(validate_path(&("a".repeat(255) + &"/bbb".repeat(255))).is_err());
        assert_eq!(validate_component(&"ReadMe.txt".to_string()), Ok(()));
    }
}
