//! The one-time downloads that the typing engines need, and where they live.
//!
//! Each item is a set of files pinned by size and SHA-256, fetched from their
//! publishers (with Benchtop's `models-v1` release as the fallback where it keeps
//! a copy), or imported from a folder for computers without internet. Dictionary
//! items are compiled once into the compact tables the engines read
//! (`ut-pinyin`, `ut-kana`). Everything lives in the folder chosen in the setup;
//! removing an item's folder removes it.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

/// Benchtop's release that mirrors the ONNX Runtime and IndicXlit files.
pub const MIRROR: &str =
    "https://github.com/asrivastava-curatorial-ws/benchtop/releases/download/models-v1/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Archive {
    None,
    Zip,
    // uv and Java for Linux and macOS come as .tar.gz.
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    TarGz,
}

/// One downloaded file, and which files to keep from it when it is an archive
/// (archive member suffix → stored name).
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub file: &'static str,
    pub urls: &'static [&'static str],
    pub sha256: &'static str,
    pub size: u64,
    pub archive: Archive,
    #[serde(skip)]
    pub keep: &'static [(&'static str, &'static str)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// ONNX Runtime, which runs IndicXlit.
    Runtime,
    /// IndicXlit: Indian languages typed as they sound.
    Xlit,
    /// Rime's Pinyin dictionaries, compiled for `ut-pinyin`.
    Simplified,
    Traditional,
    /// Mozc's dictionary, compiled for `ut-kana`.
    Japanese,
    /// A program the translation setup uses (uv); not listed with the models.
    Tool,
    /// A Hunspell dictionary (cleaned up into dictionary.aff and dictionary.dic).
    Spelling,
    /// The Java runtime that runs LanguageTool.
    Java,
    /// LanguageTool, the grammar checker (a Java server on this computer).
    Grammar,
}

