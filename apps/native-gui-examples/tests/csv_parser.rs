#[path = "../examples/common/csv_editor/parser.rs"]
#[allow(dead_code)]
mod parser;
#[path = "../examples/common/csv_editor/storage.rs"]
#[allow(dead_code)]
mod storage;

use parser::{
    header_labels, Confidence, ConfirmedImport, CsvDocument, CsvSource, Dialect, HeaderMode,
    ImportChoice, IndexStatus, NewlineStyle, ParseError, ParserLimits, QuoteEscape, RecordTotal,
    SavePlan,
};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use storage::{CancellationToken, RecordId, ScratchSpace, StorageConfig, StorageError};

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("native-gui-csv-parser-{}-{id}", std::process::id()));
        fs::create_dir(&path).expect("create test dir");
        Self(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        File::create(&path)
            .and_then(|mut f| f.write_all(bytes))
            .expect("write fixture");
        path
    }

    fn cleanup(self) {
        fs::remove_dir_all(&self.0).expect("remove test dir");
    }
}

fn config(cache: usize, quota: u64) -> StorageConfig {
    StorageConfig::new(cache.clamp(1, 3), cache, 1 << 20, quota).expect("config")
}

fn limits() -> ParserLimits {
    ParserLimits {
        max_field_bytes: 256,
        max_record_bytes: 1024,
        max_columns: 16,
        sniff_bytes: 4096,
        sniff_records: 32,
        preview_records: 64,
        preview_bytes: 16 * 1024,
    }
}

type Rows = Vec<Vec<String>>;

struct Parsed {
    rows: Rows,
    doc: CsvDocument,
}

fn open(dir: &TestDir, name: &str, bytes: &[u8], cache: usize) -> (PathBuf, CsvSource) {
    let path = dir.write(name, bytes);
    let source = CsvSource::open(
        &path,
        config(cache, 1 << 20),
        limits(),
        &CancellationToken::new(),
    )
    .expect("open source");
    (path, source)
}

fn parse_with(
    dir: &TestDir,
    scratch: &ScratchSpace,
    bytes: &[u8],
    cache: usize,
    import: ConfirmedImport,
) -> Result<Parsed, ParseError> {
    let (_, source) = open(dir, "f.csv", bytes, cache);
    let cancel = CancellationToken::new();
    let mut doc = source.into_document(import, scratch)?;
    doc.index_all(&cancel)?;
    let mut rows = Vec::new();
    for id in 0..doc.indexed_records() {
        rows.push(doc.record(RecordId::new(id), &cancel)?.fields);
    }
    Ok(Parsed { rows, doc })
}

fn comma() -> ConfirmedImport {
    ConfirmedImport::explicit(Dialect::default(), HeaderMode::Absent).unwrap()
}

fn s(rows: &[&[&str]]) -> Rows {
    rows.iter()
        .map(|r| r.iter().map(|c| c.to_string()).collect())
        .collect()
}

/// Runs `check` for several page sizes so records straddle page boundaries.
fn for_each_cache(mut check: impl FnMut(usize, &TestDir, &ScratchSpace)) {
    for cache in [4usize, 5, 7, 64, 4096] {
        let dir = TestDir::new();
        let scratch = ScratchSpace::create(&dir.0, 1 << 20).expect("scratch");
        check(cache, &dir, &scratch);
        scratch.cleanup().expect("scratch cleanup");
        dir.cleanup();
    }
}

fn parse_ok(bytes: &[u8], import: ConfirmedImport) -> Rows {
    let mut out = Vec::new();
    for_each_cache(|cache, dir, scratch| {
        let parsed = parse_with(dir, scratch, bytes, cache, import).expect("parse");
        assert!(parsed.doc.is_complete());
        out.push(parsed.rows.clone());
        parsed.doc.close();
    });
    assert!(
        out.windows(2).all(|w| w[0] == w[1]),
        "page size changed result"
    );
    out.remove(0)
}

