//! Shared native/Mock shell: conflict-free preview, explicit confirmation, guarded Apply.
//! Opt-in capture startup uses an explicitly supplied directory only, with
//! a `preview-` prefix; it never creates fixtures or changes their contents.

use super::{
    preview, scan, validate_name, EntryKind, Error, Numbering, Preview, Rules, APPLY_GATE,
};
use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, ContainerWrap, FileChooserMode, GuiError, GuiResult, IconRole, Ui,
    UiEvent, WidgetId, WidgetKind,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub struct Controls {
    pub window: WidgetId,
    pub folder: WidgetId,
    pub selection: WidgetId,
    pub prefix: WidgetId,
    pub suffix: WidgetId,
    pub find: WidgetId,
    pub replace: WidgetId,
    pub number: WidgetId,
    pub width: WidgetId,
    pub preview: WidgetId,
    pub recheck: WidgetId,
    pub clear: WidgetId,
    pub apply: WidgetId,
    pub recover: WidgetId,
    pub rows: WidgetId,
    pub status: WidgetId,
}

#[derive(Default)]
pub struct RenamerApp {
    pub controls: Option<Controls>,
    pub directory: Option<PathBuf>,
    pub plan: Option<Preview>,
    pub mutation_allowed: bool,
    startup_folder: Option<PathBuf>,
    preview_inputs: Vec<(WidgetId, String)>,
    sample_data: bool,
    confirm_apply: bool,
    confirmation_token: Option<u64>,
    recovery_token: Option<u64>,
}

fn widget_text<B: Backend>(ui: &Ui<B>, id: WidgetId) -> GuiResult<String> {
    ui.widget(id)
        .map(|spec| spec.text.clone().unwrap_or_default())
        .ok_or(GuiError::WidgetNotFound(id.0))
}

fn child<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    kind: WidgetKind,
    name: &str,
) -> GuiResult<WidgetId> {
    let id = ui.create(kind, Some(name))?;
    ui.attach(parent, id)?;
    ui.set_accessible_name(id, name)?;
    Ok(id)
}