impl Kind {
    /// Typing models (the first Setup card), as against spelling, grammar and tools.
    pub fn is_typing(self) -> bool {
        matches!(
            self,
            Kind::Runtime | Kind::Xlit | Kind::Simplified | Kind::Traditional | Kind::Japanese
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: &'static str,
    pub kind: Kind,
    pub name: &'static str,
    pub description: &'static str,
    pub languages: &'static str,
    pub licence: &'static str,
    pub homepage: &'static str,
    pub parts: &'static [Part],
    /// Bytes on disk once installed (about).
    pub installed_size: u64,
}

/// Bumped when a compiled table's format changes, so older installs are offered again.
const FORMATS: &[(&str, u32)] = &[
    ("zh-hans", 1),
    ("zh-hant", 1),
    ("ja", 1),
    ("indicxlit", 1),
    ("runtime", 1),
];

fn format_of(id: &str) -> u32 {
    FORMATS
        .iter()
        .find(|(item, _)| *item == id)
        .map(|(_, format)| *format)
        .unwrap_or(1)
}

macro_rules! mirror {
    ($file:literal) => {
        concat!(
            "https://github.com/asrivastava-curatorial-ws/benchtop/releases/download/models-v1/",
            $file
        )
    };
}

// ONNX Runtime 1.22.0 from Microsoft's Python packages on PyPI (each wheel is a zip holding
// the C library), as Benchtop downloads it; Benchtop's mirror keeps copies.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const RUNTIME: Part = Part {
    file: "onnxruntime-1.22.0-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
    urls: &[
        "https://files.pythonhosted.org/packages/8c/60/16d219b8868cc8e8e51a68519873bdb9f5f24af080b62e917a13fff9989b/onnxruntime-1.22.0-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
        mirror!("onnxruntime-1.22.0-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl"),
    ],
    sha256: "6964a975731afc19dc3418fad8d4e08c48920144ff590149429a5ebe0d15fb3c",
    size: 16_406_377,
    archive: Archive::Zip,
    keep: &[("onnxruntime/capi/libonnxruntime.so.1.22.0", "libonnxruntime.so")],
};

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const RUNTIME: Part = Part {
    file: "onnxruntime-1.22.0-cp312-cp312-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl",
    urls: &[
        "https://files.pythonhosted.org/packages/03/79/36f910cd9fc96b444b0e728bba14607016079786adf032dae61f7c63b4aa/onnxruntime-1.22.0-cp312-cp312-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl",
        mirror!("onnxruntime-1.22.0-cp312-cp312-manylinux_2_27_aarch64.manylinux_2_28_aarch64.whl"),
    ],
    sha256: "c8601128eaef79b636152aea76ae6981b7c9fc81a618f584c15d78d42b310f1c",
    size: 14_443_220,
    archive: Archive::Zip,
    keep: &[("onnxruntime/capi/libonnxruntime.so.1.22.0", "libonnxruntime.so")],
};

#[cfg(target_os = "windows")]
const RUNTIME: Part = Part {
    file: "onnxruntime-1.22.0-cp312-cp312-win_amd64.whl",
    urls: &[
        "https://files.pythonhosted.org/packages/36/b4/3f1c71ce1d3d21078a6a74c5483bfa2b07e41a8d2b8fb1e9993e6a26d8d3/onnxruntime-1.22.0-cp312-cp312-win_amd64.whl",
        mirror!("onnxruntime-1.22.0-cp312-cp312-win_amd64.whl"),
    ],
    sha256: "c0d534a43d1264d1273c2d4f00a5a588fa98d21117a3345b7104fa0bbcaadb9a",
    size: 12_692_233,
    archive: Archive::Zip,
    keep: &[
        ("onnxruntime/capi/onnxruntime.dll", "onnxruntime.dll"),
        ("onnxruntime/capi/onnxruntime_providers_shared.dll", "onnxruntime_providers_shared.dll"),
    ],
};

#[cfg(target_os = "macos")]
const RUNTIME: Part = Part {
    file: "onnxruntime-1.22.0-cp312-cp312-macosx_13_0_universal2.whl",
    urls: &[
        "https://files.pythonhosted.org/packages/4d/de/9162872c6e502e9ac8c99a98a8738b2fab408123d11de55022ac4f92562a/onnxruntime-1.22.0-cp312-cp312-macosx_13_0_universal2.whl",
        mirror!("onnxruntime-1.22.0-cp312-cp312-macosx_13_0_universal2.whl"),
    ],
    sha256: "f3c0380f53c1e72a41b3f4d6af2ccc01df2c17844072233442c3a7e74851ab97",
    size: 34_298_046,
    archive: Archive::Zip,
    keep: &[("onnxruntime/capi/libonnxruntime.1.22.0.dylib", "libonnxruntime.dylib")],
};

/// The ONNX Runtime library inside the runtime folder.
#[cfg(target_os = "windows")]
pub const RUNTIME_LIBRARY: &str = "onnxruntime.dll";
#[cfg(target_os = "macos")]
pub const RUNTIME_LIBRARY: &str = "libonnxruntime.dylib";
#[cfg(target_os = "linux")]
pub const RUNTIME_LIBRARY: &str = "libonnxruntime.so";

/// The IndicXlit files as 1.2.0 shipped them (pinned to its commit), with Benchtop's copies.
macro_rules! xlit {
    ($file:literal) => {
        concat!(
            "https://raw.githubusercontent.com/asrivastava-curatorial-ws/universal-transliterator/18d854632d3cf9507c41d1c9690e180961536517/resources/indic/models/",
            $file
        )
    };
}

const XLIT_PARTS: &[Part] = &[
    Part {
        file: "indicxlit_encoder.onnx",
        urls: &[
            xlit!("indicxlit_encoder.onnx"),
            mirror!("indicxlit_encoder.onnx"),
        ],
        sha256: "468cfd76d779ec3bebcc7aa10f852b7f66de2c5133feba3537d18496db58c6c0",
        size: 20_225_148,
        archive: Archive::None,
        keep: &[],
    },
    Part {
        file: "indicxlit_decoder_v2.onnx",
        urls: &[
            xlit!("indicxlit_decoder_v2.onnx"),
            mirror!("indicxlit_decoder_v2.onnx"),
        ],
        sha256: "b811bcad8521849f17c7a02997465093639d7bbc76fae49c1b137b8f72df8f83",
        size: 28_241_504,
        archive: Archive::None,
        keep: &[],
    },
    Part {
        file: "vocab.json",
        urls: &[xlit!("vocab.json"), mirror!("vocab.json")],
        sha256: "f711ffc2b2ab97e85486798beb8b344ff80b48692aef46557f40c600df1dc697",
        size: 9_657,
        archive: Archive::None,
        keep: &[],
    },
];

macro_rules! rime {
    ($repo:literal, $commit:literal, $file:literal) => {
        concat!(
            "https://raw.githubusercontent.com/rime/",
            $repo,
            "/",
            $commit,
            "/",
            $file
        )
    };
}

const SIMPLIFIED_PARTS: &[Part] = &[Part {
    file: "pinyin_simp.dict.yaml",
    urls: &[rime!(
        "rime-pinyin-simp",
        "615f87326eb3a03bc529c1e0c63b2f6bd30fa456",
        "pinyin_simp.dict.yaml"
    )],
    sha256: "e341598343a0f0f2035bb1aafc34a7f3bb7887deeecb3f60796262aaa2983e6b",
    size: 1_266_216,
    archive: Archive::None,
    keep: &[],
}];

const TRADITIONAL_PARTS: &[Part] = &[
    Part {
        file: "luna_pinyin.dict.yaml",
        urls: &[rime!(
            "rime-luna-pinyin",
            "f37b542c8cc41e79682e5e3040154ce6e3f17ff8",
            "luna_pinyin.dict.yaml"
        )],
        sha256: "c58691039241a9e361c829b44bca28275e46bb27b75c0fdeaad68defc4e10396",
        size: 890_072,
        archive: Archive::None,
        keep: &[],
    },
    Part {
        file: "essay.txt",
        urls: &[rime!(
            "rime-essay",
            "231c194e114d0cdd33cb8efb436d31faac55b8bc",
            "essay.txt"
        )],
        sha256: "ac9888ed1c3f874b07b1f7e2da1097cc31ad7bfc8b06a6fdf595a62db1f8b72b",
        size: 5_884_770,
        archive: Archive::None,
        keep: &[],
    },
];

macro_rules! mozc {
    ($file:literal) => {
        concat!(
            "https://raw.githubusercontent.com/google/mozc/12158a2d9f822f9ce259e8bd95925b6d886654f0/src/data/dictionary_oss/",
            $file
        )
    };
}

macro_rules! mozc_part {
    ($file:literal, $size:literal, $sha:literal) => {
        Part {
            file: $file,
            urls: &[mozc!($file)],
            sha256: $sha,
            size: $size,
            archive: Archive::None,
            keep: &[],
        }
    };
}

const JAPANESE_PARTS: &[Part] = &[
    mozc_part!(
        "dictionary00.txt",
        7_116_989,
        "5b81c3daccdb4cd61606d61f136ed1f553df64ffde3f3ebcb586e389fb298f83"
    ),
    mozc_part!(
        "dictionary01.txt",
        6_379_446,
        "1cc98c17fb138adacfa380074519923b3509fa6b153eb2bb71ca0889e090c80a"
    ),
    mozc_part!(
        "dictionary02.txt",
        6_494_587,
        "5541d559213a80dfd63c81b1e6976f20d5321342103cdb1e3b8aeb727fb4f99f"
    ),
    mozc_part!(
        "dictionary03.txt",
        7_372_198,
        "2f40116c3fc09edea0989f2856f556a34d25f1cc239b56e7243e175c30290a8f"
    ),
    mozc_part!(
        "dictionary04.txt",
        5_353_550,
        "1b08889c527afc3dad403f89452d1fc60187fed8131eb1101ffadb0ecb82bc9a"
    ),
    mozc_part!(
        "dictionary05.txt",
        5_285_824,
        "614b4b8246173e68d80bfaae897dfb4990eac3ee9c8bb2eedc3c1f2a3d681d00"
    ),
    mozc_part!(
        "dictionary06.txt",
        5_342_760,
        "f22dd6184e46e49ec302b42746626af3d4e0ecd269b3b96316e57343af777c34"
    ),
    mozc_part!(
        "dictionary07.txt",
        5_296_651,
        "d05ecfb3d4e4ae721637dba56ff63057255ebb8e350b0e2996796df9323a5755"
    ),
    mozc_part!(
        "dictionary08.txt",
        4_859_395,
        "b5446c22b68efed2f8b070abd8b127d352a74c21398e59ab40dbf5b4f8ae8906"
    ),
    mozc_part!(
        "dictionary09.txt",
        6_656_826,
        "1258bf824c44186917a6501884f336b7c04aad1983e7d7e60573800ef39aa886"
    ),
    mozc_part!(
        "connection_single_column.txt",
        36_432_016,
        "07aa59453223ecbff74739b5219da7bfdc6a3691a6f8a13a56fc2d4d509432c5"
    ),
    mozc_part!(
        "id.def",
        151_747,
        "07a05a268c3783b7e02b36e4aa591555a2dd19a1f3c93891576740761c154f2d"
    ),
];

/// The compiled tables, by item.
pub const SIMPLIFIED_TABLE: &str = "zh-hans.utdict";
pub const TRADITIONAL_TABLE: &str = "zh-hant.utdict";
pub const JAPANESE_TABLE: &str = "ja.utdict";

const RUNTIME_PARTS: &[Part] = &[RUNTIME];

/// The typing models.
pub const TYPING_ITEMS: &[Item] = &[
    Item {
        id: "runtime",
        kind: Kind::Runtime,
        name: "ONNX Runtime 1.22",
        description: "Runs the IndicXlit model on this computer's processor.",
        languages: "Needed for AI typing in Indian languages",
        licence: "MIT",
        homepage: "https://onnxruntime.ai/",
        parts: RUNTIME_PARTS,
        installed_size: 22_000_000,
    },
    Item {
        id: "indicxlit",
        kind: Kind::Xlit,
        name: "IndicXlit (AI4Bharat)",
        description: "Typing by sound in Indian scripts: natural, inconsistent spelling works, with alternatives for every word.",
        languages: "21 Indian languages, from Assamese to Urdu",
        licence: "MIT",
        homepage: "https://github.com/AI4Bharat/IndicXlit",
        parts: XLIT_PARTS,
        installed_size: 48_476_309,
    },
    Item {
        id: "zh-hans",
        kind: Kind::Simplified,
        name: "Mandarin, simplified (Rime Pinyin)",
        description: "Pinyin to simplified characters, with words and frequencies from Rime's pinyin_simp.",
        languages: "Chinese (simplified)",
        licence: "Apache-2.0 (Rime data)",
        homepage: "https://github.com/rime/rime-pinyin-simp",
        parts: SIMPLIFIED_PARTS,
        installed_size: 1_700_000,
    },
    Item {
        id: "zh-hant",
        kind: Kind::Traditional,
        name: "Mandarin, traditional (Rime Luna Pinyin)",
        description: "Pinyin to traditional characters, with Rime's Luna Pinyin and the word frequencies of rime-essay.",
        languages: "Chinese (traditional)",
        licence: "LGPL-3.0 (Rime data)",
        homepage: "https://github.com/rime/rime-luna-pinyin",
        parts: TRADITIONAL_PARTS,
        installed_size: 15_500_000,
    },
    Item {
        id: "ja",
        kind: Kind::Japanese,
        name: "Japanese (Mozc dictionary)",
        description: "Kana to kanji, phrase by phrase, from the open-source dictionary of Google's Mozc.",
        languages: "Japanese",
        licence: "BSD-3-Clause, the IPAdic licence and public domain (Mozc data)",
        homepage: "https://github.com/google/mozc",
        parts: JAPANESE_PARTS,
        installed_size: 64_000_000,
    },
];

// Eclipse Temurin 21 (Adoptium), the Java runtime for LanguageTool, from Adoptium's releases
// on GitHub; the sums are Adoptium's own .sha256.txt files.
macro_rules! temurin {
    ($file:literal) => {
        concat!(
            "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13%2B9/",
            $file
        )
    };
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const JAVA_PARTS: &[Part] = &[Part {
    file: "OpenJDK21U-jre_x64_linux_hotspot_21.0.13_9.tar.gz",
    urls: &[temurin!(
        "OpenJDK21U-jre_x64_linux_hotspot_21.0.13_9.tar.gz"
    )],
    sha256: "a535a1df9c6284d9618872984e026ae0352d1f7e9e0605425c0e6114f47351dd",
    size: 52_181_297,
    archive: Archive::TarGz,
    keep: &[],
}];
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const JAVA_PARTS: &[Part] = &[Part {
    file: "OpenJDK21U-jre_aarch64_linux_hotspot_21.0.13_9.tar.gz",
    urls: &[temurin!(
        "OpenJDK21U-jre_aarch64_linux_hotspot_21.0.13_9.tar.gz"
    )],
    sha256: "b1734db7ade49c3f6acc6ae06233b8c2dd90e3e2f00f67000ae1c972aaa64d8c",
    size: 51_266_660,
    archive: Archive::TarGz,
    keep: &[],
}];
#[cfg(target_os = "windows")]
const JAVA_PARTS: &[Part] = &[Part {
    file: "OpenJDK21U-jre_x64_windows_hotspot_21.0.13_9.zip",
    urls: &[temurin!("OpenJDK21U-jre_x64_windows_hotspot_21.0.13_9.zip")],
    sha256: "2332c0b4cff6bed722da3567c91d5e47568bcba863fa4945d0a8d6fc76158628",
    size: 49_106_397,
    archive: Archive::Zip,
    keep: &[],
}];
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const JAVA_PARTS: &[Part] = &[Part {
    file: "OpenJDK21U-jre_x64_mac_hotspot_21.0.13_9.tar.gz",
    urls: &[temurin!("OpenJDK21U-jre_x64_mac_hotspot_21.0.13_9.tar.gz")],
    sha256: "c909674b1c10c261b9a3fb7e9c0efebd303e33f88a4fe84be7135b5e2d711f89",
    size: 41_902_098,
    archive: Archive::TarGz,
    keep: &[],
}];
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const JAVA_PARTS: &[Part] = &[Part {
    file: "OpenJDK21U-jre_aarch64_mac_hotspot_21.0.13_9.tar.gz",
    urls: &[temurin!(
        "OpenJDK21U-jre_aarch64_mac_hotspot_21.0.13_9.tar.gz"
    )],
    sha256: "225bab0a09491ef06835488cd942f5d2befa9a0410a2484f0c8bbcf7506ec09a",
    size: 47_935_740,
    archive: Archive::TarGz,
    keep: &[],
}];

/// The Java program inside the unpacked runtime.
#[cfg(target_os = "windows")]
pub const JAVA_BINARY: &str = "jdk-21.0.13+9-jre/bin/java.exe";
#[cfg(target_os = "macos")]
pub const JAVA_BINARY: &str = "jdk-21.0.13+9-jre/Contents/Home/bin/java";
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
pub const JAVA_BINARY: &str = "jdk-21.0.13+9-jre/bin/java";

// LanguageTool 6.8, the standalone package as published on Maven Central (the zip that
// languagetool.org builds); its SHA-512 matches Gentoo's manifest for the same file.
const LANGUAGETOOL_PARTS: &[Part] = &[Part {
    file: "languagetool-standalone-6.8.zip",
    urls: &[
        "https://repo1.maven.org/maven2/org/languagetool/languagetool-standalone/6.8/languagetool-standalone-6.8.zip",
        "https://repo.maven.apache.org/maven2/org/languagetool/languagetool-standalone/6.8/languagetool-standalone-6.8.zip",
    ],
    sha256: "f04aecf37e35ef17d44b336da9668a5a3a871edd14bd83a766a7e110b9ebcd21",
    size: 258_509_167,
    archive: Archive::Zip,
    keep: &[],
}];

/// LanguageTool's HTTP server, inside the unpacked package.
pub const LANGUAGETOOL_SERVER: &str = "LanguageTool-6.8/languagetool-server.jar";

/// Grammar checking: the Java runtime and LanguageTool.
pub const GRAMMAR_ITEMS: &[Item] = &[
    Item {
        id: "java",
        kind: Kind::Java,
        name: "Java 21 runtime (Eclipse Temurin)",
        description: "Runs LanguageTool on this computer. Used only by the grammar checker.",
        languages: "Needed for LanguageTool",
        licence: "GPL-2.0 with the Classpath Exception",
        homepage: "https://adoptium.net/",
        parts: JAVA_PARTS,
        installed_size: 160_000_000,
    },
    Item {
        id: "languagetool",
        kind: Kind::Grammar,
        name: "LanguageTool 6.8",
        description: "Grammar, style and spelling checks in a server on this computer, started when you check and stopped when the app closes.",
        languages: "English, German, French, Spanish, Portuguese, Italian, Dutch, Polish, Russian, Ukrainian, Belarusian, Greek, Arabic, Persian, Tamil, Japanese, Chinese and more",
        licence: "LGPL-2.1-or-later",
        homepage: "https://languagetool.org/",
        parts: LANGUAGETOOL_PARTS,
        installed_size: 414_000_000,
    },
];

/// Every downloadable item: typing models, spelling dictionaries, then grammar.
pub fn items() -> &'static [Item] {
    static ALL: OnceLock<Vec<Item>> = OnceLock::new();
    ALL.get_or_init(|| {
        TYPING_ITEMS
            .iter()
            .chain(crate::catalogue::spelling::SPELLING_ITEMS)
            .chain(GRAMMAR_ITEMS)
            .copied()
            .collect()
    })
}

/// The ids of one group: "typing", "spelling" or "grammar".
pub fn group(name: &str) -> Option<Vec<&'static Item>> {
    let wanted: fn(&Item) -> bool = match name {
        "typing" => |item| item.kind.is_typing(),
        "spelling" => |item| item.kind == Kind::Spelling,
        "grammar" => |item| matches!(item.kind, Kind::Java | Kind::Grammar),
        "all" => |_| true,
        _ => return None,
    };
    Some(items().iter().filter(|item| wanted(item)).collect())
}