fn parse_err(bytes: &[u8], import: ConfirmedImport) -> ParseError {
    let mut last = None;
    for_each_cache(|cache, dir, scratch| {
        let err = parse_with(dir, scratch, bytes, cache, import)
            .err()
            .expect("expected parse failure");
        last = Some(err);
    });
    last.unwrap()
}

#[test]
fn quoted_delimiters_newlines_and_doubled_quotes() {
    let rows = parse_ok(
        b"a,\"b,c\",\"line1\nline2\"\r\n\"say \"\"hi\"\"\",,\"\"\n",
        comma(),
    );
    assert_eq!(
        rows,
        s(&[&["a", "b,c", "line1\nline2"], &["say \"hi\"", "", ""]])
    );
}

#[test]
fn bom_and_non_ascii_are_preserved_with_offsets() {
    let bytes = "\u{feff}n\u{e4}me,\u{4e16}\u{754c}\n\u{1f600},caf\u{e9}\n".as_bytes();
    for_each_cache(|cache, dir, scratch| {
        let (_, source) = open(dir, "bom.csv", bytes, cache);
        assert!(source.has_bom());
        assert_eq!(source.data_start(), 3);
        let mut parsed = parse_with(dir, scratch, bytes, cache, comma()).unwrap();
        assert_eq!(
            parsed.rows,
            s(&[
                &["n\u{e4}me", "\u{4e16}\u{754c}"],
                &["\u{1f600}", "caf\u{e9}"]
            ])
        );
        let first = parsed
            .doc
            .record(RecordId::new(0), &CancellationToken::new())
            .unwrap();
        assert_eq!(first.start.get(), 3);
        assert!(parsed.doc.format().bom);
        parsed.doc.close();
    });
    // a BOM-only file is a valid, empty document
    let rows = parse_ok(&[0xEF, 0xBB, 0xBF], comma());
    assert!(rows.is_empty());
}

#[test]
fn empty_file_is_an_exact_empty_document() {
    for_each_cache(|cache, dir, scratch| {
        let parsed = parse_with(dir, scratch, b"", cache, comma()).unwrap();
        assert_eq!(parsed.doc.total(), RecordTotal::Exact(0));
        assert_eq!(parsed.doc.format().final_terminator, None);
        parsed.doc.close();
    });
}

#[test]
fn blank_lines_empty_fields_and_trailing_empty_fields_keep_widths() {
    let rows = parse_ok(b"a,b,\n\n,\n\"\"\n \n", comma());
    assert_eq!(rows, s(&[&["a", "b", ""], &[], &["", ""], &[""], &[" "]]));
}

#[test]
fn ragged_records_keep_absent_cells_distinct_from_empty() {
    for_each_cache(|cache, dir, scratch| {
        let mut parsed =
            parse_with(dir, scratch, b"a,b,c\n1\n1,,\n1,2,3,4\n", cache, comma()).unwrap();
        let cancel = CancellationToken::new();
        let short = parsed.doc.record(RecordId::new(1), &cancel).unwrap();
        let empty = parsed.doc.record(RecordId::new(2), &cancel).unwrap();
        assert_eq!(short.cell(1), None);
        assert_eq!(empty.cell(1), Some(""));
        assert_eq!(short.width(), 1);
        assert_eq!(empty.width(), 3);
        let stats = parsed.doc.width_stats();
        assert_eq!((stats.min, stats.max, stats.ragged), (Some(1), 4, true));
        match parsed.doc.save_plan(true) {
            SavePlan::Rewrite(d) => assert!(d.preserves_ragged_widths && d.normalizes_quoting),
            SavePlan::NoOp => panic!("edited save must disclose"),
        }
        parsed.doc.close();
    });
}

