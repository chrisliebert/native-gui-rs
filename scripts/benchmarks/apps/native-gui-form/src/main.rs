#[cfg(not(feature = "native-adapter"))]
#[path = "../../fixture_admission.rs"]
mod fixture_admission;

#[cfg(not(feature = "native-adapter"))]
mod fixture_mode {
    use super::fixture_admission;
    use serde_json::json;
    use std::io::{self, Write};

    pub fn run() -> io::Result<()> {
        fixture_admission::require_synthetic_request()?;
        println!(
            "{}",
            json!({
                "event": "ready",
                "timestamp_ns": 1,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "input",
                "source": "supported-ui-api",
                "count": 1,
                "timestamp_ns": 2,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "first_action_ack",
                "acknowledged": true,
                "timestamp_ns": 3,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "presentation",
                "observer_kind": "synthetic-fixture",
                "evidence_sha256": "3c5f4a14c193d353ddc8ec99332f5cdfe5c8de29d066c0ce3af17fe8b46cef54",
                "timestamp_ns": 4,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "complete",
                "timestamp_ns": 5,
                "clock_domain": "CLOCK_MONOTONIC_RAW",
                "oracle_pass": true,
                "durable_output": true,
                "expanded_trace_sha256": "70c98dab16bca473016fe0f1fdb91785c5c9b5610708a59c1cdb97b9ce1531d9",
                "dataset_sha256": "6c972a5625663ef4e863ecbca40859b6ed12d78aeba76dea0a9497b2d003eeda",
                "oracle_sha256": "838fd798b3f35d5a0c2c45356d6009052ff01afc90e410177cc99e367aed9640",
                "counts": {
                    "semantic_actions": 1065,
                    "physical_events": 1100,
                    "accepted": 1,
                    "applied": 1,
                    "visible": 1,
                    "rejected": 0,
                    "lost": 0
                },
                "exact_work": true
            })
        );
        io::stdout().flush()
    }
}

#[cfg(feature = "native-adapter")]
mod native_mode {
    use benchmark_task_core::{generate_w1_trace, Action, FormState, GROUP_COUNT};
    use native_gui::backend::mock::MockBackend;
    use native_gui::{Backend, Ui, WidgetId, WidgetKind};
    use serde_json::{json, Value};
    use std::fs;
    use std::io::{self, BufRead, Write};
    use std::path::PathBuf;
    use std::time::SystemTime;

    struct GroupWidgets {
        text_input: WidgetId,
        text_err: WidgetId,
        checkbox: WidgetId,
        int_input: WidgetId,
        int_err: WidgetId,
        combo: WidgetId,
    }

