//! Deterministic dataset shared by the data-grid comparators (B-1640).
//!
//! Every grid app (native-gui, Tauri, iced, Slint, GPUI) shows the same rows:
//! row `i` is computed from `i` alone with a small integer hash, so no RNG
//! crate or data file is involved and the Tauri page can reproduce it in
//! JavaScript (`tauri-grid/dist/dataset.js`, same arithmetic with
//! `Math.imul`). `dataset_digest` hashes every cell so each app can print a
//! checksum and the harness can confirm they agree.
#![allow(dead_code)]

/// Column headers, in display order.
pub const COLUMNS: [&str; 8] = [
    "ID", "Name", "City", "Department", "Joined", "Score", "Active", "Balance",
];

/// Window title while the app starts; the harness looks for it.
pub const WINDOW_TITLE: &str = "Grid Benchmark";
/// Client area every app asks for, in logical pixels.
pub const WINDOW_WIDTH: u32 = 1000;
pub const WINDOW_HEIGHT: u32 = 640;
/// Shared cell metrics (native-gui's Win32 grid defaults at 96 DPI).
pub const ROW_HEIGHT: u32 = 24;
pub const COL_WIDTH: u32 = 120;
pub const FONT_PX: u32 = 12;

const FIRST: [&str; 16] = [
    "Ava", "Ben", "Chloe", "Dan", "Ella", "Finn", "Grace", "Hugo", "Ivy", "Jack", "Kira", "Leo",
    "Maya", "Noah", "Olive", "Pete",
];
const LAST: [&str; 16] = [
    "Adams", "Baker", "Clark", "Diaz", "Evans", "Fox", "Gray", "Hill", "Ito", "Jones", "King",
    "Lee", "Moore", "Ng", "Owens", "Park",
];
const CITIES: [&str; 12] = [
    "Seattle", "Portland", "Denver", "Austin", "Boston", "Chicago", "Miami", "Phoenix", "Atlanta",
    "Dallas", "Detroit", "Oakland",
];
const DEPTS: [&str; 8] = [
    "Sales", "Support", "Finance", "Design", "Research", "Legal", "Ops", "Marketing",
];

/// 32-bit integer hash (lowbias32); JavaScript uses `Math.imul` and `>>> 0`.
pub fn mix32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn h(row: usize, k: u32) -> u32 {
    mix32((row as u32).wrapping_mul(8).wrapping_add(k))
}

fn thousands(mut v: u32) -> String {
    let mut parts = Vec::new();
    loop {
        if v < 1000 {
            parts.push(v.to_string());
            break;
        }
        parts.push(format!("{:03}", v % 1000));
        v /= 1000;
    }
    parts.reverse();
    parts.join(",")
}

/// The eight cells of data row `i` (0-based).
pub fn row(i: usize) -> [String; 8] {
    let first = FIRST[(h(i, 1) % 16) as usize];
    let last = LAST[(h(i, 2) % 16) as usize];
    let joined = h(i, 4);
    let score = h(i, 5) % 1001;
    let cents = h(i, 7) % 10_000_000;
    [
        (i + 1).to_string(),
        format!("{first} {last}"),
        CITIES[(h(i, 3) % 12) as usize].to_string(),
        DEPTS[(h(i, 6) % 8) as usize].to_string(),
        format!(
            "{}-{:02}-{:02}",
            2015 + joined % 10,
            1 + (joined / 10) % 12,
            1 + (joined / 120) % 28
        ),
        format!("{}.{}", score / 10, score % 10),
        if h(i, 0) % 3 == 0 { "No" } else { "Yes" }.to_string(),
        format!("${}.{:02}", thousands(cents / 100), cents % 100),
    ]
}

/// All `n` rows, materialized up front (every app holds the full dataset).
pub fn rows(n: usize) -> Vec<[String; 8]> {
    (0..n).map(row).collect()
}

/// FNV-1a over every cell (UTF-8 bytes, a 0x1f unit separator after each
/// cell), printed by every app so the harness can check they agree.
pub fn dataset_digest(rows: &[[String; 8]]) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for r in rows {
        for cell in r {
            for b in cell.bytes().chain(std::iter::once(0x1f)) {
                hash ^= b as u32;
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
    }
    format!("{hash:08x}")
}

/// `--rows N` from the command line (default 500).
pub fn row_count_from_args() -> usize {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--rows")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(500)
}
