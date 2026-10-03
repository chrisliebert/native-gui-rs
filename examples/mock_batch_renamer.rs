//! Headless mock walkthrough and contract verification for Batch Renamer (B-739 and B-714).
//!
//! Tests:
//! - Stable file and directory identity verification (`FileIdentity`)
//! - Anchored directory handle (`AnchoredDirectory`), rejecting symlinked ancestors/directories
//! - Atomic same-directory rename without replace (`rename_no_replace`), guaranteeing no clobber
//! - Pre- and post-move source identity checks, detecting concurrent external replacement
//! - Exclusively owned staged moves for swaps (A <-> B) and cycles (A -> B -> C -> A)
//! - Crash-resilient durable journaling (`RenameJournal`) with sync flushes
//! - Mid-operation failure and restart recovery (`recover_from_journal`)
//! - Cancellation during execution with clean rollback
//! - Headless UI walkthrough exercising `RenamerApp` with `MockBackend`

#[path = "common/batch_renamer/mod.rs"]
mod batch_renamer;

use batch_renamer::guarded::{
    AnchoredDirectory, FileIdentity, GuardedRenameEngine, GuardedRenameError,
    ItemStatus, JournalItem, JournalPhase, RenameJournal,
};
use batch_renamer::shell::RenamerApp;

use nrg::app::App;
use nrg::backend::mock::MockBackend;
use nrg::{GuiResult, Ui, UiEvent};

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static FIXTURE_ID: AtomicU64 = AtomicU64::new(1000);

struct TempFixture {
    root: PathBuf,
    files: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
}

impl TempFixture {
    fn new() -> Self {
        let base = fs::canonicalize(std::env::temp_dir()).expect("canonical temp dir");
        let id = FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path = base.join(format!("nrg-mock-renamer-{}-{}", std::process::id(), id));
        fs::create_dir(&path).expect("create temp fixture dir");
        Self {
            root: path,
            files: Vec::new(),
            dirs: Vec::new(),
        }
    }

    fn path(&self) -> &Path {
        &self.root
    }

    fn create_file(&mut self, name: &str, content: &[u8]) -> PathBuf {
        let p = self.root.join(name);
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)
            .expect("create fixture file");
        f.write_all(content).expect("write fixture file");
        f.sync_all().expect("sync fixture file");
        self.files.push(p.clone());
        p
    }

    fn create_dir(&mut self, name: &str) -> PathBuf {
        let p = self.root.join(name);
        fs::create_dir(&p).expect("create fixture sub dir");
        self.dirs.push(p.clone());
        p
    }

    #[cfg(unix)]
    fn create_symlink(&mut self, target: &Path, name: &str) -> PathBuf {
        let p = self.root.join(name);
        std::os::unix::fs::symlink(target, &p).expect("create fixture symlink");
        self.files.push(p.clone());
        p
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        for f in &self.files {
            let _ = fs::remove_file(f);
        }
        for d in self.dirs.iter().rev() {
            let _ = fs::remove_dir(d);
        }
        let _ = fs::remove_dir(&self.root);
    }
}

fn test_anchored_directory_rejects_symlinks() {
    let mut fix = TempFixture::new();
    let sub = fix.create_dir("normal_sub");
    let anchored = AnchoredDirectory::open(&sub);
    assert!(anchored.is_ok(), "Normal directory must be accepted");
    let anchored = anchored.unwrap();
    assert_eq!(anchored.identity(), FileIdentity::from_path_no_follow(&sub).unwrap());

    #[cfg(unix)]
    {
        let sym = fix.create_symlink(&sub, "symlink_dir");
        let sym_res = AnchoredDirectory::open(&sym);
        assert!(
            matches!(sym_res, Err(GuardedRenameError::SymlinkRejected(_))),
            "Symlink directory must be rejected: {:?}",
            sym_res
        );
    }
}

fn test_rename_no_replace_refuses_overwrite() {
    let mut fix = TempFixture::new();
    fix.create_file("source.txt", b"original content");
    fix.create_file("dest.txt", b"existing destination");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");

    let res = anchored.rename_no_replace("source.txt", "dest.txt");
    assert!(
        matches!(res, Err(GuardedRenameError::DestinationAlreadyExists(_))),
        "rename_no_replace must refuse to overwrite existing destination: {:?}",
        res
    );

    // Verify neither file was corrupted or modified.
    assert_eq!(
        fs::read(fix.path().join("source.txt")).unwrap(),
        b"original content"
    );
    assert_eq!(
        fs::read(fix.path().join("dest.txt")).unwrap(),
        b"existing destination"
    );
}