#[test]
fn headers_keep_raw_text_with_distinct_ui_labels() {
    let raw = vec!["id".to_string(), "".to_string(), "id".to_string()];
    let labels = header_labels(&raw, 4);
    let ui: Vec<&str> = labels.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(ui, ["id", "Column 2", "id (2)", "Column 4"]);
    assert_eq!(labels[1].raw.as_deref(), Some(""));
    assert_eq!(labels[3].raw, None);

    for_each_cache(|cache, dir, scratch| {
        let import = ConfirmedImport::explicit(Dialect::default(), HeaderMode::Present).unwrap();
        let mut parsed = parse_with(dir, scratch, b"id,,id\n1,2,3\n", cache, import).unwrap();
        let cancel = CancellationToken::new();
        let header = parsed.doc.header_record(&cancel).unwrap().unwrap();
        assert_eq!(header.fields, ["id", "", "id"]);
        assert_eq!(
            parsed.doc.data_record(0, &cancel).unwrap().fields,
            ["1", "2", "3"]
        );
        parsed.doc.close();
    });
    for_each_cache(|cache, dir, scratch| {
        let mut parsed = parse_with(dir, scratch, b"1,2\n", cache, comma()).unwrap();
        assert!(parsed
            .doc
            .header_record(&CancellationToken::new())
            .unwrap()
            .is_none());
        parsed.doc.close();
    });
}

#[test]
fn values_are_never_coerced_or_trimmed() {
    let rows = parse_ok(
        "007,  padded  ,=SUM(A1:A2),1e3,TRUE,null,\u{e9}\u{301}\n".as_bytes(),
        comma(),
    );
    assert_eq!(
        rows,
        s(&[&[
            "007",
            "  padded  ",
            "=SUM(A1:A2)",
            "1e3",
            "TRUE",
            "null",
            "\u{e9}\u{301}"
        ]])
    );
}

#[test]
fn newline_styles_final_terminator_and_untouched_bytes() {
    let cases: [(&[u8], NewlineStyle, Option<bool>, usize); 7] = [
        (b"a,b\nc,d\n", NewlineStyle::Lf, Some(true), 2),
        (b"a,b\r\nc,d\r\n", NewlineStyle::Crlf, Some(true), 2),
        (b"a,b\rc,d\r", NewlineStyle::Cr, Some(true), 2),
        (b"a,b\nc,d\r\n", NewlineStyle::Mixed, Some(true), 2),
        (b"a,b\nc,d", NewlineStyle::Lf, Some(false), 2),
        (b"a,b", NewlineStyle::None, Some(false), 1),
        (b"a,b\r\n\r\nc\r\n", NewlineStyle::Crlf, Some(true), 3),
    ];
    for (bytes, style, final_term, records) in cases {
        for_each_cache(|cache, dir, scratch| {
            let parsed = parse_with(dir, scratch, bytes, cache, comma()).unwrap();
            let format = parsed.doc.format();
            assert_eq!(format.newline, style, "{bytes:?}");
            assert_eq!(format.final_terminator, final_term, "{bytes:?}");
            assert_eq!(parsed.doc.indexed_records() as usize, records, "{bytes:?}");
            assert!(format.scan_complete);
            assert_eq!(parsed.doc.save_plan(false), SavePlan::NoOp);
            parsed.doc.close();
            assert_eq!(
                fs::read(dir.0.join("f.csv")).unwrap(),
                bytes,
                "source untouched"
            );
        });
    }
    match parse_with_mixed_plan() {
        SavePlan::Rewrite(d) => assert!(d.normalizes_newlines),
        SavePlan::NoOp => panic!(),
    }
}

fn parse_with_mixed_plan() -> SavePlan {
    let dir = TestDir::new();
    let scratch = ScratchSpace::create(&dir.0, 1 << 20).unwrap();
    let parsed = parse_with(&dir, &scratch, b"a\nb\r\n", 64, comma()).unwrap();
    let plan = parsed.doc.save_plan(true);
    parsed.doc.close();
    scratch.cleanup().unwrap();
    dir.cleanup();
    plan
}

