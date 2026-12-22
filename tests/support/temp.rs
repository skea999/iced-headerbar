// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 skea999
//! Shared temporary-directory helpers for integration tests.

use std::fs;
use std::path::PathBuf;

/// Create a clean directory under Cargo's target temp root.
pub fn case_dir(namespace: &str, name: &str) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(namespace)
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create case directory");
    directory
}