fn field<B: Backend>(ui: &mut Ui<B>, root: WidgetId, label: &str) -> GuiResult<WidgetId> {
    let row = child(ui, root, WidgetKind::Container, label)?;
    ui.set_container_direction(row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(row, 8)?;
    let label_id = child(ui, row, WidgetKind::Label, label)?;
    ui.set_size(label_id, 220, 32)?;
    let input = child(ui, row, WidgetKind::TextInput, "")?;
    ui.set_accessible_name(input, label)?;
    ui.set_size(input, 512, 32)?;
    Ok(input)
}

impl RenamerApp {
    pub fn with_startup_folder(folder: Option<&Path>) -> Self {
        Self {
            startup_folder: folder.map(Path::to_owned),
            ..Self::default()
        }
    }

    #[allow(dead_code)] // constructed by the gui_batch_renamer example binary; dead in the batch_renamer test unit
    pub fn with_mutation(mut self, allowed: bool) -> Self {
        self.mutation_allowed = allowed;
        self
    }

    #[allow(dead_code)]
    pub fn enable_mutation(&mut self, allowed: bool) {
        self.mutation_allowed = allowed;
    }

    #[allow(dead_code)]
    pub fn with_sample_data(mut self, enabled: bool) -> Self {
        self.sample_data = enabled;
        self
    }

    fn project_startup_fixture<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        folder: Option<&Path>,
    ) -> GuiResult<()> {
        let Some(folder) = folder else {
            return Ok(());
        };
        let ids = self
            .controls
            .ok_or_else(|| GuiError::Backend("Build renamer before fixture projection".into()))?;
        self.load_directory(ui, ids, folder)?;
        if self.directory.is_some() {
            ui.set_text(ids.prefix, "preview-")?;
            self.update(
                ui,
                UiEvent::Clicked {
                    widget_id: ids.preview,
                },
            )?;
        }
        Ok(())
    }

    fn load_directory<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        ids: Controls,
        directory: &Path,
    ) -> GuiResult<()> {
        self.directory = None;
        self.invalidate(ui, ids)?;
        ui.set_text(ids.selection, "")?;
        match scan(directory) {
            Ok(snapshot) => {
                let selectable = snapshot
                    .entries
                    .iter()
                    .filter(|entry| {
                        entry.kind == EntryKind::File && validate_name(&entry.name).is_ok()
                    })
                    .collect::<Vec<_>>();
                let excluded = snapshot.entries.len() - selectable.len();
                let names = selectable
                    .iter()
                    .map(|entry| entry.name.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.set_text(ids.selection, &names)?;
                ui.set_text(
                    ids.status,
                    &format!(
                    "{} | {excluded} non-file/unsupported names excluded. Preview again before Apply.",
                    directory.display(),
                ),
                )?;
                self.directory = Some(directory.to_owned());
            }
            Err(error) => ui.set_text(ids.status, &error.to_string())?,
        }
        Ok(())
    }

    fn invalidate<B: Backend>(&mut self, ui: &mut Ui<B>, ids: Controls) -> GuiResult<()> {
        self.confirm_apply = false;
        self.confirmation_token = None;
        self.recovery_token = None;
        self.plan = None;
        self.preview_inputs.clear();
        ui.set_data_list_items(ids.rows, &[])?;
        ui.set_enabled(ids.apply, false)?;
        ui.set_text(
            ids.status,
            "Preview is stale. Click Preview. Preview again before Apply.",
        )
    }

    fn seed_sample_preview<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.controls else {
            return Ok(());
        };
        let sample_files = [
            "DSC_4821_RAW.cr2",
            "DSC_4822_RAW.cr2",
            "DSC_4823_RAW.cr2",
            "DSC_4824_RAW.cr2",
            "DSC_4825_RAW.cr2",
            "DSC_4826_RAW.cr2",
        ];
        ui.set_text(ids.selection, &sample_files.join("\n"))?;
        ui.set_text(ids.prefix, "2026_field_")?;
        ui.set_text(ids.find, "_RAW")?;
        ui.set_text(ids.replace, "")?;
        ui.set_text(ids.number, "1")?;
        ui.set_text(ids.width, "3")?;

        match self.make_preview(ui, ids) {
            Ok(plan) => {
                ui.set_data_list_items(ids.rows, &plan.rows())?;
                ui.set_text(
                    ids.status,
                    "Sample preview: 6 files staged (prefix: '2026_field_', remove '_RAW', start #001). Ready.",
                )?;
                self.plan = Some(plan);
                self.preview_inputs = [
                    ids.selection,
                    ids.prefix,
                    ids.suffix,
                    ids.find,
                    ids.replace,
                    ids.number,
                    ids.width,
                ]
                .into_iter()
                .filter_map(|id| widget_text(ui, id).ok().map(|text| (id, text)))
                .collect();
            }
            Err(e) => {
                ui.set_text(ids.status, &e.to_string())?;
            }
        }
        Ok(())
    }

    fn make_preview<B: Backend>(&self, ui: &Ui<B>, ids: Controls) -> Result<Preview, Error> {
        let input = |id| widget_text(ui, id).map_err(|error| Error(error.to_string()));
        let selected = input(ids.selection)?
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let snapshot = if let Some(dir) = self.directory.as_ref() {
            scan(dir)?
        } else if self.sample_data {
            super::Snapshot {
                directory: PathBuf::from("/Users/chris/Pictures/Field_Trip_2026"),
                entries: selected
                    .iter()
                    .map(|name| super::Entry {
                        name: name.clone(),
                        kind: super::EntryKind::File,
                        len: 18_420_192,
                        modified: std::time::SystemTime::now(),
                    })
                    .collect(),
            }
        } else {
            return Err(Error("Choose one directory first".into()));
        };
        let find = input(ids.find)?;
        let replace = input(ids.replace)?;
        if find.is_empty() && !replace.is_empty() {
            return Err(Error(
                "Enter literal search text before replacement text".into(),
            ));
        }
        let number = input(ids.number)?;
        let width = input(ids.width)?;
        let numbering = if number.is_empty() {
            if !width.is_empty() {
                return Err(Error("Enter a numbering start before its width".into()));
            }
            None
        } else {
            Some(Numbering {
                start: number
                    .parse()
                    .map_err(|_| Error("Number start must be an unsigned integer".into()))?,
                width: if width.is_empty() {
                    0
                } else {
                    width.parse().map_err(|_| {
                        Error("Number width must be an unsigned integer, 0-20".into())
                    })?
                },
            })
        };
        preview(
            snapshot,
            &selected,
            &Rules {
                prefix: input(ids.prefix)?,
                suffix: input(ids.suffix)?,
                replacement: (!find.is_empty()).then_some((find, replace)),
                numbering,
            },
        )
    }
}

