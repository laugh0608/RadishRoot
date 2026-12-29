//! 固定字库字形独立校验。只比较受检文字位置，不依赖工作台自报的文本。
use super::{Ppm, Result, bad, scenario};
use scenario::Case;
use std::fmt::Write;

// embedded-graphics 0.8.2 fonts/src/10x20.bdf 中 ASCII 32..126 的逐格 FNV-1a。
// 逐行从高位读取 10 个二值像素，忽略 BDF 行尾填充，算法与 Ppm::glyph_mask 一致。
#[rustfmt::skip]
const BDF: [u64;95] = [
    0x37027190f725c8c5, 0xa9a99bd1f842f3fd, 0x5531ecb01a433c87, 0xb35e8e88a49307fd, 0xec10206d2f28c43f,
    0xf062ca8fe3a0b075, 0x335619affebbe711, 0xce67cd4c1a998074, 0xa949c99c6eca0133, 0x679e7f57e3e775e3,
    0xe9af0b4459297945, 0xb088529949b54419, 0x9000108643fc07d0, 0xe016db8456c7385d, 0x95096728f7c8c646,
    0x113f04070b852255, 0x8b8cb39ea2f082bd, 0x7a456e808ad7384e, 0x76bd8e67b4ddc298, 0x245a4e700b420cce,
    0x7f8c647606c5c13d, 0x0fba14f8a229f6e1, 0xb12ab610ec11ae16, 0x2c06746cecdddc6d, 0x683863be974330c1,
    0x64a835537d1ef0c8, 0x0141f381fa02a855, 0x346b6a3887ed7d58, 0x3c6dd31e451ba163, 0x871e60b243041f35,
    0xd9f36610cf4398b3, 0x80539d8ae263dd03, 0x91d8871e16cf9f8d, 0xfb94809634aae37b, 0x7657fc2f7a405a76,
    0x42d2df5e0caed09f, 0xa55e36fb0263ba35, 0x11badc405af214fb, 0x3571361427daa0b1, 0x2ff6f0125cfc06e5,
    0xb20487e89f26f0ed, 0x3e75de0e74088423, 0x1b6887e6b47595b6, 0x70deade1ca7f9d5e, 0x9704d7d3fde5aba5,
    0xb336f11b7cfe1531, 0x8a03c7260b90f3ad, 0x18f5ebbc0939c431, 0x96adbcbd8b2861af, 0x70c4d9f2f454c700,
    0xf57c6ffdcda86e8d, 0x2d32889cd6291995, 0xa4392135c8f54975, 0x03f947f40303a329, 0x84b14b0c12e572a3,
    0x873d9093b15d2d05, 0x22c2b5d4e311453f, 0xf0c2f2a2053a7833, 0x95a265cc6f322d83, 0x10b4b874fae781df,
    0xbf68ef73a7e210d5, 0x39a3d1cab72152ff, 0xb19e367a2bd16c1b, 0x02d6f4a4eaad0a22, 0x3cbb7dcccd0da8cb,
    0xe5af8ebbc28226a3, 0x1626c636691734bb, 0x1607615380de8af5, 0x020bb7e1180a7feb, 0xecc6ada9f3fc0e4e,
    0x86db5fa8827b10d9, 0xf3b772eeeee16513, 0xf314ce8c0c175b79, 0xb6b78707cde16cf1, 0x2afaf9a684d41248,
    0xe97d05397390dc04, 0xeaf2882ad53130ef, 0xe5b9d978b33ad5c6, 0x48e47d0b90c88593, 0x36fac22c024d83f5,
    0x3c3794cfa536d8ad, 0xb3aeb2b600c3536d, 0x2358e5079965f1ee, 0x1ae4b46f8c9d3e31, 0x6caed8fe61f58dcf,
    0xfe55e13c2072dd33, 0x68f8eef8b65099a1, 0xbc9e053e83aedbe7, 0x0bb4b69e61d79d41, 0xd180e6bb019090cd,
    0xbf24f457380b3a45, 0xe1b003d6b1374f2d, 0x3c209bf803fe1c87, 0xaf2c8912d45eabed, 0x79673bd8d981b301,
];

fn expected(case: Case, name: &str, bytes: u64) -> Vec<u64> {
    let mut text = String::new();
    for &(_, _, label) in case.probes(name) {
        text.push_str(label);
        if label == scenario::file_sync::BYTES {
            write!(text, "{bytes:<5}").unwrap();
        }
    }
    text.bytes().map(|b| BDF[(b - 32) as usize]).collect()
}

pub(super) fn check(case: Case, name: &str, bytes: u64, actual: &[u64]) -> Result<()> {
    if expected(case, name, bytes) != actual {
        return Err(bad(format!("A2 target, failure or detail glyphs: {name}")));
    }
    Ok(())
}

pub(super) fn guest(case: Case, image: &Ppm, name: &str, bytes: u64) -> Result<()> {
    let mut actual = vec![];
    for &(x, y, label) in case.probes(name) {
        let color = scenario::ink(name, y);
        for col in 0..scenario::columns(label) {
            actual.push(image.glyph_mask(x + col * 10, y, " ", color)?);
        }
    }
    check(case, name, bytes, &actual)
}

#[test]
fn startup_file_details_and_volume_banner_are_not_interchangeable() {
    for name in [
        "workbench-initial",
        "startup-denied",
        "startup-file",
        "startup-original",
    ] {
        let no_volume = expected(Case::NoVolume, name, 0);
        let mount = expected(Case::MountFailure, name, 0);
        assert!(check(Case::MountFailure, name, 0, &no_volume).is_err());
        assert!(check(Case::NoVolume, name, 0, &mount).is_err());
    }
    let first = expected(Case::NoVolume, "startup-file", 0);
    assert!(check(Case::NoVolume, "startup-terminal", 0, &first).is_err());
}

#[test]
fn displayed_bytes_must_match_the_measured_effect() {
    let mut digits = expected(Case::FileSync, "fs-detail", 1234);
    check(Case::FileSync, "fs-detail", 1234, &digits).unwrap();
    assert!(check(Case::FileSync, "fs-detail", 12345, &digits).is_err());
    assert!(check(Case::FileSync, "fs-detail", 4321, &digits).is_err());
    digits[0] ^= 1;
    assert!(check(Case::FileSync, "fs-detail", 1234, &digits).is_err());
    assert!(
        check(
            Case::FileSync,
            "fs-offline",
            1234,
            &expected(Case::FileSync, "fs-failed", 1234)
        )
        .is_err()
    );
}

#[test]
fn readonly_status_and_target_masks_are_distinct() {
    let denied = expected(Case::ReadOnly, "ro-denied", 0);
    let mut target = expected(Case::ReadOnly, "ro-target", 0);
    assert!(!target.is_empty() && !denied.is_empty());
    assert!(check(Case::ReadOnly, "ro-cancel-target", 0, &target).is_err());
    assert!(
        check(
            Case::ReadOnly,
            "ro-denied",
            0,
            &expected(Case::FileSync, "fs-offline", 0)
        )
        .is_err()
    );
    target[0] ^= 1;
    assert!(check(Case::ReadOnly, "ro-target", 0, &target).is_err());
}