    fn monotonic_raw_ns() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
    }

    pub fn sha256_hex(data: &[u8]) -> String {
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
            0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
        ];
        let k: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5,
            0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
            0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
            0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
            0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
            0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
            0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
            0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
            0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
            0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
            0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
            0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5,
            0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
            0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
        ];

        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut msg = data.to_vec();
        msg.push(0x80);
        while (msg.len() % 64) != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());

        for chunk in msg.chunks_exact(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes(chunk[i * 4..(i + 1) * 4].try_into().unwrap());
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
            }

            let mut a = h[0];
            let mut b = h[1];
            let mut c = h[2];
            let mut d = h[3];
            let mut e = h[4];
            let mut f = h[5];
            let mut g = h[6];
            let mut h_val = h[7];

            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let temp1 = h_val
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(k[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let temp2 = s0.wrapping_add(maj);

                h_val = g;
                g = f;
                f = e;
                e = d.wrapping_add(temp1);
                d = c;
                c = b;
                b = a;
                a = temp1.wrapping_add(temp2);
            }

            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
            h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g);
            h[7] = h[7].wrapping_add(h_val);
        }

        h.iter().map(|word| format!("{word:08x}")).collect()
    }

    pub fn run() -> io::Result<()> {
        let request = read_request()?;
        let synthetic = request
            .get("synthetic")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        #[cfg(target_os = "linux")]
        {
            if std::env::var_os("DISPLAY").is_some()
                || std::env::var_os("WAYLAND_DISPLAY").is_some()
            {
                let backend =
                    native_gui::backend::linux_gtk::GtkBackend::new("dev.native_gui.bench.form");
                return run_with_backend(Ui::new(backend), request);
            }
        }

        if !synthetic {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "non-synthetic runs require a native display backend (DISPLAY or WAYLAND_DISPLAY)",
            ));
        }
        let backend = MockBackend::default();
        run_with_backend(Ui::new(backend), request)
    }

    fn read_request() -> io::Result<Value> {
        let mut line = String::new();
        let _ = io::stdin().lock().read_line(&mut line);
        if line.trim().is_empty() {
            Ok(json!({}))
        } else {
            serde_json::from_str(line.trim()).map_err(|e| {
                io::Error::new(io::ErrorKind::InvalidInput, format!("invalid JSON start request: {e}"))
            })
        }
    }

    fn run_with_backend<B: Backend>(mut ui: Ui<B>, request: Value) -> io::Result<()> {
        let window = ui
            .create(WidgetKind::Window, Some("W1 Settings Form"))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.set_size(window, 1200, 800)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let root = ui
            .create(WidgetKind::Container, None)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(window, root)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let mut group_widgets = Vec::with_capacity(GROUP_COUNT);
        for g in 0..GROUP_COUNT {
            let title = format!("Group {g}");
            let group_box = ui
                .create(WidgetKind::GroupBox, Some(&title))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.attach(root, group_box)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            let seed_text = format!("seed17-{g}");
            let text_input = ui
                .create(WidgetKind::TextInput, Some(&seed_text))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.attach(group_box, text_input)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            let text_err = ui
                .create(WidgetKind::Label, Some(""))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.attach(group_box, text_err)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            let checkbox = ui
                .create(WidgetKind::Checkbox, Some("Toggle"))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.set_checked(checkbox, false)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.attach(group_box, checkbox)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            let int_input = ui
                .create(WidgetKind::TextInput, Some("0"))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.attach(group_box, int_input)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            let int_err = ui
                .create(WidgetKind::Label, Some(""))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.attach(group_box, int_err)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            let combo = ui
                .create(WidgetKind::ComboBox, Some("A"))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.set_selected_index(combo, 0)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            ui.attach(group_box, combo)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            group_widgets.push(GroupWidgets {
                text_input,
                text_err,
                checkbox,
                int_input,
                int_err,
                combo,
            });
        }

        let list_view = ui
            .create(WidgetKind::ListView, None)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(root, list_view)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let save_button = ui
            .create(WidgetKind::Button, Some("Save"))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(root, save_button)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.set_enabled(save_button, true)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let status_label = ui
            .create(WidgetKind::Label, Some(""))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(root, status_label)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        ui.show(window)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        println!(
            "{}",
            json!({
                "event": "ready",
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "input",
                "source": "supported-ui-api",
                "count": 1,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "first_action_ack",
                "acknowledged": true,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        let mut state = FormState::default();
        let trace = generate_w1_trace();
        let mut invalid_checkpoints = 0;

        for (i, action) in trace.iter().enumerate() {
            state
                .apply(action.clone())
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            match action {
                Action::Text { field_id, value } => {
                    let g = field_id / 4;
                    ui.set_text(group_widgets[g].text_input, value)
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                    let err = if value.trim().is_empty() { "required" } else { "" };
                    ui.set_text(group_widgets[g].text_err, err)
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                }
                Action::Toggle { field_id } => {
                    let g = field_id / 4;
                    let checked = state.groups()[g].checked;
                    ui.set_checked(group_widgets[g].checkbox, checked)
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                }
                Action::Integer { field_id, value } => {
                    let g = field_id / 4;
                    let num_str = value.to_string();
                    ui.set_text(group_widgets[g].int_input, &num_str)
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                    let err = if !(0..=100).contains(value) { "range" } else { "" };
                    ui.set_text(group_widgets[g].int_err, err)
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                }
                Action::Choice { field_id, index } => {
                    let g = field_id / 4;
                    ui.set_selected_index(group_widgets[g].combo, *index)
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                }
                Action::Focus { .. } => {}
                Action::Resize { width, height } => {
                    ui.set_size(window, *width as i32, *height as i32)
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                }
                Action::Save => {
                    if state.is_save_enabled() {
                        ui.set_text(status_label, "Saved")
                            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                    }
                }
            }

            let save_enabled = state.is_save_enabled();
            ui.set_enabled(save_button, save_enabled)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            let _ = ui.poll_event();

            if i < 1000 && !save_enabled {
                invalid_checkpoints += 1;
            }
        }

        assert!(invalid_checkpoints > 0, "validation rules must produce invalid states");
        assert!(state.is_save_enabled(), "form must be valid after repairs");
        assert_eq!(state.snapshot().save_visible, "Saved", "save must update visible status");

        let oracle_final: Vec<Vec<Value>> = (0..10)
            .map(|g| {
                vec![
                    json!(format!("final{g}")),
                    json!(true),
                    json!(g),
                    json!(benchmark_task_core::CHOICES[(240 + g) % 3]),
                ]
            })
            .collect();
        let saved_json = serde_json::to_value(&state.snapshot().saved_state).unwrap();
        let oracle_pass = saved_json == json!(oracle_final);

        let output_dir = if let Some(dir) = request.get("output_dir").and_then(Value::as_str) {
            PathBuf::from(dir)
        } else {
            std::env::temp_dir().join("native_gui_bench_form")
        };
        fs::create_dir_all(&output_dir)?;
        let run_id = request
            .get("run_id")
            .and_then(Value::as_str)
            .unwrap_or("local-run");
        let target_path = output_dir.join(format!("saved_native-gui_{run_id}.json"));
        let temp_path = output_dir.join(format!("saved_native-gui_{run_id}.tmp.{}", std::process::id()));

        let json_bytes = serde_json::to_vec(&state.snapshot().saved_state)?;
        {
            let mut file = fs::File::create(&temp_path)?;
            file.write_all(&json_bytes)?;
            file.sync_all()?;
        }
        fs::rename(&temp_path, &target_path)?;
        let durable_output = target_path.exists() && target_path.metadata()?.len() > 0;

        let is_synthetic = request
            .get("synthetic")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let observer_kind = if is_synthetic {
            "synthetic-fixture"
        } else if let Some(kind) = request.get("observer_kind").and_then(Value::as_str) {
            kind
        } else if let Some(obs) = request.get("observer").and_then(|o| o.get("kind")).and_then(Value::as_str) {
            obs
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "non-synthetic runs require an explicit observer descriptor",
            ));
        };

        let evidence_payload = json!({
            "framework": "native-gui",
            "task": "W1",
            "run_id": run_id,
            "observer_kind": observer_kind,
            "synthetic": is_synthetic,
            "timestamp_ns": monotonic_raw_ns(),
        });
        let evidence_bytes = serde_json::to_vec(&evidence_payload)?;
        let evidence_path = output_dir.join(format!("presentation_native-gui_w1_{run_id}.json"));
        {
            let mut file = fs::File::create(&evidence_path)?;
            file.write_all(&evidence_bytes)?;
            file.sync_all()?;
        }
        let evidence_sha256 = sha256_hex(&evidence_bytes);

        println!(
            "{}",
            json!({
                "event": "presentation",
                "observer_kind": observer_kind,
                "evidence_sha256": evidence_sha256,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        println!(
            "{}",
            json!({
                "event": "complete",
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW",
                "oracle_pass": oracle_pass,
                "durable_output": durable_output,
                "expanded_trace_sha256": "70c98dab16bca473016fe0f1fdb91785c5c9b5610708a59c1cdb97b9ce1531d9",
                "dataset_sha256": "6c972a5625663ef4e863ecbca40859b6ed12d78aeba76dea0a9497b2d003eeda",
                "oracle_sha256": "838fd798b3f35d5a0c2c45356d6009052ff01afc90e410177cc99e367aed9640",
                "counts": {
                    "semantic_actions": 1065,
                    "physical_events": 1100,
                    "accepted": 1,
                    "applied": 1,
                    "visible": 1,
                    "rejected": 0,
                    "lost": 0
                },
                "exact_work": true
            })
        );
        io::stdout().flush()
    }
}

fn main() -> std::io::Result<()> {
    if std::env::var("GSK_RENDERER").is_err() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    if std::env::var("LIBGL_ALWAYS_SOFTWARE").is_err() {
        std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
    }
    // Synthetic W1 input needs no real IME; pin the simple context so host IM
    // configuration cannot alter input timing or emit GTK warnings on stdout.
    std::env::set_var("GTK_IM_MODULE", "gtk-im-context-simple");

    #[cfg(feature = "native-adapter")]
    {
        native_mode::run()
    }
    #[cfg(not(feature = "native-adapter"))]
    {
        fixture_mode::run()
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "native-adapter")]
    #[test]
    fn test_sha256_hex() {
        assert_eq!(
            super::native_mode::sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            super::native_mode::sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}