// uv (Astral, MIT or Apache-2.0) sets up the translation models: it fetches its own Python
// and installs the packages into the translation folder (indic.rs). Pinned as in Benchtop.
macro_rules! uv_item {
    ($file:literal, $sha:literal, $size:literal, $archive:expr, $member:literal, $stored:literal) => {
        Item {
            id: "uv",
            kind: Kind::Tool,
            name: "uv",
            description: "Sets up Python and the packages the translation models need, inside the translation folder.",
            languages: "",
            licence: "MIT or Apache-2.0",
            homepage: "https://github.com/astral-sh/uv",
            parts: &[Part {
                file: $file,
                urls: &[concat!("https://github.com/astral-sh/uv/releases/download/0.9.5/", $file), mirror!($file)],
                sha256: $sha,
                size: $size,
                archive: $archive,
                keep: &[($member, $stored)],
            }],
            installed_size: 50_000_000,
        }
    };
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const UV: Option<Item> = Some(uv_item!(
    "uv-x86_64-unknown-linux-gnu.tar.gz",
    "2cf10babba653310606f8b49876cfb679928669e7ddaa1fb41fb00ce73e64f66",
    21_370_871,
    Archive::TarGz,
    "uv-x86_64-unknown-linux-gnu/uv",
    "uv"
));
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const UV: Option<Item> = Some(uv_item!(
    "uv-aarch64-unknown-linux-gnu.tar.gz",
    "9db0c2f6683099f86bfeea47f4134e915f382512278de95b2a0e625957594ff3",
    20_199_463,
    Archive::TarGz,
    "uv-aarch64-unknown-linux-gnu/uv",
    "uv"
));
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
const UV: Option<Item> = Some(uv_item!(
    "uv-x86_64-pc-windows-msvc.zip",
    "515dc53d7553f1357d0abc1f70acd921fbb9e30230b1d9a08737236daa6ee920",
    20_760_405,
    Archive::Zip,
    "uv.exe",
    "uv.exe"
));
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const UV: Option<Item> = Some(uv_item!(
    "uv-aarch64-apple-darwin.tar.gz",
    "dc098ff224d78ed418e121fd374f655949d2c7031a70f6f6604eaf016a130433",
    18_341_942,
    Archive::TarGz,
    "uv-aarch64-apple-darwin/uv",
    "uv"
));
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const UV: Option<Item> = Some(uv_item!(
    "uv-x86_64-apple-darwin.tar.gz",
    "58b1d4a25aa8ff99147c2550b33dcf730207fe7e0f9a0d5d36a1bbf36b845aca",
    19_689_319,
    Archive::TarGz,
    "uv-x86_64-apple-darwin/uv",
    "uv"
));
#[cfg(not(any(
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ),
    all(target_os = "windows", target_arch = "x86_64"),
    target_os = "macos"
)))]
const UV: Option<Item> = None;