#[test]
fn tab_semicolon_and_backslash_dialects_parse() {
    let tab =
        ConfirmedImport::explicit(Dialect::with_delimiter(b'\t'), HeaderMode::Absent).unwrap();
    assert_eq!(parse_ok(b"a\t\"b\tc\"\n", tab), s(&[&["a", "b\tc"]]));
    let semi =
        ConfirmedImport::explicit(Dialect::with_delimiter(b';'), HeaderMode::Absent).unwrap();
    assert_eq!(parse_ok(b"a,b;c\n", semi), s(&[&["a,b", "c"]]));
    let single = ConfirmedImport::explicit(
        Dialect {
            delimiter: b',',
            quote: b'\'',
            escape: QuoteEscape::Backslash,
        },
        HeaderMode::Absent,
    )
    .unwrap();
    assert_eq!(parse_ok(b"'it\\'s',x\n", single), s(&[&["it's", "x"]]));
    assert!(Dialect {
        delimiter: b'"',
        ..Dialect::default()
    }
    .validate()
    .is_err());
    assert!(Dialect {
        delimiter: 0xC3,
        ..Dialect::default()
    }
    .validate()
    .is_err());
}

#[test]
fn oracle_matches_the_csv_crate_for_round_trip_cells() {
    let data: &[u8] = b"h1,h2,h3\n\"a,\"\"x\"\"\",\"m\nn\",\n1,,3\n\xC3\xA9,\"\",z\n";
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(data);
    let expected: Rows = reader
        .records()
        .map(|r| r.unwrap().iter().map(str::to_string).collect())
        .collect();
    assert_eq!(parse_ok(data, comma()), expected);
}

#[test]
fn invalid_utf8_reports_record_offset_and_line() {
    for bytes in [
        &b"a,b\nc,\xFF\n"[..],
        &b"a,b\nc,\xC3(\n"[..],
        &b"a,b\nc,\xED\xA0\x80\n"[..], // surrogate
        &b"a,b\nc,\xC0\x80\n"[..],     // overlong
    ] {
        match parse_err(bytes, comma()) {
            ParseError::InvalidUtf8 {
                location,
                truncated,
            } => {
                assert!(!truncated);
                assert_eq!(location.record, 1);
                assert_eq!(location.line, Some(2));
                assert!(
                    location.byte_offset >= 6 && location.byte_offset <= 8,
                    "{location}"
                );
            }
            other => panic!("unexpected {other}"),
        }
    }
    match parse_err(b"a,b\nc,\xE2\x82", comma()) {
        ParseError::InvalidUtf8 {
            truncated,
            location,
        } => {
            assert!(truncated);
            assert_eq!(location.record, 1);
        }
        other => panic!("unexpected {other}"),
    }
}

#[test]
fn unsupported_encodings_are_rejected_with_guidance() {
    let dir = TestDir::new();
    for (name, bytes) in [
        ("u16le", &b"\xFF\xFEa\x00,\x00"[..]),
        ("u16be", &b"\xFE\xFF\x00a"[..]),
        ("u32le", &b"\xFF\xFE\x00\x00a\x00\x00\x00"[..]),
        ("nobom16", &b"a\x00,\x00b\x00"[..]),
    ] {
        let path = dir.write(name, bytes);
        let err = CsvSource::open(
            &path,
            config(64, 1 << 20),
            limits(),
            &CancellationToken::new(),
        )
        .err()
        .expect("rejected");
        assert!(matches!(err, ParseError::UnsupportedEncoding(_)), "{name}");
        assert!(err.to_string().contains("Convert the file to UTF-8"));
    }
    dir.cleanup();
}

#[test]
fn malformed_quoting_is_an_error_with_location_not_a_repair() {
    match parse_err(b"a,b\nc,x\"y\n", comma()) {
        ParseError::StrayQuote { location } => {
            assert_eq!(
                (location.record, location.byte_offset, location.line),
                (1, 7, Some(2))
            )
        }
        other => panic!("unexpected {other}"),
    }
    match parse_err(b"a,b\n\"c\"d,e\n", comma()) {
        ParseError::DataAfterClosingQuote { location } => {
            assert_eq!(
                (location.record, location.byte_offset, location.line),
                (1, 7, Some(2))
            )
        }
        other => panic!("unexpected {other}"),
    }
    match parse_err(b"a,b\nc,\"open\nstill open\n", comma()) {
        ParseError::UnterminatedQuote {
            location,
            opened_at,
        } => {
            assert_eq!(opened_at, 6);
            assert_eq!(location.record, 1);
            assert_eq!(location.line, Some(4));
        }
        other => panic!("unexpected {other}"),
    }
}