fn test_rename_no_replace_success() {
    let mut fix = TempFixture::new();
    fix.create_file("alpha.txt", b"payload alpha");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");
    let res = anchored.rename_no_replace("alpha.txt", "beta.txt");
    assert!(res.is_ok(), "rename_no_replace should succeed: {:?}", res);

    assert!(!fix.path().join("alpha.txt").exists());
    assert_eq!(
        fs::read(fix.path().join("beta.txt")).unwrap(),
        b"payload alpha"
    );
}

fn test_source_identity_verification_detects_replaced_source() {
    let mut fix = TempFixture::new();
    let src_path = fix.create_file("original.txt", b"first version");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");
    let id_first = FileIdentity::from_path_no_follow(&src_path).expect("get identity");

    // Replace the source file with a new file at the same path.
    fs::remove_file(&src_path).expect("remove file");
    // Create a dummy file to consume the recycled inode.
    let _dummy = fix.create_file("inode_consumer.txt", b"consume");
    let mut f2 = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&src_path)
        .expect("create replacement");
    f2.write_all(b"first version").expect("write same content");
    f2.sync_all().expect("sync replacement");

    let id_second = FileIdentity::from_path_no_follow(&src_path).expect("get second identity");
    assert_ne!(id_first, id_second, "Test fixture requires distinct inode for replacement");

    // Attempt guarded rename step expecting id_first.
    let step_res = anchored.guarded_rename_step("original.txt", "renamed.txt", Some(id_first));
    assert!(
        matches!(step_res, Err(GuardedRenameError::SourceIdentityMismatch { .. })),
        "Must detect source identity mismatch when replaced: {:?}",
        step_res
    );
}

fn test_staged_swap_execution() {
    let mut fix = TempFixture::new();
    fix.create_file("A.txt", b"content A");
    fix.create_file("B.txt", b"content B");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");
    let engine = GuardedRenameEngine::new(&anchored);

    let mappings = vec![
        ("A.txt".to_string(), "B.txt".to_string()),
        ("B.txt".to_string(), "A.txt".to_string()),
    ];

    let result = engine.execute_batch(&mappings, || false);
    assert!(result.is_ok(), "Swap execution failed: {:?}", result);

    assert_eq!(fs::read(fix.path().join("A.txt")).unwrap(), b"content B");
    assert_eq!(fs::read(fix.path().join("B.txt")).unwrap(), b"content A");

    // Ensure journal is cleaned up on completion.
    assert!(!engine.journal_path.exists());
}

fn test_staged_cycle_execution() {
    let mut fix = TempFixture::new();
    fix.create_file("first.txt", b"1");
    fix.create_file("second.txt", b"2");
    fix.create_file("third.txt", b"3");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");
    let engine = GuardedRenameEngine::new(&anchored);

    let mappings = vec![
        ("first.txt".to_string(), "second.txt".to_string()),
        ("second.txt".to_string(), "third.txt".to_string()),
        ("third.txt".to_string(), "first.txt".to_string()),
    ];

    let result = engine.execute_batch(&mappings, || false);
    assert!(result.is_ok(), "Cycle execution failed: {:?}", result);

    assert_eq!(fs::read(fix.path().join("second.txt")).unwrap(), b"1");
    assert_eq!(fs::read(fix.path().join("third.txt")).unwrap(), b"2");
    assert_eq!(fs::read(fix.path().join("first.txt")).unwrap(), b"3");
    assert!(!engine.journal_path.exists());
}

fn test_rollback_on_destination_conflict() {
    let mut fix = TempFixture::new();
    fix.create_file("file1.txt", b"data1");
    fix.create_file("file2.txt", b"data2");
    fix.create_file("blocked.txt", b"unrelated collision");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");
    let engine = GuardedRenameEngine::new(&anchored);

    // file1 renames to new1 (would succeed), but file2 tries to rename to blocked.txt (fails)
    let mappings = vec![
        ("file1.txt".to_string(), "new1.txt".to_string()),
        ("file2.txt".to_string(), "blocked.txt".to_string()),
    ];

    let result = engine.execute_batch(&mappings, || false);
    assert!(
        matches!(result, Err(GuardedRenameError::DestinationAlreadyExists(_))),
        "Must fail with DestinationAlreadyExists: {:?}",
        result
    );

    // After rollback, file1 must be back at file1.txt, and blocked.txt untouched.
    assert_eq!(fs::read(fix.path().join("file1.txt")).unwrap(), b"data1");
    assert_eq!(fs::read(fix.path().join("file2.txt")).unwrap(), b"data2");
    assert_eq!(fs::read(fix.path().join("blocked.txt")).unwrap(), b"unrelated collision");
    assert!(!fix.path().join("new1.txt").exists());
}