static UV_ITEM: Option<Item> = UV;

/// uv for this platform, if Astral builds it here.
pub fn uv_item() -> Option<&'static Item> {
    UV_ITEM.as_ref()
}

pub fn find(id: &str) -> Option<&'static Item> {
    items().iter().find(|item| item.id == id)
}

/// The files an installed item keeps.
pub fn stored_files(item: &Item) -> Vec<&'static str> {
    match item.kind {
        Kind::Runtime | Kind::Tool => item
            .parts
            .iter()
            .flat_map(|part| part.keep.iter().map(|(_, stored)| *stored))
            .collect(),
        Kind::Xlit => item.parts.iter().map(|part| part.file).collect(),
        Kind::Simplified => vec![SIMPLIFIED_TABLE],
        Kind::Traditional => vec![TRADITIONAL_TABLE],
        Kind::Japanese => vec![JAPANESE_TABLE],
        Kind::Spelling => vec![SPELLING_AFF, SPELLING_DIC],
        Kind::Java => vec![JAVA_BINARY],
        Kind::Grammar => vec![LANGUAGETOOL_SERVER],
    }
}

/// The cleaned-up Hunspell files of an installed dictionary.
pub const SPELLING_AFF: &str = "dictionary.aff";
pub const SPELLING_DIC: &str = "dictionary.dic";

