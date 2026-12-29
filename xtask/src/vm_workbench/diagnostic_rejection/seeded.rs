//! 正常关机后只读核对预置文件、目录全集和两张盘。拒绝写入的原因由调用方验证。
use super::{Context, Result, Runner, bad, boot_id};
use crate::{
    boot_image::Manifest,
    vm::{self, Machine},
    vm_fat::{self, Expected, FatCheck},
    vm_storage,
};
use std::{fs, path::Path};

fn unchanged(source: &str, source_after: &str, before: &str, after: &str) -> Result<()> {
    if source_after != source || before != after {
        return Err(bad("A2 seeded source or prepared disk changed"));
    }
    if source == before {
        return Err(bad("A2 seeded missing seed change"));
    }
    Ok(())
}

fn listing(paths: &str) -> Result<()> {
    if paths != "::/keep.json\n" {
        return Err(bad("A2 seeded duplicate or unexpected path"));
    }
    Ok(())
}

pub(crate) struct Seeded {
    pub(crate) label: &'static str,
    pub(crate) mode: &'static str,
    pub(crate) keep: &'static [u8],
    pub(crate) readonly: bool,
}
impl Seeded {
    pub(crate) fn run(
        &self,
        c: &Context,
        r: &mut Runner,
        m: &Manifest,
        machine: &Machine,
        source: &Path,
    ) -> Result<(u128, String)> {
        let source_sha = vm_fat::sha(source, r)?;
        let data = vm_storage::clone_sparse(source, r)?;
        let tools = |r: &mut Runner, mode| {
            vm_fat::tools_with_files(
                c,
                r,
                m,
                &data,
                FatCheck {
                    mode,
                    files: vec![Expected {
                        id: "keep",
                        path: "keep.json".into(),
                        bytes: self.keep.to_vec(),
                    }],
                    directories: vec![],
                },
            )
        };
        tools(r, "prepare")?;
        vm_fat::outside_unchanged(source, &data, m)?;
        let before = vm_fat::sha(&data, r)?;
        r.record(&format!(
            "a2_{}_input source={} sha256={source_sha} data={} prepared_sha256={before}",
            self.label,
            source.display(),
            data.display()
        ))?;
        // 两个专项都要求来宾自然关机，boot_workbench 已核对退出与 QMP 原因。
        let output = vm::boot_workbench(r, m, machine, source, &data, self.readonly, self.mode)?;
        let after = vm_fat::sha(&data, r)?;
        let source_after = vm_fat::sha(source, r)?;
        unchanged(&source_sha, &source_after, &before, &after)?;
        let readback = tools(r, "verify")?;
        listing(&fs::read_to_string(readback.join("paths.txt"))?)?;
        let boot = u128::from_be_bytes(boot_id(&output)?);
        Ok((boot, after))
    }
}

#[test]
fn both_whole_disks_and_the_unique_seed_path_are_required() {
    unchanged("source", "source", "seeded", "seeded").unwrap();
    assert!(unchanged("source", "altered", "seeded", "seeded").is_err());
    assert!(unchanged("source", "source", "seeded", "altered").is_err());
    assert!(unchanged("source", "source", "source", "source").is_err());
    listing("::/keep.json\n").unwrap();
    for paths in [
        "",
        "::/keep.json\n::/keep.json\n",
        "::/keep.json\n::/readonly.json\n",
    ] {
        assert!(listing(paths).is_err());
    }
}