impl<B: Backend> App<B> for RenamerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let title = if self.mutation_allowed {
            "Batch Renamer"
        } else {
            "Batch Renamer - Preview Only"
        };
        let window = ui.create(WidgetKind::Window, Some(title))?;
        ui.set_size(window, 880, 880)?;
        let root = child(ui, window, WidgetKind::Container, "Batch renamer")?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 8)?;
        ui.set_container_padding(root, 16)?;
        ui.set_container_scroll(root, true, true)?;
        let folder = child(
            ui,
            root,
            WidgetKind::FileChooserDialog,
            "Choose one directory",
        )?;
        ui.set_file_chooser_mode(folder, FileChooserMode::PickFolder)?;
        ui.set_icon(folder, Some(IconRole::Folder))?;
        ui.set_size(folder, 740, 40)?;
        child(
            ui,
            root,
            WidgetKind::Label,
            "Selected basenames: one per line, numbering uses this order",
        )?;
        let selection = child(ui, root, WidgetKind::TextArea, "")?;
        ui.set_accessible_name(selection, "Selected basenames, one per line")?;
        ui.set_size(selection, 740, 120)?;
        let prefix = field(ui, root, "Prefix")?;
        let suffix = field(ui, root, "Suffix")?;
        let find = field(ui, root, "Literal search")?;
        let replace = field(ui, root, "Literal replacement")?;
        let number = field(ui, root, "Number start (optional)")?;
        let width = field(ui, root, "Number width (0-20)")?;
        child(
            ui,
            root,
            WidgetKind::Label,
            "Order: literal replace (stem), prefix, stem, number, suffix, extension",
        )?;
        let actions = child(ui, root, WidgetKind::Container, "Preview actions")?;
        ui.set_container_direction(actions, ContainerDirection::Horizontal)?;
        ui.set_container_gap(actions, 8)?;
        ui.set_container_wrap(actions, ContainerWrap::Wrap)?;
        let preview = child(ui, actions, WidgetKind::Button, "Preview")?;
        ui.set_icon(preview, Some(IconRole::Search))?;
        let recheck = child(ui, actions, WidgetKind::Button, "Recheck metadata only")?;
        ui.set_icon(recheck, Some(IconRole::Refresh))?;
        let clear = child(ui, actions, WidgetKind::Button, "Discard preview")?;
        ui.set_icon(clear, Some(IconRole::Delete))?;
        let recover = child(
            ui,
            actions,
            WidgetKind::Button,
            "Roll back interrupted batch",
        )?;
        ui.set_icon(recover, Some(IconRole::Undo))?;
        ui.set_tooltip(
            recover,
            "Restore original names from the chosen folder's rename journal",
        )?;
        let apply = child(ui, actions, WidgetKind::Button, "Apply (guarded)")?;
        ui.set_icon(apply, Some(IconRole::Play))?;
        ui.set_enabled(apply, false)?;
        ui.set_accessible_description(apply, APPLY_GATE)?;
        let rows = child(
            ui,
            root,
            WidgetKind::DataList,
            "Original -> destination | conflicts",
        )?;
        ui.set_size(rows, 740, 160)?;
        let status = child(ui, root, WidgetKind::Label, APPLY_GATE)?;
        self.controls = Some(Controls {
            window,
            folder,
            selection,
            prefix,
            suffix,
            find,
            replace,
            number,
            width,
            preview,
            recheck,
            clear,
            apply,
            recover,
            rows,
            status,
        });
        let startup_folder = self.startup_folder.take();
        if let Some(folder) = startup_folder.as_deref() {
            self.project_startup_fixture(ui, Some(folder))?;
        } else if self.sample_data {
            self.seed_sample_preview(ui)?;
        }
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let ids = self
            .controls
            .ok_or_else(|| GuiError::Backend("Build renamer before events".into()))?;
        let event = if let UiEvent::DialogResponse { token, confirmed } = event {
            if self.recovery_token == Some(token) {
                self.recovery_token = None;
                if confirmed && self.mutation_allowed {
                    if let Some(directory) = self.directory.clone() {
                        let result =
                            super::AnchoredDirectory::open(&directory).and_then(|anchored| {
                                super::GuardedRenameEngine::new(&anchored).recover_from_journal()
                            });
                        self.invalidate(ui, ids)?;
                        let message = match result {
                            Ok(report) => {
                                self.load_directory(ui, ids, &directory)?;
                                format!(
                                    "Rollback complete: {} file(s) restored; preview again",
                                    report.restored_count
                                )
                            }
                            Err(e) => format!("Rollback failed (journal retained): {e}"),
                        };
                        ui.set_text(ids.status, &message)?;
                    }
                } else {
                    ui.set_text(ids.status, "Rollback cancelled; no files changed")?;
                }
                return Ok(AppFlow::Continue);
            }
            if self.confirmation_token != Some(token) {
                return Ok(AppFlow::Continue);
            }
            self.confirmation_token = None;
            if !confirmed {
                ui.set_text(ids.status, "Apply cancelled; no files changed")?;
                return Ok(AppFlow::Continue);
            }
            self.confirm_apply = true;
            UiEvent::Clicked {
                widget_id: ids.apply,
            }
        } else {
            event
        };
        match event {
            UiEvent::WindowClosed { widget_id } if widget_id == ids.window => {
                return Ok(AppFlow::Exit)
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                ..
            } if widget_id == ids.folder => {
                let Some(path) = selected else {
                    ui.set_text(
                        ids.status,
                        "Directory selection cancelled; no files changed",
                    )?;
                    return Ok(AppFlow::Continue);
                };
                self.load_directory(ui, ids, Path::new(&path))?;
            }
            UiEvent::TextChanged { widget_id, text }
                if [
                    ids.selection,
                    ids.prefix,
                    ids.suffix,
                    ids.find,
                    ids.replace,
                    ids.number,
                    ids.width,
                ]
                .contains(&widget_id) =>
            {
                if widget_text(ui, widget_id)? != text {
                    ui.set_text(widget_id, &text)?;
                }
                if !self
                    .preview_inputs
                    .iter()
                    .any(|(id, value)| *id == widget_id && *value == text)
                {
                    self.invalidate(ui, ids)?;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.preview => {
                self.confirm_apply = false;
                self.invalidate(ui, ids)?;
                match self.make_preview(ui, ids) {
                    Ok(plan) => {
                        ui.set_data_list_items(ids.rows, &plan.rows())?;
                        if plan.has_conflicts() {
                            ui.set_enabled(ids.apply, false)?;
                            ui.set_text(
                                ids.status,
                                "Conflicts found. Nothing applied. Edit selection/rules and preview again.",
                            )?;
                        } else if self.mutation_allowed {
                            ui.set_enabled(ids.apply, true)?;
                            ui.set_accessible_description(ids.apply, "Apply guarded rename batch")?;
                            if plan.has_warnings() {
                                ui.set_text(
                                    ids.status,
                                    "Conflict-free preview with warnings (extension change). Apply will confirm and recheck file identities.",
                                )?;
                            } else {
                                ui.set_text(
                                    ids.status,
                                    "Conflict-free preview. Apply will confirm and recheck file identities.",
                                )?;
                            }
                        } else {
                            ui.set_enabled(ids.apply, false)?;
                            ui.set_text(ids.status, "Read-only preview mode; Apply disabled.")?;
                        }
                        self.plan = Some(plan);
                        self.preview_inputs = [
                            ids.selection,
                            ids.prefix,
                            ids.suffix,
                            ids.find,
                            ids.replace,
                            ids.number,
                            ids.width,
                        ]
                        .into_iter()
                        .map(|id| widget_text(ui, id).map(|value| (id, value)))
                        .collect::<GuiResult<Vec<_>>>()?;
                    }
                    Err(error) => ui.set_text(ids.status, &error.to_string())?,
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.clear => {
                self.confirm_apply = false;
                self.invalidate(ui, ids)?;
                ui.set_text(ids.status, "Preview discarded; no files changed")?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.recheck => {
                match self.plan.as_ref().map(Preview::recheck_advisory) {
                    Some(Ok(())) => ui.set_text(
                        ids.status,
                        "Inventory unchanged; Apply will verify identity again.",
                    )?,
                    Some(Err(error)) => {
                        self.invalidate(ui, ids)?;
                        ui.set_text(ids.status, &error.to_string())?;
                    }
                    None => {
                        ui.set_text(ids.status, "Create a preview before rechecking metadata")?
                    }
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.recover => {
                if self.mutation_allowed && self.directory.is_some() {
                    if self.recovery_token.is_none() {
                        self.recovery_token = Some(ui.show_confirm_dialog(
                            "Roll back interrupted batch?",
                            "Restore original names from this folder's journal? Existing files will not be overwritten.",
                        )?);
                    }
                } else {
                    ui.set_text(
                        ids.status,
                        "Choose a folder in writable mode before rollback",
                    )?;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.apply => {
                if self.mutation_allowed {
                    if !self.confirm_apply {
                        if let Some(plan) = &self.plan {
                            match plan.request_apply() {
                                Ok(()) => {
                                    if self.confirmation_token.is_none() {
                                        self.confirmation_token = Some(ui.show_confirm_dialog("Apply batch rename?", "Rename the files in this preview? Existing destinations will never be overwritten.")?);
                                    }
                                    ui.set_text(
                                        ids.status,
                                        "Waiting for confirmation; Clear cancels the preview",
                                    )?;
                                }
                                Err(error) => ui.set_text(ids.status, &error.to_string())?,
                            }
                        }
                        return Ok(AppFlow::Continue);
                    }
                    self.confirm_apply = false;
                    if let Some(plan) = &self.plan {
                        if plan.has_conflicts() {
                            ui.set_text(
                                ids.status,
                                "Cannot apply: preview has unresolved conflicts",
                            )?;
                        } else {
                            ui.set_text(ids.status, "Applying guarded batch rename...")?;
                            match plan.execute_guarded(|| false) {
                                Ok(applied) => {
                                    let count = applied.len();
                                    let rows = applied
                                        .into_iter()
                                        .map(|(src, dst)| {
                                            format!("{src} -> {dst} | Successfully applied")
                                        })
                                        .collect::<Vec<_>>();
                                    ui.set_data_list_items(ids.rows, &rows)?;
                                    ui.set_text(
                                        ids.status,
                                        &format!("Applied {count} rename(s) successfully with guarded verification."),
                                    )?;
                                    ui.set_enabled(ids.apply, false)?;
                                    self.plan = None;
                                    self.preview_inputs.clear();
                                    if let Some(dir) = &self.directory {
                                        if let Ok(snapshot) = scan(dir) {
                                            let selectable = snapshot
                                                .entries
                                                .iter()
                                                .filter(|e| {
                                                    e.kind == EntryKind::File
                                                        && validate_name(&e.name).is_ok()
                                                })
                                                .map(|e| e.name.as_str())
                                                .collect::<Vec<_>>()
                                                .join("\n");
                                            ui.set_text(ids.selection, &selectable)?;
                                        }
                                    }
                                }
                                Err(err) => {
                                    ui.set_text(
                                        ids.status,
                                        &format!("Apply failed: {err}. Inspect journal if recovery is required."),
                                    )?;
                                }
                            }
                        }
                    } else {
                        ui.set_text(ids.status, "Create a preview before applying")?;
                    }
                } else {
                    let error = Error("Read-only preview mode; no files changed".into());
                    ui.set_text(ids.status, &error.to_string())?;
                }
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}