pub fn download_size(item: &Item) -> u64 {
    item.parts.iter().map(|part| part.size).sum()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub id: String,
    /// downloading, checking, unpacking, compiling, done, error or cancelled.
    pub stage: &'static str,
    pub received: u64,
    pub total: u64,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemStatus {
    #[serde(flatten)]
    pub item: Item,
    pub installed: bool,
    pub download_size: u64,
    pub folder: String,
    pub files: Vec<String>,
}

pub struct Store {
    pub root: PathBuf,
    cancelled: Mutex<HashSet<String>>,
    busy: Mutex<HashSet<String>>,
}

const CANCELLED: &str = "cancelled";

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Store {
            root,
            cancelled: Mutex::new(HashSet::new()),
            busy: Mutex::new(HashSet::new()),
        }
    }

    pub fn folder(&self, item: &Item) -> PathBuf {
        self.root.join(item.id)
    }

    fn marker(&self, item: &Item) -> PathBuf {
        self.folder(item).join(".installed")
    }

    fn marker_text(item: &Item) -> String {
        let sums: Vec<&str> = item.parts.iter().map(|part| part.sha256).collect();
        format!("{} {}\n", format_of(item.id), sums.join(" "))
    }

    pub fn is_installed(&self, item: &Item) -> bool {
        let folder = self.folder(item);
        fs::read_to_string(self.marker(item))
            .map(|text| text == Self::marker_text(item))
            .unwrap_or(false)
            && stored_files(item)
                .iter()
                .all(|file| folder.join(file).is_file())
    }

    /// Path of a file of an installed item.
    pub fn file(&self, id: &str, name: &str) -> Option<PathBuf> {
        let item = find(id)?;
        self.is_installed(item)
            .then(|| self.folder(item).join(name))
    }

    pub fn status(&self) -> Vec<ItemStatus> {
        items()
            .iter()
            .map(|item| ItemStatus {
                item: *item,
                installed: self.is_installed(item),
                download_size: download_size(item),
                folder: self.folder(item).display().to_string(),
                files: item
                    .parts
                    .iter()
                    .map(|part| part.file.to_string())
                    .collect(),
            })
            .collect()
    }

    pub fn remove(&self, item: &Item) -> io::Result<()> {
        let folder = self.folder(item);
        if folder.exists() {
            fs::remove_dir_all(folder)?;
        }
        Ok(())
    }

    pub fn cancel(&self, id: &str) {
        self.cancelled
            .lock()
            .expect("cancel list")
            .insert(id.to_string());
    }

    fn take_cancel(&self, id: &str) -> bool {
        self.cancelled.lock().expect("cancel list").remove(id)
    }

    /// Marks an item busy; false when it already is.
    fn claim(&self, id: &str) -> bool {
        self.busy.lock().expect("busy list").insert(id.to_string())
    }

    fn release(&self, id: &str) {
        self.busy.lock().expect("busy list").remove(id);
    }

    fn staging(&self, item: &Item) -> PathBuf {
        self.root.join(".partial").join(item.id)
    }

    /// Downloads, checks and installs `item`, trying each address of each file in turn.
    pub async fn install(
        &self,
        item: &Item,
        client: &reqwest::Client,
        report: &(dyn Fn(Progress) + Sync),
    ) -> Result<(), String> {
        if !self.claim(item.id) {
            return Err(format!("{} is already being installed.", item.name));
        }
        self.take_cancel(item.id);
        let result = self.install_claimed(item, client, report).await;
        self.release(item.id);
        // The staging folder goes once nothing is left in it (a cancelled download keeps its part).
        let _ = std::fs::remove_dir(self.root.join(".partial"));
        let (stage, message) = match &result {
            Ok(()) => ("done", None),
            Err(error) if error == CANCELLED => {
                ("cancelled", Some("Download cancelled.".to_string()))
            }
            Err(error) => ("error", Some(error.clone())),
        };
        report(Progress {
            id: item.id.into(),
            stage,
            received: 0,
            total: 0,
            message,
        });
        result.map_err(|error| {
            if error == CANCELLED {
                "Download cancelled.".into()
            } else {
                error
            }
        })
    }

    async fn install_claimed(
        &self,
        item: &Item,
        client: &reqwest::Client,
        report: &(dyn Fn(Progress) + Sync),
    ) -> Result<(), String> {
        let staging = self.staging(item);
        fs::create_dir_all(&staging)
            .map_err(|error| format!("Cannot create {}: {error}", staging.display()))?;
        let total = download_size(item);
        let mut done_before = 0u64;
        for part in item.parts {
            let target = staging.join(part.file);
            // A file left by an earlier, interrupted install is reused when it checks out.
            let reusable = sha256_file(&target)
                .is_ok_and(|(digest, size)| digest == part.sha256 && size == part.size);
            if !reusable {
                let mut failures = Vec::new();
                let mut fetched = false;
                'urls: for url in part.urls {
                    // Network hiccups are retried (the download resumes where it stopped).
                    for attempt in 0..RETRIES {
                        match self
                            .fetch(item, part, url, &target, client, done_before, total, report)
                            .await
                        {
                            Ok(()) => {
                                fetched = true;
                                break 'urls;
                            }
                            Err(error) if error == CANCELLED => {
                                let _ = fs::remove_file(&target);
                                return Err(error);
                            }
                            Err(error) if transient(&error) && attempt + 1 < RETRIES => {
                                report(Progress {
                                    id: item.id.into(),
                                    stage: "downloading",
                                    received: done_before,
                                    total,
                                    message: Some(format!("{}: retrying ({error})", part.file)),
                                });
                                tokio::time::sleep(Duration::from_secs(2 << attempt)).await;
                            }
                            Err(error) => {
                                failures.push(error);
                                continue 'urls;
                            }
                        }
                    }
                }
                if !fetched {
                    let _ = fs::remove_file(&target);
                    let _ = fs::remove_file(target.with_extension("part"));
                    return Err(explain_failures(part.file, &failures));
                }
            }
            done_before += part.size;
        }
        let root = self.root.clone();
        let item_copy = *item;
        let report_compile = |stage: &'static str| {
            report(Progress {
                id: item.id.into(),
                stage,
                received: total,
                total,
                message: None,
            })
        };
        report_compile(
            if matches!(
                item.kind,
                Kind::Runtime | Kind::Xlit | Kind::Tool | Kind::Java | Kind::Grammar
            ) {
                "unpacking"
            } else {
                "compiling"
            },
        );
        tokio::task::spawn_blocking(move || finish(&root, &item_copy, &staging))
            .await
            .map_err(|error| error.to_string())?
    }

    #[allow(clippy::too_many_arguments)]
    async fn fetch(
        &self,
        item: &Item,
        part: &Part,
        url: &str,
        target: &Path,
        client: &reqwest::Client,
        done_before: u64,
        total: u64,
        report: &(dyn Fn(Progress) + Sync),
    ) -> Result<(), String> {
        use tokio::io::AsyncWriteExt;
        let source = source_name(url);
        let partial = target.with_extension("part");
        // What an interrupted attempt left is kept, and the rest is asked for.
        let mut hasher = Sha256::new();
        let mut kept = 0u64;
        if let Ok(meta) = fs::metadata(&partial) {
            if meta.len() > 0 && meta.len() < part.size {
                let mut existing = fs::File::open(&partial)
                    .map_err(|error| format!("Cannot read {}: {error}", partial.display()))?;
                kept = io::copy(&mut existing, &mut HashWriter(&mut hasher))
                    .map_err(|error| format!("Cannot read {}: {error}", partial.display()))?;
            } else {
                let _ = fs::remove_file(&partial);
            }
        }
        let mut request = client.get(url);
        if kept > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={kept}-"));
        }
        let mut response = request
            .send()
            .await
            .map_err(|error| format!("{source} could not be reached ({error})"))?;
        let resumed = kept > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        if kept > 0 && response.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            let _ = fs::remove_file(&partial);
            return Err(format!(
                "{source} could not be reached (it refused to resume)"
            ));
        }
        if !response.status().is_success() {
            let code = response.status().as_u16();
            return Err(format!("{source} answered HTTP {code}"));
        }
        if !resumed {
            hasher = Sha256::new();
            kept = 0;
        }
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&partial)
            .await
            .map_err(|error| format!("Cannot write {}: {error}", partial.display()))?;
        let mut received = kept;
        let mut last_report = kept;
        loop {
            let chunk = match response.chunk().await {
                Ok(Some(chunk)) => chunk,
                Ok(None) => break,
                Err(error) => {
                    // Keep what arrived, for the next attempt to resume from.
                    let _ = file.flush().await;
                    return Err(format!("the download from {source} stopped ({error})"));
                }
            };
            if self.take_cancel(item.id) {
                drop(file);
                let _ = tokio::fs::remove_file(&partial).await;
                return Err(CANCELLED.into());
            }
            received += chunk.len() as u64;
            if received > part.size {
                drop(file);
                let _ = tokio::fs::remove_file(&partial).await;
                return Err(format!(
                    "{source} sent more data than expected, so its file has probably changed"
                ));
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(|error| format!("Cannot write the download: {error}"))?;
            if received - last_report > 512 * 1024 || received == part.size {
                last_report = received;
                report(Progress {
                    id: item.id.into(),
                    stage: "downloading",
                    received: done_before + received,
                    total,
                    message: Some(part.file.to_string()),
                });
            }
        }
        file.flush()
            .await
            .map_err(|error| format!("Cannot write the download: {error}"))?;
        drop(file);
        let digest = hex(&hasher.finalize());
        if received != part.size || digest != part.sha256 {
            let _ = tokio::fs::remove_file(&partial).await;
            return Err(format!(
                "the file from {source} did not match the expected checksum and was discarded"
            ));
        }
        tokio::fs::rename(&partial, target)
            .await
            .map_err(|error| format!("Cannot keep the download: {error}"))?;
        Ok(())
    }

    /// Installs every item whose files are all in `folder` and match their checksums.
    pub fn import_folder(
        &self,
        folder: &Path,
        report: &(dyn Fn(Progress) + Sync),
    ) -> (Vec<String>, Vec<String>) {
        let mut imported = Vec::new();
        let mut rejected = Vec::new();
        for item in items() {
            let present: Vec<&Part> = item
                .parts
                .iter()
                .filter(|part| folder.join(part.file).is_file())
                .collect();
            if present.is_empty() {
                continue;
            }
            if present.len() != item.parts.len() {
                let missing: Vec<&str> = item
                    .parts
                    .iter()
                    .filter(|part| !folder.join(part.file).is_file())
                    .map(|part| part.file)
                    .collect();
                rejected.push(format!("{}: missing {}", item.name, missing.join(", ")));
                continue;
            }
            if !self.claim(item.id) {
                rejected.push(format!("{}: being installed already", item.name));
                continue;
            }
            let staging = self.staging(item);
            let outcome = (|| -> Result<(), String> {
                fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
                for part in item.parts {
                    let source = folder.join(part.file);
                    let (digest, size) =
                        sha256_file(&source).map_err(|error| format!("{}: {error}", part.file))?;
                    if digest != part.sha256 || size != part.size {
                        return Err(format!("{} is different from the expected file", part.file));
                    }
                    fs::copy(&source, staging.join(part.file))
                        .map_err(|error| format!("Cannot copy {}: {error}", part.file))?;
                }
                report(Progress {
                    id: item.id.into(),
                    stage: "compiling",
                    received: 0,
                    total: 0,
                    message: None,
                });
                finish(&self.root, item, &staging)
            })();
            self.release(item.id);
            report(Progress {
                id: item.id.into(),
                stage: if outcome.is_ok() { "done" } else { "error" },
                received: 0,
                total: 0,
                message: outcome.as_ref().err().cloned(),
            });
            match outcome {
                Ok(()) => imported.push(item.id.to_string()),
                Err(error) => {
                    let _ = fs::remove_dir_all(&staging);
                    rejected.push(format!("{}: {error}", item.name));
                }
            }
        }
        (imported, rejected)
    }
}

