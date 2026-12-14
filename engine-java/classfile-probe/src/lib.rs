//! # classfile-probe
//!
//! A real, small tool for the JVM research track (MTS-001 sections 7.2,
//! 14 "Parallel track — JVM research"): it parses the header of a Java
//! `.class` file and reports the class-file format version and the Java
//! version it requires.
//!
//! Why this exists: before the JVM track evaluates whether Ristretto (or
//! any Rust JVM) can execute the target Minecraft release, we must know
//! which class-file version that release ships. Ristretto's audited
//! coverage is Java 8–25 (class format 52–69); Minecraft 26.3 is built by
//! a Java 25 JDK (Horizon's own preparation step requires JDK 25), so
//! its classes are expected to be format 69 (Java 25) — inside Ristretto's
//! audited range, but **class-file compatibility alone is not a
//! compatibility claim** (see docs/engine-research/jvm-research-plan.md
//! for the full gates).

use serde::Serialize;

pub const MAGIC: u32 = 0xCAFEBABE;

#[derive(Debug, thiserror::Error)]
pub enum ClassFileError {
    #[error("not a class file (magic {magic:#x}, expected {expected:#x})")]
    NotAClassFile { magic: u32, expected: u32 },
    #[error("truncated class file: {0} bytes, need at least 10")]
    Truncated(usize),
}

/// The class-file header: everything before the constant pool body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ClassFileHeader {
    pub minor_version: u16,
    pub major_version: u16,
    pub constant_pool_count: u16,
}

/// Result enriched for the research gate.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ClassFileInfo {
    pub minor_version: u16,
    pub major_version: u16,
    pub constant_pool_count: u16,
    pub requires_java: u8,
    /// true when the format is within Ristretto's audited range (52..=69).
    pub within_ristretto_audited_range: bool,
}

/// Map a class-file major version onto the Java version that introduced
/// it. 45 = Java 1.1, 52 = Java 8, 69 = Java 25.
pub fn java_version(major: u16) -> u8 {
    if major >= 45 && major <= 69 {
        if major >= 50 {
            // 50 -> 6, 51 -> 7, 52 -> 8, ... 69 -> 25
            (major as u8) - 44
        } else {
            match major {
                45 => 1, // 1.1
                46 => 1, // 1.2
                47 => 1, // 1.3
                48 => 1, // 1.4
                49 => 5,
                _ => unreachable!(),
            }
        }
    } else {
        0 // unknown
    }
}

/// Parse the 10-byte header from the start of a `.class` file.
pub fn parse_header(bytes: &[u8]) -> Result<ClassFileHeader, ClassFileError> {
    if bytes.len() < 10 {
        return Err(ClassFileError::Truncated(bytes.len()));
    }
    let magic = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magic != MAGIC {
        return Err(ClassFileError::NotAClassFile {
            magic,
            expected: MAGIC,
        });
    }
    Ok(ClassFileHeader {
        minor_version: u16::from_be_bytes([bytes[4], bytes[5]]),
        major_version: u16::from_be_bytes([bytes[6], bytes[7]]),
        constant_pool_count: u16::from_be_bytes([bytes[8], bytes[9]]),
    })
}

/// Parse and enrich.
pub fn probe(bytes: &[u8]) -> Result<ClassFileInfo, ClassFileError> {
    let header = parse_header(bytes)?;
    let requires = java_version(header.major_version);
    Ok(ClassFileInfo {
        minor_version: header.minor_version,
        major_version: header.major_version,
        constant_pool_count: header.constant_pool_count,
        requires_java: requires,
        within_ristretto_audited_range: (52..=69).contains(&header.major_version),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(major: u16, minor: u16, cp: u16) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&MAGIC.to_be_bytes());
        b.extend_from_slice(&minor.to_be_bytes());
        b.extend_from_slice(&major.to_be_bytes());
        b.extend_from_slice(&cp.to_be_bytes());
        b
    }

    #[test]
    fn parses_java_25_class_header() {
        let info = probe(&fixture(69, 0, 15)).unwrap();
        assert_eq!(info.major_version, 69);
        assert_eq!(info.requires_java, 25);
        assert!(info.within_ristretto_audited_range);
    }

    #[test]
    fn parses_java_8_class_header() {
        let info = probe(&fixture(52, 0, 9)).unwrap();
        assert_eq!(info.requires_java, 8);
        assert!(info.within_ristretto_audited_range);
    }

    #[test]
    fn java_27_class_is_outside_audited_range() {
        // future format (major 71 = Java 27): parseable, flagged out of range
        let info = probe(&fixture(71, 0, 5)).unwrap();
        assert!(!info.within_ristretto_audited_range);
        assert_eq!(info.requires_java, 0, "unknown future version");
    }

    #[test]
    fn wrong_magic_is_rejected_cleanly() {
        let mut b = fixture(69, 0, 5);
        b[0] = 0xBA;
        assert!(matches!(
            probe(&b),
            Err(ClassFileError::NotAClassFile { .. })
        ));
    }

    #[test]
    fn truncated_input_is_rejected_cleanly() {
        assert!(matches!(
            probe(&[0xCA, 0xFE, 0xBA]),
            Err(ClassFileError::Truncated(3))
        ));
    }
}