#[test]
fn failure_keeps_prior_records_browsable_but_never_complete() {
    for_each_cache(|cache, dir, scratch| {
        let (_, source) = open(dir, "bad.csv", b"a,b\nc,d\ne,\"x\ny\"z\nf,g\n", cache);
        let cancel = CancellationToken::new();
        let mut doc = source.into_document(comma(), scratch).unwrap();
        assert!(doc.index_all(&cancel).is_err());
        assert!(!doc.is_complete());
        assert_eq!(doc.total(), RecordTotal::Provisional(2));
        match doc.status() {
            IndexStatus::Failed {
                indexed, location, ..
            } => {
                assert_eq!(*indexed, 2);
                assert_eq!(location.as_ref().unwrap().record, 2);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(
            doc.record(RecordId::new(1), &cancel).unwrap().fields,
            ["c", "d"]
        );
        assert!(matches!(
            doc.record(RecordId::new(2), &cancel),
            Err(ParseError::RecordNotIndexed { id: 2, indexed: 2 })
        ));
        assert!(matches!(
            doc.index_step(1, &cancel),
            Err(ParseError::IndexFailed(_))
        ));
        doc.close();
    });
}

#[test]
fn proposal_detects_dialects_and_requires_confirmation_for_ambiguity() {
    let cases: [(&[u8], u8); 3] = [
        (b"id,name,city\n1,Ann,Oslo\n2,Bob,Rome\n", b','),
        (b"id\tname\tcity\n1\tAnn\tOslo\n2\tBob\tRome\n", b'\t'),
        (b"id;name;city\n1;Ann;Oslo\n2;Bob;Rome\n", b';'),
    ];
    for (bytes, delimiter) in cases {
        let dir = TestDir::new();
        let (_, mut source) = open(&dir, "p.csv", bytes, 16);
        let p = source
            .propose(Dialect::default(), &CancellationToken::new())
            .unwrap();
        assert_eq!(p.dialect.delimiter, delimiter);
        assert!(!p.delimiter_ambiguous);
        assert_eq!(p.delimiter_confidence, Confidence::High);
        assert_eq!((p.header, p.header_ambiguous), (HeaderMode::Present, false));
        assert_eq!(p.preview.records.len(), 3);
        assert!(p.preview.complete && p.preview.error.is_none());
        assert!(!p.requires_confirmation());
        p.confirm(ImportChoice::default()).unwrap();
        drop(source);
        dir.cleanup();
    }

    // comma and semicolon are both perfectly consistent: ambiguous
    let dir = TestDir::new();
    let (_, mut source) = open(&dir, "amb.csv", b"a,b;c,d\ne,f;g,h\n", 16);
    let p = source
        .propose(Dialect::default(), &CancellationToken::new())
        .unwrap();
    assert!(p.delimiter_ambiguous);
    assert_eq!(p.delimiter_confidence, Confidence::Low);
    assert!(matches!(
        p.confirm(ImportChoice {
            delimiter: None,
            header: Some(HeaderMode::Absent)
        }),
        Err(ParseError::ConfirmationRequired {
            delimiter: true,
            ..
        })
    ));
    let confirmed = p
        .confirm(ImportChoice {
            delimiter: Some(b';'),
            header: Some(HeaderMode::Absent),
        })
        .unwrap();
    assert_eq!(confirmed.dialect.delimiter, b';');
    drop(source);
    dir.cleanup();

    // all-text rows: header guess is ambiguous and must be confirmed
    let dir = TestDir::new();
    let (_, mut source) = open(&dir, "hdr.csv", b"name,city\nAnn,Oslo\n", 16);
    let p = source
        .propose(Dialect::default(), &CancellationToken::new())
        .unwrap();
    assert!(p.header_ambiguous && !p.delimiter_ambiguous);
    assert!(matches!(
        p.confirm(ImportChoice::default()),
        Err(ParseError::ConfirmationRequired {
            delimiter: false,
            header: true
        })
    ));
    p.confirm(ImportChoice {
        delimiter: None,
        header: Some(HeaderMode::Present),
    })
    .unwrap();
    drop(source);
    dir.cleanup();

    // numeric first row: no header, unambiguous; sniffing never rewrites values
    let dir = TestDir::new();
    let (_, mut source) = open(&dir, "num.csv", b"007,1\n008,2\n", 16);
    let p = source
        .propose(Dialect::default(), &CancellationToken::new())
        .unwrap();
    assert_eq!((p.header, p.header_ambiguous), (HeaderMode::Absent, false));
    assert_eq!(p.preview.records[0].fields, ["007", "1"]);
    drop(source);
    dir.cleanup();
}

#[test]
fn sniff_window_is_bounded_and_discards_partial_trailing_record() {
    let dir = TestDir::new();
    let mut data = Vec::new();
    for i in 0..200 {
        data.extend_from_slice(format!("{i},alpha,beta\n").as_bytes());
    }
    let path = dir.write("big.csv", &data);
    let tight = ParserLimits {
        sniff_bytes: 40,
        preview_records: 3,
        ..limits()
    };
    let mut source =
        CsvSource::open(&path, config(16, 1 << 20), tight, &CancellationToken::new()).unwrap();
    let p = source
        .propose(Dialect::default(), &CancellationToken::new())
        .unwrap();
    assert!(p.sniff_truncated);
    assert_eq!(p.dialect.delimiter, b',');
    assert!(p.candidates.iter().all(|c| c.records <= 4 && !c.errored));
    assert_eq!(p.preview.records.len(), 3);
    assert!(p.preview.truncated && !p.preview.complete);
    drop(source);
    dir.cleanup();
}

#[test]
fn preview_precedes_indexing_with_unknown_then_provisional_then_exact_totals() {
    let dir = TestDir::new();
    let scratch = ScratchSpace::create(&dir.0, 1 << 20).unwrap();
    let mut data = Vec::new();
    for i in 0..10 {
        data.extend_from_slice(format!("{i},x\r\n").as_bytes());
    }
    let (_, mut source) = open(&dir, "t.csv", &data, 8);
    let cancel = CancellationToken::new();
    let preview = source.preview(&comma(), &cancel).unwrap();
    assert_eq!(preview.records.len(), 10);
    let mut doc = source.into_document(comma(), &scratch).unwrap();
    assert_eq!(doc.total(), RecordTotal::Unknown);
    assert!(!doc.is_complete());
    assert!(matches!(
        doc.record(RecordId::new(0), &cancel),
        Err(ParseError::RecordNotIndexed { .. })
    ));
    doc.index_step(4, &cancel).unwrap();
    assert_eq!(doc.total(), RecordTotal::Provisional(4));
    assert_eq!(doc.format().final_terminator, None);
    assert!(!doc.format().scan_complete);
    assert_eq!(doc.index_disk_bytes().unwrap(), 32);
    doc.index_all(&cancel).unwrap();
    assert_eq!(doc.total(), RecordTotal::Exact(10));
    assert_eq!(
        doc.record(RecordId::new(9), &cancel).unwrap().fields,
        ["9", "x"]
    );
    doc.close();
    scratch.cleanup().unwrap();
    dir.cleanup();
}

#[test]
fn preview_error_is_reported_and_never_complete() {
    let dir = TestDir::new();
    let (_, mut source) = open(&dir, "e.csv", b"a,b\nc,\"d\"e\nf,g\n", 16);
    let preview = source.preview(&comma(), &CancellationToken::new()).unwrap();
    assert_eq!(preview.records.len(), 1);
    assert!(!preview.complete);
    let error = preview.error.unwrap();
    assert_eq!(error.location.unwrap().record, 1);
    drop(source);
    dir.cleanup();
}

#[test]
fn explicit_limits_reject_oversized_fields_records_and_columns() {
    let dir = TestDir::new();
    let scratch = ScratchSpace::create(&dir.0, 1 << 20).unwrap();
    let cancel = CancellationToken::new();
    let run = |name: &str, bytes: &[u8], l: ParserLimits| {
        let path = dir.write(name, bytes);
        let source = CsvSource::open(&path, config(5, 1 << 20), l, &cancel).unwrap();
        let mut doc = source.into_document(comma(), &scratch).unwrap();
        let err = doc.index_all(&cancel).expect_err("limit error");
        assert!(!doc.is_complete());
        err
    };
    let small = ParserLimits {
        max_field_bytes: 4,
        max_record_bytes: 12,
        max_columns: 3,
        ..limits()
    };

    assert!(matches!(
        run("field", b"a,toolong\n", small),
        ParseError::FieldTooLarge {
            field: 1,
            limit: 4,
            ..
        }
    ));
    assert!(matches!(
        run("record", b"a,b\nccc,ddd,eee,\n", small),
        ParseError::RecordTooLarge { limit: 12, .. } | ParseError::TooManyColumns { .. }
    ));
    assert!(matches!(
        run("cols", b"a,b,c,d\n", small),
        ParseError::TooManyColumns { limit: 3, .. }
    ));
    // exactly at the record limit (12 bytes with terminator) passes; one more fails
    let exact = ParserLimits {
        max_columns: 8,
        ..small
    };
    let path = dir.write("exact", b"abcd,efgh,i\n");
    let mut doc = CsvSource::open(&path, config(5, 1 << 20), exact, &cancel)
        .unwrap()
        .into_document(comma(), &scratch)
        .unwrap();
    doc.index_all(&cancel).unwrap();
    doc.close();
    let err = run("over", b"abcd,efgh,ij\n", exact);
    assert!(
        matches!(err, ParseError::RecordTooLarge { limit: 12, .. }),
        "{err}"
    );
    // a huge unterminated quote never grows memory: it hits the record limit first
    let err = run("quote", &[b'"'; 200][..], small);
    assert!(matches!(err, ParseError::RecordTooLarge { .. }));
    scratch.cleanup().unwrap();
    dir.cleanup();
}

#[test]
fn memory_budget_and_parser_limits_are_validated() {
    let dir = TestDir::new();
    let path = dir.write("m.csv", b"a\n");
    let cancel = CancellationToken::new();
    let tiny_budget = StorageConfig::new(4, 8, 64, 1 << 20).unwrap();
    assert!(matches!(
        CsvSource::open(&path, tiny_budget, limits(), &cancel).err(),
        Some(ParseError::Storage(
            StorageError::MemoryBudgetExceeded { .. }
        ))
    ));
    let cache3 = StorageConfig::new(1, 3, 1 << 20, 1).unwrap();
    assert!(matches!(
        CsvSource::open(&path, cache3, limits(), &cancel).err(),
        Some(ParseError::InvalidLimit(_))
    ));
    for bad in [
        ParserLimits {
            max_field_bytes: 0,
            ..limits()
        },
        ParserLimits {
            max_columns: 0,
            ..limits()
        },
        ParserLimits {
            max_field_bytes: 2000,
            ..limits()
        },
        ParserLimits {
            preview_records: 0,
            ..limits()
        },
    ] {
        assert!(matches!(
            CsvSource::open(&path, config(64, 1), bad, &cancel).err(),
            Some(ParseError::InvalidLimit(_))
        ));
    }
    dir.cleanup();
}

#[test]
fn cancellation_is_resumable_and_never_skips_records() {
    let dir = TestDir::new();
    let scratch = ScratchSpace::create(&dir.0, 1 << 20).unwrap();
    let (_, source) = open(&dir, "c.csv", b"a,b\r\nc,d\r\ne,f\r\n", 5);
    let mut doc = source.into_document(comma(), &scratch).unwrap();
    doc.index_step(1, &CancellationToken::new()).unwrap();
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let err = doc.index_step(10, &cancelled).err().unwrap();
    assert!(err.is_cancelled());
    assert!(matches!(
        doc.status(),
        IndexStatus::Provisional { indexed: 1, .. }
    ));
    assert!(doc
        .record(RecordId::new(0), &cancelled)
        .err()
        .unwrap()
        .is_cancelled());
    doc.index_all(&CancellationToken::new()).unwrap();
    assert_eq!(doc.total(), RecordTotal::Exact(3));
    assert_eq!(
        doc.record(RecordId::new(2), &CancellationToken::new())
            .unwrap()
            .fields,
        ["e", "f"]
    );
    doc.close();
    scratch.cleanup().unwrap();
    dir.cleanup();
}

#[test]
fn source_change_mid_index_never_mixes_generations() {
    let dir = TestDir::new();
    let scratch = ScratchSpace::create(&dir.0, 1 << 20).unwrap();
    let (path, source) = open(&dir, "ch.csv", b"a,b\nc,d\ne,f\ng,h\n", 8);
    let cancel = CancellationToken::new();
    let mut doc = source.into_document(comma(), &scratch).unwrap();
    doc.index_step(1, &cancel).unwrap();
    {
        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"i,j\n").unwrap();
    }
    assert!(matches!(
        doc.index_step(1, &cancel),
        Err(ParseError::Storage(StorageError::SourceChanged))
    ));
    assert!(matches!(
        doc.status(),
        IndexStatus::Failed { indexed: 1, .. }
    ));
    assert!(!doc.is_complete());
    assert!(matches!(
        doc.record(RecordId::new(0), &cancel),
        Err(ParseError::Storage(StorageError::SourceChanged))
    ));
    doc.close();
    scratch.cleanup().unwrap();
    dir.cleanup();
}

#[test]
fn scratch_quota_overflow_fails_indexing_without_a_complete_status() {
    let dir = TestDir::new();
    let scratch = ScratchSpace::create(&dir.0, 16).unwrap();
    let (_, source) = open(&dir, "q.csv", b"a\nb\nc\n", 8);
    let mut doc = source.into_document(comma(), &scratch).unwrap();
    let err = doc.index_all(&CancellationToken::new()).err().unwrap();
    assert!(
        matches!(err, ParseError::Storage(StorageError::QuotaExceeded { .. })),
        "{err}"
    );
    assert!(matches!(
        doc.status(),
        IndexStatus::Failed { indexed: 2, .. }
    ));
    assert_eq!(doc.total(), RecordTotal::Provisional(2));
    doc.close();
    scratch.cleanup().unwrap();
    dir.cleanup();
}

#[test]
fn resident_memory_is_bounded_by_explicit_limits() {
    let dir = TestDir::new();
    let scratch = ScratchSpace::create(&dir.0, 1 << 20).unwrap();
    let mut data = Vec::new();
    for i in 0..500 {
        data.extend_from_slice(format!("{i},row,\"q\"\n").as_bytes());
    }
    let (_, source) = open(&dir, "r.csv", &data, 64);
    let mut doc = source.into_document(comma(), &scratch).unwrap();
    let before = doc.accounted_memory_bytes().unwrap();
    doc.index_all(&CancellationToken::new()).unwrap();
    assert_eq!(doc.accounted_memory_bytes().unwrap(), before);
    assert_eq!(before, 64 + limits().scanner_buffer_bytes().unwrap());
    assert_eq!(doc.indexed_records(), 500);
    assert_eq!(doc.index_disk_bytes().unwrap(), 4000);
    doc.close();
    scratch.cleanup().unwrap();
    dir.cleanup();
}

#[allow(dead_code)]
fn _path_type_check(_: &Path) {}