/// Turns checked downloads in `staging` into the item's installed folder.
fn finish(root: &Path, item: &Item, staging: &Path) -> Result<(), String> {
    let output = root.join(".partial").join(format!("{}.out", item.id));
    let _ = fs::remove_dir_all(&output);
    fs::create_dir_all(&output)
        .map_err(|error| format!("Cannot create {}: {error}", output.display()))?;
    let result = (|| -> Result<(), String> {
        let read = |name: &str| -> Result<String, String> {
            fs::read_to_string(staging.join(name))
                .map_err(|error| format!("Cannot read {name}: {error}"))
        };
        match item.kind {
            Kind::Runtime | Kind::Tool => {
                for part in item.parts {
                    let source = staging.join(part.file);
                    match part.archive {
                        Archive::Zip => extract_zip(&source, part, &output)?,
                        Archive::TarGz => extract_tar_gz(&source, part, &output)?,
                        Archive::None => {
                            fs::copy(&source, output.join(part.file))
                                .map_err(|error| format!("Cannot copy {}: {error}", part.file))?;
                        }
                    }
                }
            }
            Kind::Xlit => {
                for part in item.parts {
                    fs::copy(staging.join(part.file), output.join(part.file))
                        .map_err(|error| format!("Cannot copy {}: {error}", part.file))?;
                }
            }
            Kind::Simplified => {
                let table = ut_pinyin::compile_simplified(&read("pinyin_simp.dict.yaml")?)?;
                fs::write(output.join(SIMPLIFIED_TABLE), table)
                    .map_err(|error| error.to_string())?;
            }
            Kind::Traditional => {
                let table = ut_pinyin::compile_traditional(
                    &read("luna_pinyin.dict.yaml")?,
                    &read("essay.txt")?,
                )?;
                fs::write(output.join(TRADITIONAL_TABLE), table)
                    .map_err(|error| error.to_string())?;
            }
            Kind::Spelling => {
                let [aff, dic] = item.parts else {
                    return Err("A dictionary needs an .aff and a .dic file.".into());
                };
                let read_bytes = |name: &str| {
                    fs::read(staging.join(name))
                        .map_err(|error| format!("Cannot read {name}: {error}"))
                };
                let (aff_text, dic_text) =
                    crate::spell::normalize(&read_bytes(aff.file)?, &read_bytes(dic.file)?)?;
                crate::spell::validate(&aff_text, &dic_text)?;
                fs::write(output.join(SPELLING_AFF), aff_text)
                    .map_err(|error| error.to_string())?;
                fs::write(output.join(SPELLING_DIC), dic_text)
                    .map_err(|error| error.to_string())?;
            }
            Kind::Java | Kind::Grammar => {
                for part in item.parts {
                    extract_tree(&staging.join(part.file), part.archive, &output)?;
                }
            }
            Kind::Japanese => {
                let mut texts = Vec::new();
                for index in 0..10 {
                    texts.push(read(&format!("dictionary{index:02}.txt"))?);
                }
                let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
                let table = ut_kana::compile(
                    &refs,
                    &read("connection_single_column.txt")?,
                    &read("id.def")?,
                )?;
                drop(texts);
                fs::write(output.join(JAPANESE_TABLE), table).map_err(|error| error.to_string())?;
            }
        }
        for file in stored_files(item) {
            if !output.join(file).is_file() {
                return Err(format!("{file} is missing from the download."));
            }
        }
        fs::write(output.join(".installed"), Store::marker_text(item))
            .map_err(|error| error.to_string())?;
        let folder = root.join(item.id);
        let _ = fs::remove_dir_all(&folder);
        fs::rename(&output, &folder)
            .map_err(|error| format!("Cannot install into {}: {error}", folder.display()))?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&output);
    if result.is_ok() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}

fn keep_name(part: &Part, member: &str) -> Option<&'static str> {
    let member = member.replace('\\', "/");
    part.keep
        .iter()
        .find(|(suffix, _)| member.ends_with(&format!("/{suffix}")) || member == *suffix)
        .map(|(_, stored)| *stored)
}

