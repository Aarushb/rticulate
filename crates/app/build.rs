// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! Windows resource embedding: app icon plus a manifest enabling Common
//! Controls v6 (themed widgets), PerMonitorV2 DPI awareness, and UTF-8 as
//! the process code page, per the wxDragon packaging requirements. The
//! embed-manifest default already declares the Common-Controls v6
//! dependency; here we add DPI awareness and the UTF-8 code page.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = embed_manifest::new_manifest("rticulate.AppManifest")
        .dpi_awareness(embed_manifest::manifest::DpiAwareness::PerMonitorV2)
        .active_code_page(embed_manifest::manifest::ActiveCodePage::Utf8);
    let manifest_path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap())
        .join("rticulate.manifest");
    std::fs::write(&manifest_path, manifest.to_string()).unwrap();

    let mut res = winresource::WindowsResource::new();
    res.set_icon("resources/app.ico");
    res.set_manifest_file(manifest_path.to_str().unwrap());
    res.compile().expect("failed to compile Windows resources");
}