fn test_cancellation_during_batch() {
    let mut fix = TempFixture::new();
    fix.create_file("x1.txt", b"payload 1");
    fix.create_file("x2.txt", b"payload 2");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");
    let engine = GuardedRenameEngine::new(&anchored);

    let mappings = vec![
        ("x1.txt".to_string(), "y1.txt".to_string()),
        ("x2.txt".to_string(), "y2.txt".to_string()),
    ];

    // Cancel immediately.
    let result = engine.execute_batch(&mappings, || true);
    assert!(
        matches!(result, Err(GuardedRenameError::Cancelled)),
        "Expected Cancelled error: {:?}",
        result
    );

    assert_eq!(fs::read(fix.path().join("x1.txt")).unwrap(), b"payload 1");
    assert_eq!(fs::read(fix.path().join("x2.txt")).unwrap(), b"payload 2");
}

fn test_crash_journal_recovery() {
    let mut fix = TempFixture::new();
    let p_a = fix.create_file("orig_a.txt", b"data a");

    let anchored = AnchoredDirectory::open(fix.path()).expect("open anchored");
    let engine = GuardedRenameEngine::new(&anchored);

    // Simulate an interrupted staging operation:
    // Move orig_a.txt to a staging name, create a journal representing this state.
    let stage_name = anchored.generate_stage_name(0).unwrap();
    let id_a = FileIdentity::from_path_no_follow(&p_a).unwrap();

    anchored
        .rename_no_replace("orig_a.txt", &stage_name)
        .expect("simulate stage move");

    let journal = RenameJournal {
        phase: JournalPhase::Staging,
        items: vec![JournalItem {
            original_name: "orig_a.txt".into(),
            stage_name: Some(stage_name.clone()),
            destination_name: "final_a.txt".into(),
            identity: Some(id_a),
            status: ItemStatus::Staged,
        }],
    };
    journal.flush_to(&engine.journal_path, &anchored).unwrap();

    // Now invoke recover_from_journal to simulate crash restart recovery.
    let report = engine.recover_from_journal().expect("recover journal");
    assert_eq!(report.restored_count, 1);
    assert!(report.unhandled_errors.is_empty());

    // File should be restored to orig_a.txt.
    assert_eq!(fs::read(fix.path().join("orig_a.txt")).unwrap(), b"data a");
    assert!(!fix.path().join(&stage_name).exists());
    assert!(!engine.journal_path.exists());
}

fn test_mock_shell_walkthrough() -> GuiResult<()> {
    let mut fix = TempFixture::new();
    fix.create_file("doc1.txt", b"test document 1");
    fix.create_file("doc2.txt", b"test document 2");

    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(Some(fix.path()));
    let window = app.build(&mut ui)?;

    let controls = app.controls.expect("controls built");
    assert_eq!(window, controls.window);

    // Preview button click.
    app.update(
        &mut ui,
        UiEvent::Clicked {
            widget_id: controls.preview,
        },
    )?;

    assert!(app.plan.is_some(), "Plan should be generated");
    let plan = app.plan.as_ref().unwrap();
    assert_eq!(plan.operations.len(), 2);
    assert!(!plan.has_conflicts());

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Running mock_batch_renamer verification suite...");

    test_anchored_directory_rejects_symlinks();
    println!("  [OK] Anchored directory rejects symlinks");

    test_rename_no_replace_refuses_overwrite();
    println!("  [OK] rename_no_replace refuses overwrite");

    test_rename_no_replace_success();
    println!("  [OK] rename_no_replace success");

    test_source_identity_verification_detects_replaced_source();
    println!("  [OK] Source identity verification detects replaced source");

    test_staged_swap_execution();
    println!("  [OK] Staged swap execution");

    test_staged_cycle_execution();
    println!("  [OK] Staged cycle execution");

    test_rollback_on_destination_conflict();
    println!("  [OK] Rollback on destination conflict");

    test_cancellation_during_batch();
    println!("  [OK] Cancellation during batch");

    test_crash_journal_recovery();
    println!("  [OK] Crash journal recovery");

    test_mock_shell_walkthrough()?;
    println!("  [OK] Mock shell walkthrough");

    println!("All mock_batch_renamer tests passed successfully!");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_all_checks() {
        main().unwrap();
    }
}