fn extract_zip(source: &Path, part: &Part, target: &Path) -> Result<(), String> {
    let file = fs::File::open(source)
        .map_err(|error| format!("Cannot open {}: {error}", source.display()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| format!("Cannot read the archive: {error}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Cannot read the archive: {error}"))?;
        let member = entry.name().to_string();
        if let Some(stored) = keep_name(part, &member) {
            let path = target.join(stored);
            let mut out = fs::File::create(&path)
                .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
            io::copy(&mut entry, &mut out)
                .map_err(|error| format!("Cannot unpack {member}: {error}"))?;
        }
    }
    Ok(())
}

fn extract_tar_gz(source: &Path, part: &Part, target: &Path) -> Result<(), String> {
    let file = fs::File::open(source)
        .map_err(|error| format!("Cannot open {}: {error}", source.display()))?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in archive
        .entries()
        .map_err(|error| format!("Cannot read the archive: {error}"))?
    {
        let mut entry = entry.map_err(|error| format!("Cannot read the archive: {error}"))?;
        let member = entry
            .path()
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .into_owned();
        if let Some(stored) = keep_name(part, &member) {
            let path = target.join(stored);
            let mut out = fs::File::create(&path)
                .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
            io::copy(&mut entry, &mut out)
                .map_err(|error| format!("Cannot unpack {member}: {error}"))?;
        }
    }
    Ok(())
}

/// Unpacks a whole archive into `target`, keeping its folders (and, on Unix, its file modes).
fn extract_tree(source: &Path, archive: Archive, target: &Path) -> Result<(), String> {
    let file = fs::File::open(source)
        .map_err(|error| format!("Cannot open {}: {error}", source.display()))?;
    match archive {
        Archive::Zip => {
            let mut zip = zip::ZipArchive::new(file)
                .map_err(|error| format!("Cannot read the archive: {error}"))?;
            for index in 0..zip.len() {
                let mut entry = zip
                    .by_index(index)
                    .map_err(|error| format!("Cannot read the archive: {error}"))?;
                // enclosed_name refuses absolute paths and "..", so nothing lands outside.
                let Some(relative) = entry.enclosed_name() else {
                    continue;
                };
                let path = target.join(relative);
                if entry.is_dir() {
                    fs::create_dir_all(&path)
                        .map_err(|error| format!("Cannot create {}: {error}", path.display()))?;
                    continue;
                }
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
                }
                let mut out = fs::File::create(&path)
                    .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
                io::copy(&mut entry, &mut out)
                    .map_err(|error| format!("Cannot unpack {}: {error}", path.display()))?;
                #[cfg(unix)]
                if let Some(mode) = entry.unix_mode() {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(mode & 0o755));
                }
            }
            Ok(())
        }
        Archive::TarGz => {
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
            tar.set_preserve_permissions(true);
            // unpack skips members that would land outside `target`.
            tar.unpack(target)
                .map_err(|error| format!("Cannot unpack {}: {error}", source.display()))
        }
        Archive::None => {
            let name = source.file_name().unwrap_or_default();
            fs::copy(source, target.join(name))
                .map(|_| ())
                .map_err(|error| format!("Cannot copy {}: {error}", source.display()))
        }
    }
}

pub fn sha256_file(path: &Path) -> io::Result<(String, u64)> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    let mut size = 0u64;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        hasher.update(&buffer[..read]);
    }
    Ok((hex(&hasher.finalize()), size))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn source_name(url: &str) -> String {
    if url.starts_with(MIRROR) {
        return "the Benchtop mirror on GitHub".into();
    }
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or(url)
        .to_string()
}

/// Attempts per address for downloads that fail on the way.
const RETRIES: u32 = 4;

/// A failure that may go away when tried again (the network, or a busy server).
fn transient(error: &str) -> bool {
    error.contains("could not be reached")
        || error.contains("stopped (")
        || error.contains("answered HTTP 5")
        || error.contains("answered HTTP 429")
        || error.contains("answered HTTP 408")
}

/// Feeds what is written to a hasher (for resuming a download).
struct HashWriter<'a>(&'a mut Sha256);

impl io::Write for HashWriter<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.update(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn explain_failures(file: &str, failures: &[String]) -> String {
    let mut text = format!("{file} could not be downloaded: {}.", failures.join("; "));
    let lower = text.to_lowercase();
    if lower.contains("could not be reached") || lower.contains("stopped") {
        text.push_str(
            " Check the internet connection (and HTTPS_PROXY if this network needs a proxy).",
        );
    }
    text.push_str(
        " You can also download the files on another computer and use Import from a folder.",
    );
    text
}

/// Installs ring as the TLS crypto provider (once; later calls do nothing).
/// ring has no post-quantum key exchange, which rustls 0.23.48 notes with a
/// deprecation; every server used here (GitHub, Hugging Face, PyPI) offers X25519.
#[allow(deprecated)]
pub fn install_crypto() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// An HTTPS client for model downloads (system proxy and certificates, ring crypto).
pub fn download_client() -> Result<reqwest::Client, String> {
    install_crypto();
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(90))
        .user_agent(concat!(
            "UniversalTransliterator/",
            env!("CARGO_PKG_VERSION"),
            " (model download)"
        ))
        .build()
        .map_err(|error| error.to_string())
}

/// `wget` lines for every file, for computers that download elsewhere and import.
pub fn download_commands() -> String {
    let mut lines = Vec::new();
    for item in items() {
        lines.push(format!("# {}", item.name));
        for part in item.parts {
            lines.push(format!("wget -O {} {}", part.file, part.urls[0]));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_is_consistent() {
        let mut ids: Vec<&str> = items().iter().map(|item| item.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), items().len());
        let mut files = HashSet::new();
        for item in items() {
            assert!(!item.parts.is_empty());
            for part in item.parts {
                assert_eq!(part.sha256.len(), 64, "{}", part.file);
                assert!(part.sha256.chars().all(|c| c.is_ascii_hexdigit()));
                assert!(part
                    .urls
                    .iter()
                    .all(|url| url.starts_with("https://") && url.ends_with(part.file)));
                assert!(files.insert(part.file), "{} is listed twice", part.file);
            }
            assert!(!stored_files(item).is_empty());
        }
    }

    /// A one-file web server: the first answer stops halfway, the second must be a resume.
    fn flaky_server(body: Vec<u8>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/words.dic", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for round in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut byte = [0u8; 1];
                while !request.ends_with(b"\r\n\r\n") {
                    if stream.read(&mut byte).unwrap() == 0 {
                        break;
                    }
                    request.push(byte[0]);
                }
                let request = String::from_utf8_lossy(&request).to_lowercase();
                requests.push(request.clone());
                if round == 0 {
                    let half = body.len() / 2;
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                    stream.write_all(head.as_bytes()).unwrap();
                    stream.write_all(&body[..half]).unwrap();
                } else {
                    let from: usize = request
                        .split("range: bytes=")
                        .nth(1)
                        .and_then(|rest| rest.split('-').next())
                        .and_then(|n| n.trim().parse().ok())
                        .unwrap_or(0);
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\n\r\n",
                        body.len() - 1,
                        body.len(),
                        body.len() - from
                    );
                    stream.write_all(head.as_bytes()).unwrap();
                    stream.write_all(&body[from..]).unwrap();
                }
            }
            requests
        });
        (address, handle)
    }

    #[test]
    fn interrupted_downloads_resume() {
        let words: String = (0..4000).map(|n| format!("word{n}\n")).collect();
        let dic = format!("4000\n{words}").into_bytes();
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("words.aff"), "SET UTF-8\n").unwrap();
        let (url, server) = flaky_server(dic.clone());
        let leak = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
        let aff_digest = sha256_file(&dir.path().join("words.aff")).unwrap().0;
        let parts: &'static [Part] = Box::leak(Box::new([
            Part {
                file: "words.aff",
                urls: Box::leak(Box::new([leak(url.replace(".dic", ".aff"))])),
                sha256: leak(aff_digest),
                size: 10,
                archive: Archive::None,
                keep: &[],
            },
            Part {
                file: "words.dic",
                urls: Box::leak(Box::new([leak(url)])),
                sha256: leak(hex(&Sha256::digest(&dic))),
                size: dic.len() as u64,
                archive: Archive::None,
                keep: &[],
            },
        ]));
        let item: &'static Item = Box::leak(Box::new(Item {
            id: "spell-test",
            kind: Kind::Spelling,
            name: "Test",
            description: "",
            languages: "",
            licence: "",
            homepage: "",
            parts,
            installed_size: 0,
        }));
        let store = Store::new(dir.path().join("models"));
        // The .aff is already in the staging folder, as if an earlier attempt fetched it.
        let staging = store.staging(item);
        fs::create_dir_all(&staging).unwrap();
        fs::copy(dir.path().join("words.aff"), staging.join("words.aff")).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let client = download_client().unwrap();
        runtime
            .block_on(store.install(item, &client, &|_| {}))
            .unwrap();
        let requests = server.join().unwrap();
        assert!(!requests[0].contains("range:"));
        assert!(requests[1].contains(&format!("range: bytes={}-", dic.len() / 2)));
        assert!(store.is_installed(item));
    }

    #[test]
    fn imports_and_compiles_a_dictionary_from_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("models"));
        let item = find("zh-hans").unwrap();
        let incoming = dir.path().join("incoming");
        fs::create_dir_all(&incoming).unwrap();
        fs::write(incoming.join("pinyin_simp.dict.yaml"), "not the real file").unwrap();
        let (imported, rejected) = store.import_folder(&incoming, &|_| {});
        assert!(imported.is_empty());
        assert_eq!(rejected.len(), 1);
        assert!(!store.is_installed(item));
    }

    #[test]
    fn finish_compiles_into_the_item_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let item = find("zh-hans").unwrap();
        let staging = root.join(".partial").join(item.id);
        fs::create_dir_all(&staging).unwrap();
        fs::write(
            staging.join("pinyin_simp.dict.yaml"),
            "---\n...\n你\tni\t5\n好\thao\t5\n",
        )
        .unwrap();
        finish(&root, item, &staging).unwrap();
        let store = Store::new(root.clone());
        assert!(store.is_installed(item));
        let table = fs::read(store.file("zh-hans", SIMPLIFIED_TABLE).unwrap()).unwrap();
        let dictionary = ut_pinyin::Dictionary::from_bytes(&table).unwrap();
        assert_eq!(dictionary.convert("nihao"), "你好");
        assert!(!staging.exists());
    }
}
